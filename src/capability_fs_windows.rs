use std::ffi::{CStr, CString, OsStr};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use windows_sys::Win32::Foundation::{ERROR_CANT_RESOLVE_FILENAME, ERROR_DIRECTORY};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDiskFreeSpaceW, GetFinalPathNameByHandleW, GetVolumePathNameW,
    MoveFileExW, FILE_ADD_FILE, FILE_ADD_SUBDIRECTORY, FILE_ATTRIBUTE_DIRECTORY,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
    FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FILE_TRAVERSE, SYNCHRONIZE, VOLUME_NAME_DOS,
};

static TEMPORARY_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

const PINNED_DIRECTORY_SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;
const DIRECTORY_ACCESS: u32 =
    FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE;

const READ: u32 = 0o400;
const WRITE: u32 = 0o200;
const EXECUTE: u32 = 0o100;

#[derive(Debug, Clone)]
pub struct Directory {
    inner: Arc<PinnedDirectory>,
}

#[derive(Debug)]
struct PinnedDirectory {
    _handle: File,
    path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataKind {
    File,
    Directory,
    Symlink,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metadata {
    pub kind: MetadataKind,
    pub len: u64,
    pub modified_millis: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeStats {
    pub block_size: u64,
    pub total_blocks: u64,
    pub free_blocks: u64,
    pub available_blocks: u64,
}

struct Parent {
    directory: Directory,
    leaf: CString,
}

impl Parent {
    fn path(&self) -> io::Result<PathBuf> {
        self.directory.child_path(&self.leaf)
    }
}

enum Target {
    Directory(Directory),
    Leaf(Parent),
}

impl Directory {
    pub fn open_ambient(path: &Path) -> io::Result<Self> {
        let handle = open_pinned_directory(path)?;
        let path = final_path(&handle)?;
        Ok(Self::from_parts(handle, path))
    }

    pub fn open_child(&self, name: &CStr) -> io::Result<Self> {
        let path = self.child_path(name)?;
        let handle = open_pinned_directory(&path)?;
        Ok(Self::from_parts(handle, path))
    }

    pub fn volume_stats(&self, components: &[CString]) -> io::Result<VolumeStats> {
        // cite: libcore Os.java#statvfs
        let directory = match self.target(components)? {
            Target::Directory(directory) => directory,
            Target::Leaf(parent) => parent.directory,
        };
        volume_stats_for(directory.path())
    }

    pub fn metadata(&self, components: &[CString]) -> io::Result<Metadata> {
        match self.target(components)? {
            Target::Directory(directory) => directory
                .inner
                ._handle
                .metadata()
                .map(|metadata| metadata_from_host(&metadata)),
            Target::Leaf(parent) => {
                fs::symlink_metadata(parent.path()?).map(|metadata| metadata_from_host(&metadata))
            }
        }
    }

    pub fn can_access(&self, components: &[CString], write: bool) -> io::Result<bool> {
        let result = match self.target(components)? {
            Target::Directory(directory) => directory_access(directory.path(), write),
            Target::Leaf(parent) => {
                let path = parent.path()?;
                let metadata = match fs::symlink_metadata(&path) {
                    Ok(metadata) => metadata,
                    Err(_) => return Ok(false),
                };
                if metadata.file_type().is_symlink() {
                    return Ok(false);
                }
                if metadata.is_dir() {
                    parent
                        .directory
                        .open_child(&parent.leaf)
                        .and_then(|directory| directory_access(directory.path(), write))
                } else {
                    let mut options = OpenOptions::new();
                    options.write(write).read(!write);
                    let wanted = if write { WRITE } else { READ };
                    open_leaf_file(&path, &mut options, wanted).map(|_| ())
                }
            }
        };
        match result {
            Ok(()) => Ok(true),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::PermissionDenied
                        | io::ErrorKind::NotFound
                        | io::ErrorKind::NotADirectory
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    pub fn open_read(&self, components: &[CString]) -> io::Result<File> {
        let parent = self.parent(components)?;
        open_leaf_file(&parent.path()?, OpenOptions::new().read(true), READ)
    }

    pub fn read(&self, components: &[CString]) -> io::Result<Vec<u8>> {
        let mut file = self.open_read(components)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn open_truncate(&self, components: &[CString]) -> io::Result<File> {
        let parent = self.parent(components)?;
        let mut options = OpenOptions::new();
        options.write(true).create(true);
        let file = open_leaf_file(&parent.path()?, &mut options, WRITE)?;
        file.set_len(0)?;
        Ok(file)
    }

    pub fn open_update(&self, components: &[CString]) -> io::Result<File> {
        let parent = self.parent(components)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true);
        open_leaf_file(&parent.path()?, &mut options, WRITE)
    }

    pub fn open_append(&self, components: &[CString]) -> io::Result<File> {
        let parent = self.parent(components)?;
        open_leaf_file(&parent.path()?, OpenOptions::new().append(true), WRITE)
    }

    pub fn create_new(&self, components: &[CString]) -> io::Result<File> {
        let parent = self.parent(components)?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        open_leaf_file(&parent.path()?, &mut options, WRITE)
    }

    pub fn mode(&self, components: &[CString]) -> io::Result<u32> {
        mode_of(&self.host_path(components)?)
    }

    pub fn set_mode(&self, components: &[CString], mode: u32) -> io::Result<()> {
        let path = self.host_path(components)?;
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(symlink_error());
        }
        let mut stream = File::create(mode_stream(&path))?;
        write!(stream, "{mode:o}")?;
        stream.set_modified(metadata.modified()?)
    }

    fn host_path(&self, components: &[CString]) -> io::Result<PathBuf> {
        match self.target(components)? {
            Target::Directory(directory) => Ok(directory.path().to_path_buf()),
            Target::Leaf(parent) => parent.path(),
        }
    }

    pub fn mkdir(&self, components: &[CString]) -> io::Result<()> {
        let parent = self.parent(components)?;
        fs::create_dir(parent.path()?)
    }

    pub fn mkdir_all(&self, components: &[CString]) -> io::Result<bool> {
        let mut directories = vec![self.clone()];
        let mut created = false;
        for component in components {
            validate_path_component(component)?;
            if component.as_bytes() == b".." {
                if directories.len() == 1 {
                    return Err(path_escape_error());
                }
                directories.pop();
                continue;
            }

            let parent = directories.last().expect("root capability is retained");
            let child = match parent.open_child(component) {
                Ok(child) => child,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    match fs::create_dir(parent.child_path(component)?) {
                        Ok(()) => created = true,
                        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                        Err(error) => return Err(error),
                    }
                    parent.open_child(component)?
                }
                Err(error) => return Err(error),
            };
            directories.push(child);
        }

        Ok(created)
    }

    pub fn remove(&self, components: &[CString]) -> io::Result<()> {
        let parent = self.parent(components)?;
        let path = parent.path()?;
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0 {
            fs::remove_dir(&path)
        } else {
            fs::remove_file(&path)
        }
    }

    pub fn rename(
        &self,
        from_components: &[CString],
        to: &Directory,
        to_components: &[CString],
    ) -> io::Result<()> {
        let from = self.parent(from_components)?;
        let to = to.parent(to_components)?;
        fs::rename(from.path()?, to.path()?)
    }

    pub fn rename_noreplace(
        &self,
        from_components: &[CString],
        to: &Directory,
        to_components: &[CString],
    ) -> io::Result<()> {
        let from = self.parent(from_components)?;
        let to = to.parent(to_components)?;
        move_file_noreplace(&from.path()?, &to.path()?)
    }

    pub fn read_dir_names(&self, components: &[CString]) -> io::Result<Vec<String>> {
        let directory = self.open_directory_path(components)?;
        let mut names = Vec::new();
        for entry in fs::read_dir(directory.path())? {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string() {
                names.push(name);
            }
        }
        Ok(names)
    }

    pub fn atomic_replace(&self, components: &[CString], bytes: &[u8]) -> io::Result<()> {
        let parent = self.parent(components)?;
        let destination = parent.path()?;
        let (temporary, mut file) = create_temporary(&parent.directory, &parent.leaf)?;
        let result = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &destination)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    pub fn parent_directory_and_leaf(
        &self,
        components: &[CString],
    ) -> io::Result<(Directory, CString)> {
        let parent = self.parent(components)?;
        Ok((parent.directory, parent.leaf))
    }

    pub(crate) fn leaf_host_path(&self, name: &CStr) -> io::Result<PathBuf> {
        let path = self.child_path(name)?;
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => Err(symlink_error()),
            Ok(_) => Ok(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
            Err(error) => Err(error),
        }
    }

    fn from_parts(handle: File, path: PathBuf) -> Self {
        Self {
            inner: Arc::new(PinnedDirectory {
                _handle: handle,
                path,
            }),
        }
    }

    fn path(&self) -> &Path {
        &self.inner.path
    }

    fn child_path(&self, name: &CStr) -> io::Result<PathBuf> {
        validate_leaf_component(name)?;
        Ok(self.path().join(host_name(name)?))
    }

    fn open_directory_path(&self, components: &[CString]) -> io::Result<Directory> {
        let mut directories = vec![self.clone()];
        for component in components {
            validate_path_component(component)?;
            if component.as_bytes() == b".." {
                if directories.len() == 1 {
                    return Err(path_escape_error());
                }
                directories.pop();
                continue;
            }
            let parent = directories.last().expect("root capability is retained");
            let child = parent.open_child(component)?;
            directories.push(child);
        }
        Ok(directories.pop().expect("root capability is retained"))
    }

    fn parent(&self, components: &[CString]) -> io::Result<Parent> {
        match self.target(components)? {
            Target::Leaf(parent) => Ok(parent),
            Target::Directory(_) => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "path does not name a removable leaf",
            )),
        }
    }

    fn target(&self, components: &[CString]) -> io::Result<Target> {
        let mut directories = vec![self.clone()];
        for (index, component) in components.iter().enumerate() {
            validate_path_component(component)?;
            if component.as_bytes() == b".." {
                if directories.len() == 1 {
                    return Err(path_escape_error());
                }
                directories.pop();
                continue;
            }

            if index + 1 == components.len() {
                return Ok(Target::Leaf(Parent {
                    directory: directories.pop().expect("root capability is retained"),
                    leaf: component.clone(),
                }));
            }

            let parent = directories.last().expect("root capability is retained");
            let child = parent.open_child(component)?;
            directories.push(child);
        }

        Ok(Target::Directory(
            directories.pop().expect("root capability is retained"),
        ))
    }
}

fn open_pinned_directory(path: &Path) -> io::Result<File> {
    let handle = OpenOptions::new()
        .access_mode(DIRECTORY_ACCESS)
        .share_mode(PINNED_DIRECTORY_SHARE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = handle.metadata()?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(io::Error::from_raw_os_error(ERROR_DIRECTORY as i32));
    }
    Ok(handle)
}

fn mode_stream(path: &Path) -> PathBuf {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":mode");
    PathBuf::from(stream)
}

