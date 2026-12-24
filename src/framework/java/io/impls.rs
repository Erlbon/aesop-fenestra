use crate::external_storage::ExternalStorageAccess;
use crate::framework::java::io::io_bridge::{ACCESS_MODE, O_APPEND, O_CREAT, O_EXCL, O_TRUNC};
use crate::framework::prelude::*;

pub(crate) struct OpenFailure {
    pub(crate) kind: std::io::ErrorKind,
    pub(crate) detail: String,
}

impl dyn FrameworkVm + '_ {
    // cite: libcore File.java#File
    // cite: libcore UnixFileSystem.java#prefixLength
    pub(crate) fn new_file(&self, path: &str) -> DexValue {
        let file = self.allocate_object("Ljava/io/File;".to_owned());
        let prefix_length = DexFieldId {
            class_descriptor: "Ljava/io/File;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "prefixLength".to_owned(),
        };
        let absolute = DexValue::Int(i32::from(path.starts_with('/')));
        self.write_stored_instance_field(&file, &file_path_field(), DexValue::String(path.into()));
        self.write_stored_instance_field(&file, &prefix_length, absolute);
        file
    }

    pub(crate) fn delete_guest_file(&self, path: &str) -> bool {
        self.resolved_guest_path(path, ExternalStorageAccess::Write)
            .is_some_and(|path| !path.is_mutation_protected() && path.remove().is_ok())
    }

    pub(crate) fn rename_guest_file(&self, from: &str, to: &str) -> bool {
        let resolved = |path| self.resolved_guest_path(path, ExternalStorageAccess::Write);
        let (Some(from), Some(to)) = (resolved(from), resolved(to)) else {
            return false;
        };
        from.mount() == to.mount()
            && !from.is_mutation_protected()
            && !to.is_mutation_protected()
            && from.rename_to(&to).is_ok()
    }

    pub(crate) fn read_virtual_guest_file(&self, guest_path: &str) -> Option<Vec<u8>> {
        if let Some(fs) = self.guest_filesystem() {
            return fs.read_virtual_file(guest_path);
        }
        crate::guest_filesystem::read_virtual_proc_file(guest_path, &self.bootstrap_process_name())
    }

    pub(crate) fn read_guest_file_bytes(
        &self,
        guest_path: &str,
    ) -> std::result::Result<Vec<u8>, DexValue> {
        if let Some(bytes) = self.read_virtual_guest_file(guest_path) {
            return Ok(bytes);
        }
        let path = self
            .resolved_guest_path_result(guest_path, ExternalStorageAccess::Read)
            .map_err(|detail| self.file_not_found_exception_for_path(guest_path, &detail))?;

        // cite: libcore FileInputStream.java#FileInputStream
        // cite: libcore IoBridge.java#open
        match path.open_read() {
            Ok(mut file) => match file.metadata() {
                Ok(metadata) if !metadata.is_dir() => {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut file, &mut buf).map_err(|error| {
                        self.file_not_found_exception_for_io_error(guest_path, &error)
                    })?;
                    Ok(buf)
                }
                Ok(_) => Err(self.file_not_found_exception_for_path(guest_path, "Is a directory")),
                Err(error) => Err(self.file_not_found_exception_for_io_error(guest_path, &error)),
            },
            Err(error) => Err(self.file_not_found_exception_for_io_error(guest_path, &error)),
        }
    }

    // cite: libcore IoBridge.java#open
    pub(crate) fn open_guest_file(
        &self,
        guest_path: &str,
        flags: i32,
    ) -> std::result::Result<OpenFile, DexValue> {
        self.try_open_guest_file(guest_path, flags)
            .map_err(|failure| self.file_not_found_exception_for_path(guest_path, &failure.detail))
    }

    // cite: libcore IoBridge.java#open
    pub(crate) fn try_open_guest_file(
        &self,
        guest_path: &str,
        flags: i32,
    ) -> std::result::Result<OpenFile, OpenFailure> {
        if let Some(bytes) = self.read_virtual_guest_file(guest_path) {
            return Ok(OpenFile::made(bytes));
        }
        let failure = |kind, detail: &str| OpenFailure {
            kind,
            detail: detail.to_owned(),
        };
        let from_io = |error: std::io::Error| OpenFailure {
            kind: error.kind(),
            detail: guest_io_error_detail(&error),
        };
        let writes = flags & ACCESS_MODE != 0;
        let access = if writes {
            ExternalStorageAccess::Write
        } else {
            ExternalStorageAccess::Read
        };
        let path = self
            .resolved_guest_path_result(guest_path, access)
            .map_err(|detail| failure(std::io::ErrorKind::PermissionDenied, &detail))?;
        if writes && flags & O_CREAT == 0 && path.metadata().is_err() {
            return Err(failure(
                std::io::ErrorKind::NotFound,
                "No such file or directory",
            ));
        }
        let opened = match (writes, flags & O_APPEND != 0, flags & O_TRUNC != 0) {
            (false, _, _) => path.open_read(),
            (true, _, _) if flags & O_EXCL != 0 => path.create_new(),
            (true, true, _) => path.open_append().or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => path.open_truncate(),
                _ => Err(error),
            }),
            (true, false, true) => path.open_truncate(),
            (true, false, false) => path.open_update(),
        };
        let file = opened.map_err(from_io)?;
        if file.metadata().is_ok_and(|metadata| metadata.is_dir()) {
            return Err(failure(std::io::ErrorKind::IsADirectory, "Is a directory"));
        }
        Ok(OpenFile::Stored(file))
    }

    fn file_not_found_exception_for_io_error(
        &self,
        path: &str,
        error: &std::io::Error,
    ) -> DexValue {
        self.file_not_found_exception_for_path(path, &guest_io_error_detail(error))
    }

    fn file_not_found_exception_for_path(&self, path: &str, detail: &str) -> DexValue {
        let exception = self.allocate_object("Ljava/io/FileNotFoundException;".to_owned());
        self.write_stored_instance_field(
            &exception,
            &throwable_detail_message_field(),
            DexValue::String(std::rc::Rc::from(format!("{path}: {detail}"))),
        );

        exception
    }

    // cite: frameworks-base StatFs.java#StatFs
    pub(crate) fn initialize_stat_fs(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::String(path) = &invocation.arguments[1] else {
            return None;
        };

        let Some(resolved) = self.resolved_guest_path(path, ExternalStorageAccess::Read) else {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        };
        let Ok(stats) = resolved.volume_stats() else {
            return Some(DexExecutionResult::Throw(
                self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned()),
            ));
        };

        let receiver = &invocation.arguments[0];
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("blockSize"),
            DexValue::Long(stats.block_size as i64),
        );
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("blockCount"),
            DexValue::Long(stats.total_blocks as i64),
        );
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("freeBlocks"),
            DexValue::Long(stats.free_blocks as i64),
        );
        self.write_stored_instance_field(
            receiver,
            &stat_fs_field("availableBlocks"),
            DexValue::Long(stats.available_blocks as i64),
        );

        Some(DexExecutionResult::Void)
    }

    fn stat_fs_field_value(&self, invocation: &DexInvocation, name: &str) -> Option<i64> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let DexValue::Long(value) =
            self.read_stored_instance_field(&invocation.arguments[0], &stat_fs_field(name))?
        else {
            return None;
        };

        Some(value)
    }

    // cite: frameworks-base StatFs.java#getBlockSizeLong
    pub(crate) fn stat_fs_block_size(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "blockSize")
    }

    // cite: frameworks-base StatFs.java#getBlockCountLong
    pub(crate) fn stat_fs_block_count(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "blockCount")
    }

    // cite: frameworks-base StatFs.java#getFreeBlocksLong
    pub(crate) fn stat_fs_free_blocks(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "freeBlocks")
    }

    // cite: frameworks-base StatFs.java#getFreeBytes
    pub(crate) fn stat_fs_free_bytes(&self, invocation: &DexInvocation) -> Option<i64> {
        let free_blocks = self.stat_fs_field_value(invocation, "freeBlocks")?;
        let block_size = self.stat_fs_field_value(invocation, "blockSize")?;
        Some(free_blocks.wrapping_mul(block_size))
    }

    // cite: frameworks-base StatFs.java#getAvailableBlocksLong
    pub(crate) fn stat_fs_available_blocks(&self, invocation: &DexInvocation) -> Option<i64> {
        self.stat_fs_field_value(invocation, "availableBlocks")
    }

    // cite: frameworks-base StatFs.java#getAvailableBytes
    pub(crate) fn stat_fs_available_bytes(&self, invocation: &DexInvocation) -> Option<i64> {
        let available_blocks = self.stat_fs_field_value(invocation, "availableBlocks")?;
        let block_size = self.stat_fs_field_value(invocation, "blockSize")?;
        Some(available_blocks.wrapping_mul(block_size))
    }

    // cite: frameworks-base StatFs.java#getTotalBytes
    pub(crate) fn stat_fs_total_bytes(&self, invocation: &DexInvocation) -> Option<i64> {
        let total_blocks = self.stat_fs_field_value(invocation, "blockCount")?;
        let block_size = self.stat_fs_field_value(invocation, "blockSize")?;
        Some(total_blocks.wrapping_mul(block_size))
    }

    pub(crate) fn resolved_guest_path(
        &self,
        guest_path: &str,
        access: ExternalStorageAccess,
    ) -> Option<crate::guest_filesystem::ResolvedGuestPath> {
        self.resolved_guest_path_result(guest_path, access).ok()
    }

    fn resolved_guest_path_result(
        &self,
        guest_path: &str,
        access: ExternalStorageAccess,
    ) -> std::result::Result<crate::guest_filesystem::ResolvedGuestPath, String> {
        let filesystem = self
            .guest_filesystem()
            .ok_or_else(|| "guest filesystem is unavailable".to_owned())?;
        filesystem
            .resolve(guest_path, access, self.external_storage_policy())
            .map_err(|error| error.to_string())
    }
}

