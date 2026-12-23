use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use zip::ZipArchive;

use crate::binary_xml::{self, XmlEvent};
use crate::error::{FenestraError, Result};
use crate::resource_table::ResourceTable;

#[derive(Debug, Clone)]
pub struct ApkEntry {
    pub name: String,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub compression_method: String,
}

pub struct ApkArchive {
    archive: ZipArchive<File>,
}

impl ApkArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|error| {
            FenestraError::with_source(format!("failed to open APK `{}`", path.display()), error)
        })?;

        let archive = ZipArchive::new(file).map_err(|error| {
            FenestraError::with_source(
                format!("failed to read APK ZIP structure `{}`", path.display()),
                error,
            )
        })?;

        Ok(Self { archive })
    }

    pub fn entries(&mut self) -> Result<Vec<ApkEntry>> {
        let mut entries = Vec::with_capacity(self.archive.len());

        for index in 0..self.archive.len() {
            let file = self.archive.by_index(index)?;

            entries.push(ApkEntry {
                name: file.name().to_owned(),
                compressed_size: file.compressed_size(),
                uncompressed_size: file.size(),
                compression_method: format!("{:?}", file.compression()),
            });
        }

        Ok(entries)
    }

    pub fn read_required_file(&mut self, name: &str) -> Result<Vec<u8>> {
        let mut file = self.archive.by_name(name).map_err(|error| {
            FenestraError::with_source(
                format!("APK does not contain required file `{name}`"),
                error,
            )
        })?;

        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data)?;

        Ok(data)
    }

    pub fn read_optional_file(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        let mut file = match self.archive.by_name(name) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(error) => return Err(error.into()),
        };

        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data)?;

        Ok(Some(data))
    }
}

pub struct CachedApk {
    path: PathBuf,
    archive: Mutex<ApkArchive>,
    files: Mutex<HashMap<String, Option<Arc<[u8]>>>>,
    xml_events: Mutex<HashMap<String, Arc<[XmlEvent]>>>,
    resources: OnceLock<Option<Arc<ResourceTable>>>,
    resource_id_names: OnceLock<Arc<BTreeMap<i32, String>>>,
}

impl CachedApk {
    pub fn open(path: &Path) -> Result<Arc<Self>> {
        let archive = ApkArchive::open(path)?;
        Ok(Arc::new(Self {
            path: path.to_path_buf(),
            archive: Mutex::new(archive),
            files: Mutex::new(HashMap::new()),
            xml_events: Mutex::new(HashMap::new()),
            resources: OnceLock::new(),
            resource_id_names: OnceLock::new(),
        }))
    }

    pub fn open_with_resources(
        path: &Path,
        resources: Option<Arc<ResourceTable>>,
    ) -> Result<Arc<Self>> {
        let cached = Self::open(path)?;
        if let Some(table) = resources {
            let _ = cached.resources.set(Some(table));
        }
        Ok(cached)
    }

    pub fn read_optional_file(&self, name: &str) -> Result<Option<Arc<[u8]>>> {
        if let Some(cached) = self
            .files
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(name)
            .cloned()
        {
            return Ok(cached);
        }

        let bytes = self
            .archive
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .read_optional_file(name)?
            .map(Arc::<[u8]>::from);
        self.files
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(name.to_owned(), bytes.clone());
        Ok(bytes)
    }

    pub fn read_required_file(&self, name: &str) -> Result<Arc<[u8]>> {
        self.read_optional_file(name)?.ok_or_else(|| {
            FenestraError::new(format!("APK does not contain required file `{name}`"))
        })
    }

    pub fn list_entries(&self) -> Result<Vec<String>> {
        let entries = self
            .archive
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entries()?;
        Ok(entries.into_iter().map(|entry| entry.name).collect())
    }

    pub fn read_xml_events(&self, name: &str) -> Result<Arc<[XmlEvent]>> {
        if let Some(cached) = self
            .xml_events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(name)
            .cloned()
        {
            return Ok(cached);
        }

        let data = self.read_required_file(name)?;
        let events =
            Arc::<[XmlEvent]>::from(binary_xml::parse_binary_xml(&data).map_err(|error| {
                FenestraError::with_source(format!("failed to parse binary XML `{name}`"), error)
            })?);
        self.xml_events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(name.to_owned(), Arc::clone(&events));
        Ok(events)
    }

    pub fn resources(&self) -> Result<Option<Arc<ResourceTable>>> {
        if let Some(cached) = self.resources.get() {
            return Ok(cached.clone());
        }

        let parsed = self
            .read_optional_file("resources.arsc")?
            .map(ResourceTable::parse)
            .transpose()?
            .map(Arc::new);
        let _ = self.resources.set(parsed.clone());
        Ok(self.resources.get().cloned().unwrap_or(parsed))
    }

    pub fn required_resources(&self) -> Result<Arc<ResourceTable>> {
        self.resources()?.ok_or_else(|| {
            FenestraError::new(format!(
                "APK `{}` does not contain required file `resources.arsc`",
                self.path.display()
            ))
        })
    }

    pub fn resource_id_names(&self) -> Result<Arc<BTreeMap<i32, String>>> {
        if let Some(cached) = self.resource_id_names.get() {
            return Ok(Arc::clone(cached));
        }

        let table = self.required_resources()?;
        let names = Arc::new(
            table
                .resource_id_name_index()?
                .into_iter()
                .map(|(resource_id, name)| (resource_id as i32, name))
                .collect::<BTreeMap<i32, String>>(),
        );
        let _ = self.resource_id_names.set(Arc::clone(&names));
        Ok(self
            .resource_id_names
            .get()
            .map(Arc::clone)
            .unwrap_or(names))
    }
}