fn mode_of(path: &Path) -> io::Result<u32> {
    let stored = fs::read_to_string(mode_stream(path))
        .ok()
        .and_then(|mode| u32::from_str_radix(&mode, 8).ok());
    match stored {
        Some(mode) => Ok(mode),
        None if fs::symlink_metadata(path)?.is_dir() => Ok(READ | WRITE | EXECUTE),
        None => Ok(READ | WRITE),
    }
}

fn check_mode(path: &Path, wanted: u32) -> io::Result<()> {
    if mode_of(path).is_ok_and(|mode| mode & wanted == 0) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn open_leaf_file(path: &Path, options: &mut OpenOptions, wanted: u32) -> io::Result<File> {
    check_mode(path, wanted)?;
    let file = options
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if file.metadata()?.file_type().is_symlink() {
        return Err(symlink_error());
    }
    Ok(file)
}

fn directory_access(path: &Path, write: bool) -> io::Result<()> {
    check_mode(path, if write { WRITE } else { READ })?;
    let access = if write {
        FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY | SYNCHRONIZE
    } else {
        FILE_LIST_DIRECTORY | SYNCHRONIZE
    };
    OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map(|_| ())
}

fn final_path(handle: &File) -> io::Result<PathBuf> {
    let raw = handle.as_raw_handle();
    let mut buffer = vec![0u16; 512];
    loop {
        let length = unsafe {
            GetFinalPathNameByHandleW(
                raw,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        } as usize;
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        if length < buffer.len() {
            buffer.truncate(length);
            return Ok(PathBuf::from(std::ffi::OsString::from_wide(&buffer)));
        }
        buffer.resize(length + 1, 0);
    }
}

fn volume_stats_for(path: &Path) -> io::Result<VolumeStats> {
    let wide_path = wide_null(path.as_os_str());
    let mut root = vec![0u16; wide_path.len() + 1];
    if unsafe { GetVolumePathNameW(wide_path.as_ptr(), root.as_mut_ptr(), root.len() as u32) } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut sectors_per_cluster = 0u32;
    let mut bytes_per_sector = 0u32;
    let mut free_clusters = 0u32;
    let mut total_clusters = 0u32;
    if unsafe {
        GetDiskFreeSpaceW(
            root.as_ptr(),
            &mut sectors_per_cluster,
            &mut bytes_per_sector,
            &mut free_clusters,
            &mut total_clusters,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut available_bytes = 0u64;
    let mut total_bytes = 0u64;
    let mut free_bytes = 0u64;
    if unsafe {
        GetDiskFreeSpaceExW(
            wide_path.as_ptr(),
            &mut available_bytes,
            &mut total_bytes,
            &mut free_bytes,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let block_size = u64::from(sectors_per_cluster) * u64::from(bytes_per_sector);
    if block_size == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "volume reported a zero cluster size",
        ));
    }
    Ok(VolumeStats {
        block_size,
        total_blocks: total_bytes / block_size,
        free_blocks: free_bytes / block_size,
        available_blocks: available_bytes / block_size,
    })
}

fn move_file_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    let from = wide_null(from.as_os_str());
    let to = wide_null(to.as_os_str());
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn wide_null(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

fn host_name(name: &CStr) -> io::Result<&OsStr> {
    name.to_str().map(OsStr::new).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "path component is not valid UTF-8",
        )
    })
}

fn validate_path_component(component: &CStr) -> io::Result<()> {
    if component.to_bytes() == b".." {
        return Ok(());
    }
    validate_leaf_component(component)
}

fn validate_leaf_component(component: &CStr) -> io::Result<()> {
    let bytes = component.to_bytes();
    if bytes.is_empty()
        || matches!(bytes, b"." | b"..")
        || bytes.iter().any(|byte| matches!(byte, b'/' | b'\\' | b':'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "directory capability requires one relative path component",
        ));
    }
    Ok(())
}

