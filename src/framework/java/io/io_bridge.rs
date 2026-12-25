use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::rc::Rc;

use crate::capability_fs::MetadataKind;
use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::external_storage::ExternalStorageAccess;
use crate::framework::java::io::streams::{bytes_in_range, store_bytes};
use crate::framework::java::net::errors;
use crate::framework::java_calls::export;
use crate::framework::javax::net::ssl::values::{string_value, text_of};
use crate::framework::state::OpenFile;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

const OS: &str = "Llibcore/io/Os;";
const FILE_DESCRIPTOR: &str = "Ljava/io/FileDescriptor;";
const IO_EXCEPTION: &str = "Ljava/io/IOException;";

pub(crate) const ACCESS_MODE: i32 = 3;
pub(crate) const O_CREAT: i32 = 64;
pub(crate) const O_EXCL: i32 = 128;
pub(crate) const O_TRUNC: i32 = 512;
pub(crate) const O_APPEND: i32 = 1024;
const NO_SUCH_FILE: i32 = 2;
const PERMISSION_DENIED: i32 = 13;
const BAD_FILE_DESCRIPTOR: i32 = 9;
const NO_SPACE_LEFT: i32 = 28;
const INVALID_ARGUMENT: i32 = 22;
const IO_ERROR: i32 = 5;