#[cfg(not(windows))]
pub(crate) fn guest_io_error_detail(error: &std::io::Error) -> String {
    error.to_string()
}

// cite: bionic bionic_errdefs.h#ENOENT, EACCES, EEXIST, EISDIR, ENOTDIR, ENOTEMPTY, EINVAL, ELOOP
#[cfg(windows)]
pub(crate) fn guest_io_error_detail(error: &std::io::Error) -> String {
    const ERROR_CANT_RESOLVE_FILENAME: i32 = 1921;
    if error.raw_os_error() == Some(ERROR_CANT_RESOLVE_FILENAME) {
        return "Too many symbolic links encountered".to_owned();
    }
    let detail = match error.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory",
        std::io::ErrorKind::PermissionDenied => "Permission denied",
        std::io::ErrorKind::AlreadyExists => "File exists",
        std::io::ErrorKind::IsADirectory => "Is a directory",
        std::io::ErrorKind::NotADirectory => "Not a directory",
        std::io::ErrorKind::DirectoryNotEmpty => "Directory not empty",
        std::io::ErrorKind::InvalidInput | std::io::ErrorKind::InvalidFilename => {
            "Invalid argument"
        }
        _ => return error.to_string(),
    };
    detail.to_owned()
}

pub(crate) fn file_path_from_value(program: &dyn FrameworkVm, value: &DexValue) -> Option<String> {
    match value {
        DexValue::Object(_) => {
            let DexValue::String(path) =
                program.read_stored_instance_field(value, &file_path_field())?
            else {
                return None;
            };
            Some(path.to_string())
        }
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::Reference(_)
        | DexValue::String(_) => None,
    }
}

fn stat_fs_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/StatFs;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: name.to_owned(),
    }
}

fn file_path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    }
}

fn throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}

impl dyn FrameworkVm + '_ {}