fn metadata_from_host(metadata: &fs::Metadata) -> Metadata {
    let file_type = metadata.file_type();
    let kind = if file_type.is_symlink() {
        MetadataKind::Symlink
    } else if file_type.is_dir() {
        MetadataKind::Directory
    } else if file_type.is_file() {
        MetadataKind::File
    } else {
        MetadataKind::Other
    };
    let modified_millis = match metadata.modified() {
        Ok(modified) => match modified.duration_since(UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_millis()).unwrap_or(i64::MAX),
            Err(before) => i64::try_from(before.duration().as_millis())
                .map(|millis| -millis)
                .unwrap_or(i64::MIN),
        },
        Err(_) => 0,
    };
    Metadata {
        kind,
        len: metadata.len(),
        modified_millis,
    }
}

fn create_temporary(parent: &Directory, destination: &CStr) -> io::Result<(PathBuf, File)> {
    for _ in 0..128 {
        let sequence = TEMPORARY_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let name = CString::new(format!(
            ".{}.aesopfenestra-{}-{sequence}",
            destination.to_string_lossy(),
            std::process::id()
        ))
        .expect("generated temporary filename has no NUL");
        let path = parent.child_path(&name)?;
        match open_leaf_file(
            &path,
            OpenOptions::new().write(true).create_new(true),
            WRITE,
        ) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "failed to allocate a unique temporary filename",
    ))
}