const fn plain_class(
    descriptor: &'static str,
    modifiers: u32,
    static_fields: &'static [StaticFieldSpec],
    methods: &'static [MethodSpec],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers,
        new_instance: None,
        enum_constants: &[],
        static_fields,
        instance_fields: &[],
        methods,
    }
}

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: libcore IoBridge.java#open, read, write, closeAndSignalBlockedThreads
    plain_class(
        "Llibcore/io/IoBridge;",
        ACC_PUBLIC | ACC_FINAL,
        &[],
        methods![
            "open" "(Ljava/lang/String;I)Ljava/io/FileDescriptor;" => open,
            "read" "(Ljava/io/FileDescriptor;[BII)I" => read,
            "write" "(Ljava/io/FileDescriptor;[BII)V" => write,
            "closeAndSignalBlockedThreads" "(Ljava/io/FileDescriptor;)V" => close,
        ],
    ),
    // cite: libcore Libcore.java#os
    plain_class(
        "Llibcore/io/Libcore;",
        ACC_PUBLIC | ACC_FINAL,
        &[StaticFieldSpec {
            name: "os",
            type_descriptor: OS,
            value: StaticFieldValue::Dynamic(|_| {
                Some(DexValue::Reference(Rc::from("Llibcore/io/Os;:engine")))
            }),
        }],
        &[],
    ),
    // cite: libcore Os.java#access, fstat, ftruncate, lseek, remove, rename, stat, strerror
    plain_class(
        OS,
        ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        &[],
        methods![
            "access" "(Ljava/lang/String;I)Z" => access,
            "remove" "(Ljava/lang/String;)V" => remove,
            "rename" "(Ljava/lang/String;Ljava/lang/String;)V" => rename,
            "stat" "(Ljava/lang/String;)Landroid/system/StructStat;" => status_of_path,
            "lseek" "(Ljava/io/FileDescriptor;JI)J" => seek,
            "fstat" "(Ljava/io/FileDescriptor;)Landroid/system/StructStat;" => status,
            "ftruncate" "(Ljava/io/FileDescriptor;J)V" => truncate,
            "strerror" "(I)Ljava/lang/String;" => |call| error_text(call, 1, |(_, text)| text),
        ],
    ),
    // cite: libcore Os.java#fdatasync
    plain_class(
        "Landroid/system/Os;",
        ACC_PUBLIC | ACC_FINAL,
        &[],
        methods!["fdatasync" "(Ljava/io/FileDescriptor;)V" => |call| {
            on_file(call, 0, "fdatasync", |file| file.sync().map(|()| DexExecutionResult::Void))
        }],
    ),
    // cite: libcore OsConstants.java#EACCES, EAGAIN, EEXIST, EINVAL, EISDIR, ELOOP, EMFILE, ENODATA, ENOENT, ENOSPC, ENOSYS, ENOTDIR, ENOTEMPTY, ERANGE, EROFS, EXDEV, O_DSYNC, O_EXCL, O_NOFOLLOW, O_SYNC, S_IFBLK, S_IFCHR, S_IFDIR, S_IFIFO, S_IFLNK, S_IFMT, S_IFREG, S_IRGRP, S_IROTH, S_IRUSR, S_IWGRP, S_IWOTH, S_IWUSR, S_IXGRP, S_IXOTH, S_IXUSR, F_DUPFD_CLOEXEC, F_OK, R_OK, W_OK, X_OK, O_RDONLY, O_WRONLY, O_RDWR, O_CREAT, O_TRUNC, O_APPEND, SEEK_SET, SEEK_CUR, errnoName
    plain_class(
        "Landroid/system/OsConstants;",
        ACC_PUBLIC | ACC_FINAL,
        &[
            StaticFieldSpec::int("F_OK", 0),
            StaticFieldSpec::int("X_OK", 1),
            StaticFieldSpec::int("W_OK", 2),
            StaticFieldSpec::int("R_OK", 4),
            StaticFieldSpec::int("F_DUPFD_CLOEXEC", 1030),
            StaticFieldSpec::int("EACCES", 13),
            StaticFieldSpec::int("EAGAIN", 11),
            StaticFieldSpec::int("EEXIST", 17),
            StaticFieldSpec::int("EINVAL", 22),
            StaticFieldSpec::int("EISDIR", 21),
            StaticFieldSpec::int("ELOOP", 40),
            StaticFieldSpec::int("EMFILE", 24),
            StaticFieldSpec::int("ENODATA", 61),
            StaticFieldSpec::int("ENOENT", 2),
            StaticFieldSpec::int("ENOSPC", 28),
            StaticFieldSpec::int("ENOSYS", 38),
            StaticFieldSpec::int("ENOTDIR", 20),
            StaticFieldSpec::int("ENOTEMPTY", 39),
            StaticFieldSpec::int("ERANGE", 34),
            StaticFieldSpec::int("EROFS", 30),
            StaticFieldSpec::int("EXDEV", 18),
            StaticFieldSpec::int("O_DSYNC", 4096),
            StaticFieldSpec::int("O_EXCL", 128),
            StaticFieldSpec::int("O_NOFOLLOW", 131072),
            StaticFieldSpec::int("O_SYNC", 1052672),
            StaticFieldSpec::int("S_IFBLK", 24576),
            StaticFieldSpec::int("S_IFCHR", 8192),
            StaticFieldSpec::int("S_IFDIR", 16384),
            StaticFieldSpec::int("S_IFIFO", 4096),
            StaticFieldSpec::int("S_IFLNK", 40960),
            StaticFieldSpec::int("S_IFMT", 61440),
            StaticFieldSpec::int("S_IFREG", 32768),
            StaticFieldSpec::int("S_IRGRP", 32),
            StaticFieldSpec::int("S_IROTH", 4),
            StaticFieldSpec::int("S_IRUSR", 256),
            StaticFieldSpec::int("S_IWGRP", 16),
            StaticFieldSpec::int("S_IWOTH", 2),
            StaticFieldSpec::int("S_IWUSR", 128),
            StaticFieldSpec::int("S_IXGRP", 8),
            StaticFieldSpec::int("S_IXOTH", 1),
            StaticFieldSpec::int("S_IXUSR", 64),
            StaticFieldSpec::int("O_RDONLY", 0),
            StaticFieldSpec::int("O_WRONLY", 1),
            StaticFieldSpec::int("O_RDWR", 2),
            StaticFieldSpec::int("O_CREAT", O_CREAT),
            StaticFieldSpec::int("O_TRUNC", O_TRUNC),
            StaticFieldSpec::int("O_APPEND", O_APPEND),
            StaticFieldSpec::int("SEEK_SET", 0),
            StaticFieldSpec::int("SEEK_CUR", 1),
        ],
        methods!["errnoName" "(I)Ljava/lang/String;" => |call| error_text(call, 0, |(name, _)| name)],
    ),
];

