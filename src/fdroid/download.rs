use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::https::read_failure;
use super::{Failure, Folder, Progress};

pub(super) type Fetch<'a> = &'a dyn Fn(&str) -> Result<Box<dyn Read>, Failure>;

#[derive(Debug)]
pub(super) struct RemoteFile {
    name: String,
    pub(super) sha256: String,
    size: u64,
}

impl RemoteFile {
    pub(super) fn from_json(file: &Value) -> Option<Self> {
        let name = file["name"].as_str().filter(|name| is_plain_path(name))?;
        let sha256 = file["sha256"].as_str().filter(|hash| is_sha256(hash))?;
        Some(Self {
            name: name.to_owned(),
            sha256: sha256.to_owned(),
            size: file["size"].as_u64()?,
        })
    }

    pub(super) fn stored_name(&self) -> String {
        let extension = self
            .name
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .filter(|extension| extension.bytes().all(|byte| byte.is_ascii_alphanumeric()))
            .filter(|extension| !extension.is_empty());
        format!("{}.{}", self.sha256, extension.unwrap_or("img"))
    }
}

fn is_plain_path(name: &str) -> bool {
    name.strip_prefix('/').is_some_and(|path| {
        path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-=".contains(&byte))
        })
    })
}

pub(super) fn is_sha256(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) struct Staged {
    path: PathBuf,
}

impl Staged {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub(super) fn to_memory(fetch: Fetch<'_>, name: &str, limit: u64) -> Result<Vec<u8>, Failure> {
    let mut bytes = Vec::new();
    fetch(name)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(read_failure)?;
    if bytes.len() as u64 > limit {
        return Err(Failure::new(
            "index_format",
            format!("F-Droid's {name} is larger than {limit} bytes"),
        ));
    }
    Ok(bytes)
}

pub(super) fn to_staging(
    fetch: Fetch<'_>,
    file: &RemoteFile,
    folder: &Folder,
    progress: &mut Progress,
) -> Result<Staged, Failure> {
    let mut body = fetch(&file.name)?;
    let staged = Staged {
        path: folder.staging().join(format!("{}.part", file.sha256)),
    };
    let disk = |error| Failure::disk(&staged.path, error);
    let mut output = File::create(&staged.path).map_err(disk)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut done = 0;
    loop {
        progress.report("download", done, file.size);
        let count = body.read(&mut buffer).map_err(read_failure)?;
        done += count as u64;
        if count == 0 || done > file.size {
            break;
        }
        hasher.update(&buffer[..count]);
        output.write_all(&buffer[..count]).map_err(disk)?;
    }
    if done != file.size || format!("{:x}", hasher.finalize()) != file.sha256 {
        return Err(Failure::new(
            "hash_mismatch",
            format!("{} is not the file F-Droid signed for", file.name),
        ));
    }
    Ok(staged)
}