fn symlink_error() -> io::Error {
    io::Error::from_raw_os_error(ERROR_CANT_RESOLVE_FILENAME as i32)
}

fn path_escape_error() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "relative path escapes its directory capability",
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn held_directory_pins_its_path_against_rename_and_removal() {
        let fixture = Fixture::new("pinned_parent");
        fs::create_dir_all(fixture.root.join("inside")).unwrap();
        fs::create_dir_all(fixture.root.join("empty")).unwrap();
        fs::write(fixture.root.join("inside/value"), b"inside").unwrap();
        let root = Directory::open_ambient(&fixture.root).unwrap();
        let held = root.open_child(c"inside").unwrap();
        let _empty = root.open_child(c"empty").unwrap();

        assert!(fs::rename(fixture.root.join("inside"), fixture.root.join("moved")).is_err());
        assert!(fs::remove_dir(fixture.root.join("empty")).is_err());
        held.open_truncate(&[cstring("value")]).unwrap();

        assert_eq!(fs::read(fixture.root.join("inside/value")).unwrap(), b"");
        assert!(!fixture.root.join("moved").exists());
    }

    #[test]
    fn held_nested_directory_pins_its_ancestors() {
        let fixture = Fixture::new("pinned_ancestor");
        fs::create_dir_all(fixture.root.join("outer/inner")).unwrap();
        let root = Directory::open_ambient(&fixture.root).unwrap();
        let outer = root.open_child(c"outer").unwrap();
        let _inner = outer.open_child(c"inner").unwrap();
        drop(outer);

        assert!(fs::rename(fixture.root.join("outer"), fixture.root.join("moved")).is_err());
    }

    #[test]
    #[ignore = "needs the symlink right (Developer Mode or an elevated shell): cargo test -- --ignored"]
    fn final_symlink_is_rejected() {
        let fixture = Fixture::new("leaf_symlink");
        fs::create_dir(fixture.root.join("inside")).unwrap();
        fs::create_dir(fixture.root.join("outside")).unwrap();
        fs::write(fixture.root.join("outside/value"), b"outside").unwrap();
        std::os::windows::fs::symlink_file(
            fixture.root.join("outside/value"),
            fixture.root.join("inside/value"),
        )
        .expect("symlink creation needs Developer Mode or an elevated shell");
        let root = Directory::open_ambient(&fixture.root).unwrap();

        assert!(root
            .open_truncate(&[cstring("inside"), cstring("value")])
            .is_err());
        assert!(root
            .open_read(&[cstring("inside"), cstring("value")])
            .is_err());
        assert_eq!(
            root.metadata(&[cstring("inside"), cstring("value")])
                .unwrap()
                .kind,
            MetadataKind::Symlink
        );
        assert_eq!(
            fs::read(fixture.root.join("outside/value")).unwrap(),
            b"outside"
        );
    }

    #[test]
    fn directory_junction_is_not_traversed() {
        let fixture = Fixture::new("directory_junction");
        fs::create_dir(fixture.root.join("outside")).unwrap();
        fs::write(fixture.root.join("outside/value"), b"outside").unwrap();
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(fixture.root.join("link"))
            .arg(fixture.root.join("outside"))
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
        let root = Directory::open_ambient(&fixture.root).unwrap();

        assert!(root.open_child(c"link").is_err());
        assert!(root.read(&[cstring("link"), cstring("value")]).is_err());
        assert!(root
            .open_truncate(&[cstring("link"), cstring("value")])
            .is_err());
        assert!(root.mkdir_all(&[cstring("link"), cstring("new")]).is_err());
        assert_eq!(
            root.metadata(&[cstring("link")]).unwrap().kind,
            MetadataKind::Symlink
        );
        assert!(!root.can_access(&[cstring("link")], false).unwrap());
        assert!(Directory::open_ambient(&fixture.root.join("link")).is_err());
        root.remove(&[cstring("link")]).unwrap();
        assert!(!fixture.root.join("outside/new").exists());
        assert_eq!(
            fs::read(fixture.root.join("outside/value")).unwrap(),
            b"outside"
        );
    }

    #[test]
    fn read_dir_names_on_the_capability_root_is_repeatable() {
        let fixture = Fixture::new("read_dir_names_repeatable");
        fs::create_dir(fixture.root.join("alpha")).unwrap();
        fs::create_dir(fixture.root.join("beta")).unwrap();
        let root = Directory::open_ambient(&fixture.root).unwrap();

        let mut first = root.read_dir_names(&[]).unwrap();
        first.sort();
        assert_eq!(first, vec!["alpha".to_owned(), "beta".to_owned()]);

        let nested = root.read_dir_names(&[cstring("alpha")]).unwrap();
        assert!(nested.is_empty());

        let mut second = root.read_dir_names(&[]).unwrap();
        second.sort();
        assert_eq!(second, first);
    }

    #[test]
    fn capability_rejects_separator_drive_and_stream_component_injection() {
        let fixture = Fixture::new("component_injection");
        fs::create_dir(fixture.root.join("inside")).unwrap();
        fs::create_dir(fixture.root.join("outside")).unwrap();
        fs::write(fixture.root.join("outside/value"), b"outside").unwrap();
        let held = Directory::open_ambient(&fixture.root.join("inside")).unwrap();

        for name in [
            "../outside/value",
            "..\\outside\\value",
            "value:stream",
            "C:value",
        ] {
            assert!(held.open_truncate(&[cstring(name)]).is_err(), "{name}");
        }
        let absolute = fixture.root.join("absolute");
        assert!(held
            .open_truncate(&[cstring(absolute.to_str().unwrap())])
            .is_err());
        assert!(held.open_truncate(&[cstring(".."), cstring("x")]).is_err());

        assert_eq!(
            fs::read(fixture.root.join("outside/value")).unwrap(),
            b"outside"
        );
        assert!(!absolute.exists());
        assert!(!fixture.root.join("x").exists());
    }

    #[test]
    fn mkdir_remove_and_metadata_follow_the_capability() {
        let fixture = Fixture::new("mkdir_remove");
        let root = Directory::open_ambient(&fixture.root).unwrap();

        root.mkdir(&[cstring("created")]).unwrap();
        assert_eq!(
            root.metadata(&[cstring("created")]).unwrap().kind,
            MetadataKind::Directory
        );
        let mut file = root
            .create_new(&[cstring("created"), cstring("value")])
            .unwrap();
        file.write_all(b"abc").unwrap();
        drop(file);
        let metadata = root
            .metadata(&[cstring("created"), cstring("value")])
            .unwrap();
        assert_eq!(metadata.kind, MetadataKind::File);
        assert_eq!(metadata.len, 3);
        assert!(metadata.modified_millis > 0);
        assert!(root
            .create_new(&[cstring("created"), cstring("value")])
            .is_err());
        assert!(root.can_access(&[cstring("created")], true).unwrap());
        assert!(root
            .can_access(&[cstring("created"), cstring("value")], false)
            .unwrap());
        assert!(!root.can_access(&[cstring("missing")], false).unwrap());

        root.remove(&[cstring("created"), cstring("value")])
            .unwrap();
        root.remove(&[cstring("created")]).unwrap();
        assert!(!fixture.root.join("created").exists());
    }

    #[test]
    fn rename_moves_between_held_parents() {
        let fixture = Fixture::new("rename_parents");
        fs::create_dir(fixture.root.join("source")).unwrap();
        fs::create_dir(fixture.root.join("destination")).unwrap();
        fs::write(fixture.root.join("source/value"), b"inside").unwrap();
        fs::write(fixture.root.join("destination/renamed"), b"old").unwrap();
        let root = Directory::open_ambient(&fixture.root).unwrap();
        let source = root.open_child(c"source").unwrap();
        let destination = root.open_child(c"destination").unwrap();

        source
            .rename(&[cstring("value")], &destination, &[cstring("renamed")])
            .unwrap();

        assert!(!fixture.root.join("source/value").exists());
        assert_eq!(
            fs::read(fixture.root.join("destination/renamed")).unwrap(),
            b"inside"
        );
    }

    #[test]
    fn rename_noreplace_preserves_an_existing_destination() {
        let fixture = Fixture::new("rename_noreplace");
        fs::write(fixture.root.join("source"), b"source").unwrap();
        fs::write(fixture.root.join("destination"), b"destination").unwrap();
        let root = Directory::open_ambient(&fixture.root).unwrap();

        let error = root
            .rename_noreplace(&[cstring("source")], &root, &[cstring("destination")])
            .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(fixture.root.join("source")).unwrap(), b"source");
        assert_eq!(
            fs::read(fixture.root.join("destination")).unwrap(),
            b"destination"
        );

        root.rename_noreplace(&[cstring("source")], &root, &[cstring("fresh")])
            .unwrap();
        assert_eq!(fs::read(fixture.root.join("fresh")).unwrap(), b"source");
    }

    #[test]
    fn atomic_replace_append_and_mkdir_all_write_inside_the_root() {
        let fixture = Fixture::new("atomic_replace");
        fs::create_dir_all(fixture.root.join("preferences")).unwrap();
        fs::write(fixture.root.join("preferences/store"), b"old").unwrap();
        let held = Directory::open_ambient(&fixture.root).unwrap();

        assert!(held
            .mkdir_all(&[cstring("created"), cstring("nested")])
            .unwrap());
        assert!(!held
            .mkdir_all(&[cstring("created"), cstring("nested")])
            .unwrap());
        held.atomic_replace(&[cstring("preferences"), cstring("store")], b"inside")
            .unwrap();
        let mut file = held
            .open_append(&[cstring("preferences"), cstring("store")])
            .unwrap();
        file.write_all(b"+").unwrap();
        drop(file);

        assert!(fixture.root.join("created/nested").is_dir());
        assert_eq!(
            fs::read(fixture.root.join("preferences/store")).unwrap(),
            b"inside+"
        );
        let names = held.read_dir_names(&[cstring("preferences")]).unwrap();
        assert_eq!(names, vec!["store".to_owned()]);
    }

    #[test]
    fn volume_stats_report_the_host_volume() {
        let fixture = Fixture::new("volume_stats");
        let root = Directory::open_ambient(&fixture.root).unwrap();

        let stats = root.volume_stats(&[]).unwrap();

        assert!(stats.block_size > 0);
        assert!(stats.total_blocks > 0);
        assert!(stats.free_blocks <= stats.total_blocks);
        assert!(stats.available_blocks <= stats.total_blocks);
    }

    fn cstring(value: &str) -> CString {
        CString::new(value).unwrap()
    }

    struct Fixture {
        root: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let sequence = FIXTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "aesopfenestra-capability-fs-{name}-{}-{sequence}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}