// cite: libcore FileDescriptor.java#sync, isSocket
// cite: libcore FileInputStream.java#initIDs, skip0, available0
// cite: libcore FileOutputStream.java#initIDs
// cite: libcore UnixCopyFile.java#transfer
pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    (
        "Ljava/io/FileDescriptor;",
        methods![
            "sync" "()V" => sync_descriptor,
            "isSocket" "(I)Z" => |_| Ok(Some(DexExecutionResult::Int(0))),
        ],
    ),
    (
        "Ljava/io/FileInputStream;",
        methods![
            "initIDs" "()V" => |_| Ok(Some(DexExecutionResult::Void)),
            "skip0" "(J)J" => skip_stream,
            "available0" "()I" => available_in_stream,
        ],
    ),
    (
        "Ljava/io/FileOutputStream;",
        methods!["initIDs" "()V" => |_| Ok(Some(DexExecutionResult::Void))],
    ),
    (
        "Lsun/nio/fs/UnixCopyFile;",
        methods!["transfer" "(II)V" => transfer],
    ),
];

fn transfer(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Int(to), DexValue::Int(from)]) = call.args() else {
        return Ok(None);
    };
    let (to, from) = (numbered_key(*to), numbered_key(*from));
    let mut resources = call.resources_mut();
    let (Some(mut source), true) = (
        resources.open_files.remove(&from),
        resources.open_files.contains_key(&to),
    ) else {
        drop(resources);
        return Ok(Some(not_open(call, "transfer")));
    };
    let mut copied = Ok(());
    let mut chunk = vec![0u8; 64 * 1024];
    while copied.is_ok() {
        copied = match source.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => match resources.open_files.get_mut(&to) {
                Some(target) => target.write_all(&chunk[..count]),
                None => break,
            },
            Err(error) => Err(error),
        };
    }
    resources.open_files.insert(from, source);
    drop(resources);
    Ok(Some(match copied {
        Ok(()) => DexExecutionResult::Void,
        Err(error) => failed(call, "transfer", &error),
    }))
}

fn sync_descriptor(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(descriptor) = call.arg(0) else {
        return Ok(None);
    };
    let key = file_key(call, descriptor);
    let synced = call
        .resources_mut()
        .open_files
        .get_mut(&key)
        .map(OpenFile::sync);
    Ok(Some(match synced {
        Some(Ok(())) => DexExecutionResult::Void,
        _ => errors::throw(call, "Ljava/io/SyncFailedException;", "sync failed"),
    }))
}

fn on_stream_file(
    call: &mut FrameworkCall<'_>,
    function: &str,
    run: impl FnOnce(&mut OpenFile) -> std::io::Result<DexExecutionResult>,
) -> HandlerResult {
    let Some(stream) = call.arg(0) else {
        return Ok(None);
    };
    let field = DexFieldId {
        class_descriptor: "Ljava/io/FileInputStream;".to_owned(),
        type_descriptor: FILE_DESCRIPTOR.to_owned(),
        name: "fd".to_owned(),
    };
    let Some(descriptor) = call.read_field(stream, &field) else {
        return Ok(None);
    };
    let key = file_key(call, &descriptor);
    let outcome = call.resources_mut().open_files.get_mut(&key).map(run);
    Ok(Some(match outcome {
        Some(Ok(result)) => result,
        Some(Err(error)) => failed(call, function, &error),
        None => not_open(call, function),
    }))
}

fn skip_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(count)) = call.arg(1) else {
        return Ok(None);
    };
    let count = *count;
    on_stream_file(call, "lseek", |file| {
        let start = file.seek(SeekFrom::Current(0))?;
        let end = file.seek(SeekFrom::Current(count))?;
        Ok(DexExecutionResult::Value(DexValue::Long(
            end as i64 - start as i64,
        )))
    })
}

fn available_in_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    on_stream_file(call, "available", |file| {
        let position = file.seek(SeekFrom::Current(0))?;
        let remaining = file.length()?.saturating_sub(position);
        Ok(DexExecutionResult::Int(
            i32::try_from(remaining).unwrap_or(i32::MAX),
        ))
    })
}

pub(crate) fn numbered_key(number: i32) -> String {
    format!("fd:{number}")
}

fn number_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: FILE_DESCRIPTOR.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "descriptor".to_owned(),
    }
}

// cite: libcore FileDescriptor.java#getInt$, setInt$
pub(crate) fn file_key(call: &FrameworkCall<'_>, descriptor: &DexValue) -> String {
    match call.read_field(descriptor, &number_field()) {
        Some(DexValue::Int(number))
            if call
                .resources()
                .open_files
                .contains_key(&numbered_key(number)) =>
        {
            numbered_key(number)
        }
        _ => call.value_identity_key(descriptor),
    }
}

fn error_text(
    call: &mut FrameworkCall<'_>,
    index: usize,
    pick: fn((&'static str, &'static str)) -> &'static str,
) -> HandlerResult {
    let Some(DexValue::Int(number)) = call.arg(index) else {
        return Ok(None);
    };
    let known = match *number {
        NO_SUCH_FILE => ("ENOENT", "No such file or directory"),
        PERMISSION_DENIED => ("EACCES", "Permission denied"),
        BAD_FILE_DESCRIPTOR => ("EBADF", "Bad file descriptor"),
        NO_SPACE_LEFT => ("ENOSPC", "No space left on device"),
        INVALID_ARGUMENT => ("EINVAL", "Invalid argument"),
        IO_ERROR => ("EIO", "I/O error"),
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Value(string_value(pick(known)))))
}

// cite: libcore ErrnoException.java#ErrnoException
fn on_file(
    call: &mut FrameworkCall<'_>,
    index: usize,
    function: &str,
    run: impl FnOnce(&mut OpenFile) -> std::io::Result<DexExecutionResult>,
) -> HandlerResult {
    let Some(descriptor) = call.arg(index) else {
        return Ok(None);
    };
    let key = file_key(call, descriptor);
    let outcome = call.resources_mut().open_files.get_mut(&key).map(run);
    let number = match outcome {
        Some(Ok(result)) => return Ok(Some(result)),
        None => BAD_FILE_DESCRIPTOR,
        Some(Err(error)) => match error.kind() {
            std::io::ErrorKind::PermissionDenied => BAD_FILE_DESCRIPTOR,
            std::io::ErrorKind::InvalidInput => INVALID_ARGUMENT,
            std::io::ErrorKind::StorageFull => NO_SPACE_LEFT,
            _ => IO_ERROR,
        },
    };
    errno_exception(call, function, number)
}

fn errno_exception(call: &FrameworkCall<'_>, function: &str, number: i32) -> HandlerResult {
    let exception = call.vm().new_java_object(
        "Landroid/system/ErrnoException;",
        &["Ljava/lang/String;", "I"],
        &[string_value(function), DexValue::Int(number)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Throw(exception)))
}

fn visible_size(call: &FrameworkCall<'_>, path: &str) -> Option<u64> {
    if let Some(bytes) = call.vm().read_virtual_guest_file(path) {
        return Some(bytes.len() as u64);
    }
    call.vm()
        .resolved_guest_path(path, ExternalStorageAccess::Read)
        .and_then(|path| path.metadata().ok())
        .filter(|metadata| metadata.kind != MetadataKind::Symlink)
        .map(|metadata| metadata.len)
}

fn access(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const EXECUTE: i32 = 1;
    const WRITE: i32 = 2;
    const OWNER_EXECUTES: u32 = 0o100;
    let Some([_, path, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    let Some(path) = text_of(call, path) else {
        return Ok(None);
    };
    let writes = mode & WRITE != 0;
    let kind = if writes {
        ExternalStorageAccess::Write
    } else {
        ExternalStorageAccess::Read
    };
    let resolved = call.vm().resolved_guest_path(&path, kind);
    let allowed = match *mode {
        0 => visible_size(call, &path).is_some(),
        EXECUTE => resolved
            .and_then(|path| path.mode().ok())
            .is_some_and(|mode| mode & OWNER_EXECUTES != 0),
        _ => resolved.is_some_and(|path| path.can_access(writes).unwrap_or(false)),
    };
    if allowed {
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    errno_exception(call, "access", PERMISSION_DENIED)
}

fn remove(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(path) = call.arg(1).and_then(|path| text_of(call, path)) else {
        return Ok(None);
    };
    if call.vm().delete_guest_file(&path) {
        return Ok(Some(DexExecutionResult::Void));
    }
    errno_exception(call, "remove", PERMISSION_DENIED)
}

fn rename(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let path = |index| call.arg(index).and_then(|path| text_of(call, path));
    let (Some(from), Some(to)) = (path(1), path(2)) else {
        return Ok(None);
    };
    if call.vm().rename_guest_file(&from, &to) {
        return Ok(Some(DexExecutionResult::Void));
    }
    errno_exception(call, "rename", PERMISSION_DENIED)
}

fn status_of_path(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(path) = call.arg(1).and_then(|path| text_of(call, path)) else {
        return Ok(None);
    };
    match visible_size(call, &path) {
        Some(size) => new_status(call, size as i64),
        None => errno_exception(call, "stat", NO_SUCH_FILE),
    }
}

fn open(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([path, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(path) = text_of(call, path) else {
        return Ok(None);
    };
    let writes = flags & ACCESS_MODE != 0;
    let file = match call.vm().open_guest_file(&path, *flags) {
        Ok(file) => file,
        Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
    };
    let descriptor = call.alloc_object(FILE_DESCRIPTOR);
    let identity = call.value_identity_key(&descriptor);
    let mut resources = call.resources_mut();
    let number = resources.take_descriptor();
    if writes {
        resources.writable_fd_paths.insert(identity, path);
    }
    resources.open_files.insert(numbered_key(number), file);
    drop(resources);
    call.write_field(&descriptor, &number_field(), DexValue::Int(number));
    Ok(Some(DexExecutionResult::Value(descriptor)))
}

fn close(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(descriptor) = call.arg(0) else {
        return Ok(None);
    };
    let key = file_key(call, descriptor);
    let identity = call.value_identity_key(descriptor);
    let mut resources = call.resources_mut();
    resources.open_files.remove(&key);
    resources.writable_fd_paths.remove(&identity);
    Ok(Some(DexExecutionResult::Void))
}

fn failed(call: &FrameworkCall<'_>, function: &str, error: &std::io::Error) -> DexExecutionResult {
    errors::throw(call, IO_EXCEPTION, &format!("{function} failed: {error}"))
}

fn not_open(call: &FrameworkCall<'_>, function: &str) -> DexExecutionResult {
    let message = format!("{function} failed: EBADF (Bad file descriptor)");
    errors::throw(call, IO_EXCEPTION, &message)
}

fn read(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args()
    else {
        return Ok(None);
    };
    let mut bytes = export!(bytes_in_range(call, array, *offset, *length));
    let key = file_key(call, descriptor);
    let count = match call.resources_mut().open_files.get_mut(&key) {
        Some(file) => file.read(&mut bytes),
        None => return Ok(Some(not_open(call, "read"))),
    };
    let count = match count {
        Ok(count) => count,
        Err(error) => return Ok(Some(failed(call, "read", &error))),
    };
    store_bytes(call, array, *offset, &bytes[..count]);
    let at_end = count == 0 && *length != 0;
    Ok(Some(DexExecutionResult::Int(if at_end {
        -1
    } else {
        count as i32
    })))
}

fn write(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args()
    else {
        return Ok(None);
    };
    let bytes = export!(bytes_in_range(call, array, *offset, *length));
    let key = file_key(call, descriptor);
    let written = match call.resources_mut().open_files.get_mut(&key) {
        Some(file) => file.write_all(&bytes),
        None => return Ok(Some(not_open(call, "write"))),
    };
    Ok(Some(match written {
        Ok(()) => DexExecutionResult::Void,
        Err(error) => failed(call, "write", &error),
    }))
}

fn seek(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, _, DexValue::Long(offset), _, DexValue::Int(from)]) = call.args() else {
        return Ok(None);
    };
    let target = match from {
        0 => SeekFrom::Start(*offset as u64),
        1 => SeekFrom::Current(*offset),
        _ => SeekFrom::End(*offset),
    };
    on_file(call, 1, "lseek", |file| {
        let position = file.seek(target)?;
        Ok(DexExecutionResult::Value(DexValue::Long(position as i64)))
    })
}

fn truncate(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(length)) = call.arg(2) else {
        return Ok(None);
    };
    let length = *length as u64;
    on_file(call, 1, "ftruncate", |file| {
        file.set_length(length).map(|()| DexExecutionResult::Void)
    })
}

fn status(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let size = on_file(call, 1, "fstat", |file| {
        let length = file.length()?;
        Ok(DexExecutionResult::Value(DexValue::Long(length as i64)))
    })?;
    let Some(DexExecutionResult::Value(DexValue::Long(size))) = size else {
        return Ok(size);
    };
    new_status(call, size)
}

// cite: libcore StructStat.java#StructStat
fn new_status(call: &FrameworkCall<'_>, size: i64) -> HandlerResult {
    const REGULAR_FILE: i32 = 0o100_600;
    const BLOCK: i64 = 4096;
    let (int, long) = (DexValue::Int, DexValue::Long);
    let result = call.vm().new_java_object(
        "Landroid/system/StructStat;",
        &[
            "J", "J", "I", "J", "I", "I", "J", "J", "J", "J", "J", "J", "J",
        ],
        &[
            long(0),
            long(0),
            int(REGULAR_FILE),
            long(1),
            int(0),
            int(0),
            long(0),
            long(size),
            long(0),
            long(0),
            long(0),
            long(BLOCK),
            long((size + 511) / 512),
        ],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(result)))
}

impl OpenFile {
    pub(crate) fn sync(&mut self) -> std::io::Result<()> {
        match self {
            Self::Stored(file) => file.sync_data(),
            Self::Made(_) => Ok(()),
        }
    }

    pub(crate) fn length(&mut self) -> std::io::Result<u64> {
        match self {
            Self::Stored(file) => file.metadata().map(|metadata| metadata.len()),
            Self::Made(content) => Ok(content.get_ref().len() as u64),
        }
    }

    pub(crate) fn set_length(&mut self, length: u64) -> std::io::Result<()> {
        match self {
            Self::Stored(file) => file.set_len(length),
            Self::Made(_) => Err(std::io::ErrorKind::InvalidInput.into()),
        }
    }

    pub(crate) fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Stored(file) => file.read(bytes),
            Self::Made(content) => content.read(bytes),
        }
    }

    pub(crate) fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        match self {
            Self::Stored(file) => file.write_all(bytes),
            Self::Made(_) => Err(std::io::ErrorKind::PermissionDenied.into()),
        }
    }

    pub(crate) fn seek(&mut self, target: SeekFrom) -> std::io::Result<u64> {
        match self {
            Self::Stored(file) => file.seek(target),
            Self::Made(content) => content.seek(target),
        }
    }

    pub(crate) fn made(content: Vec<u8>) -> Self {
        Self::Made(Cursor::new(content))
    }
}
