use std::hash::{Hash, Hasher};

use crate::capability_fs::MetadataKind;
use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::external_storage::ExternalStorageAccess;
use crate::framework::java::io::io_bridge::{numbered_key, O_CREAT};
use crate::framework::java::io::streams::bytes_in_range;
use crate::framework::java::lang::system_math::user_name;
use crate::framework::javax::net::ssl::values::byte_array;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, ACC_FINAL, ACC_PUBLIC,
};
use crate::guest_filesystem::{canonical_guest_path, ResolvedGuestPath};

const ATTRIBUTES: &str = "Lsun/nio/fs/UnixFileAttributes;";
const REGULAR_FILE: i32 = 0o100_000;
const DIRECTORY: i32 = 0o040_000;
const SYMBOLIC_LINK: i32 = 0o120_777;
const NEW_FILE: i32 = 0o600;
const NEW_DIRECTORY: i32 = 0o700;
const PERMISSIONS: i32 = 0o777;
const EXECUTE: i32 = 1;
const WRITE: i32 = 2;
const OWNER_EXECUTES: i32 = 0o100;
const OWNER: i32 = 0o700;

const EPERM: i32 = 1;
const ENOENT: i32 = 2;
const EIO: i32 = 5;
const EACCES: i32 = 13;
const EEXIST: i32 = 17;
const EXDEV: i32 = 18;
const ENOTDIR: i32 = 20;
const EISDIR: i32 = 21;
const EINVAL: i32 = 22;
const ENOSPC: i32 = 28;
const ENOTEMPTY: i32 = 39;

// cite: libcore UnixNativeDispatcher.java#getcwd, open, close, unlink, rename, mkdir, rmdir, realpath, stat, lstat, fstat, chmod, access, exists, opendir, readdir, closedir, utimes, strerror, getpwuid, getgrgid, getpwnam, getgrnam, chown, lchown, link, symlink, readlink, mknod, birthtimeSupported
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Lsun/nio/fs/UnixNativeDispatcher;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: methods![
        "getcwd" "()[B" => |call| Ok(Some(DexExecutionResult::Value(byte_array(call, b"/")))),
        "open" "(Lsun/nio/fs/UnixPath;II)I" => open,
        "close" "(I)V" => close,
        "unlink" "(Lsun/nio/fs/UnixPath;)V" => unlink,
        "rename" "(Lsun/nio/fs/UnixPath;Lsun/nio/fs/UnixPath;)V" => rename,
        "mkdir" "(Lsun/nio/fs/UnixPath;I)V" => mkdir,
        "rmdir" "(Lsun/nio/fs/UnixPath;)V" => rmdir,
        "realpath" "(Lsun/nio/fs/UnixPath;)[B" => realpath,
        "stat" "(Lsun/nio/fs/UnixPath;Lsun/nio/fs/UnixFileAttributes;)V" => stat,
        "stat" "(Lsun/nio/fs/UnixPath;)I" => stat_code,
        "lstat" "(Lsun/nio/fs/UnixPath;Lsun/nio/fs/UnixFileAttributes;)V" => stat,
        "fstat" "(ILsun/nio/fs/UnixFileAttributes;)V" => fstat,
        "access" "(Lsun/nio/fs/UnixPath;I)V" => access,
        "exists" "(Lsun/nio/fs/UnixPath;)Z" => exists,
        "opendir" "(Lsun/nio/fs/UnixPath;)J" => opendir,
        "readdir" "(J)[B" => readdir,
        "closedir" "(J)V" => closedir,
        "utimes" "(Lsun/nio/fs/UnixPath;JJ)V" => utimes,
        "strerror" "(I)[B" => strerror,
        "chmod" "(Lsun/nio/fs/UnixPath;I)V" => chmod,
        "chown" "(Lsun/nio/fs/UnixPath;II)V" => chown,
        "lchown" "(Lsun/nio/fs/UnixPath;II)V" => chown,
        "link" "(Lsun/nio/fs/UnixPath;Lsun/nio/fs/UnixPath;)V" => |call| failure(call, EACCES),
        "symlink" "([BLsun/nio/fs/UnixPath;)V" => |call| failure(call, EPERM),
        "readlink" "(Lsun/nio/fs/UnixPath;)[B" => readlink,
        "mknod" "(Lsun/nio/fs/UnixPath;IJ)V" => |call| failure(call, EPERM),
        "getpwuid" "(I)[B" => user_of_number,
        "getgrgid" "(I)[B" => user_of_number,
        "getpwnam" "(Ljava/lang/String;)I" => number_of_user,
        "getgrnam" "(Ljava/lang/String;)I" => number_of_user,
        "birthtimeSupported" "()Z" => |_| Ok(Some(DexExecutionResult::Int(0))),
    ],
}];

struct Status {
    mode: i32,
    size: i64,
    modified_millis: i64,
    key: i64,
}

fn errno_of(kind: std::io::ErrorKind) -> i32 {
    match kind {
        std::io::ErrorKind::PermissionDenied => EACCES,
        std::io::ErrorKind::NotFound => ENOENT,
        std::io::ErrorKind::AlreadyExists => EEXIST,
        std::io::ErrorKind::IsADirectory => EISDIR,
        std::io::ErrorKind::NotADirectory => ENOTDIR,
        std::io::ErrorKind::DirectoryNotEmpty => ENOTEMPTY,
        std::io::ErrorKind::InvalidInput => EINVAL,
        std::io::ErrorKind::StorageFull => ENOSPC,
        _ => EIO,
    }
}

// cite: libcore UnixException.java#UnixException
fn failure(call: &FrameworkCall<'_>, errno: i32) -> HandlerResult {
    let exception = call.vm().new_java_object(
        "Lsun/nio/fs/UnixException;",
        &["I"],
        &[DexValue::Int(errno)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Throw(exception)))
}

fn done(result: std::result::Result<(), i32>, call: &FrameworkCall<'_>) -> HandlerResult {
    match result {
        Ok(()) => Ok(Some(DexExecutionResult::Void)),
        Err(errno) => failure(call, errno),
    }
}

// cite: libcore UnixPath.java#getByteArrayForSysCalls
fn guest_path(call: &FrameworkCall<'_>, index: usize) -> Option<String> {
    let path = call.arg(index)?;
    let array = call
        .vm()
        .try_java_method(
            path,
            "getByteArrayForSysCalls",
            &[],
            "[B",
            &[],
            call.depth(),
        )
        .ok()?
        .ok()?;
    let length = call.vm().array_len(&array)? as i32;
    let Ok(Ok(bytes)) = bytes_in_range(call, &array, 0, length) else {
        return None;
    };
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn resolved(
    call: &FrameworkCall<'_>,
    guest: &str,
    access: ExternalStorageAccess,
) -> std::result::Result<ResolvedGuestPath, i32> {
    call.vm().resolved_guest_path(guest, access).ok_or(EACCES)
}

fn status_of(call: &FrameworkCall<'_>, guest: &str) -> std::result::Result<Status, i32> {
    let key_of = |text: &str| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        (hasher.finish() >> 1) as i64
    };
    if let Some(bytes) = call.vm().read_virtual_guest_file(guest) {
        return Ok(Status {
            mode: REGULAR_FILE | NEW_FILE,
            size: bytes.len() as i64,
            modified_millis: 0,
            key: key_of(guest),
        });
    }
    let path = resolved(call, guest, ExternalStorageAccess::Read)?;
    let metadata = path.metadata().map_err(|error| errno_of(error.kind()))?;
    let permissions = || {
        path.mode()
            .map(|mode| mode as i32)
            .map_err(|error| errno_of(error.kind()))
    };
    Ok(Status {
        mode: match metadata.kind {
            MetadataKind::Directory => DIRECTORY | permissions()?,
            MetadataKind::Symlink => SYMBOLIC_LINK,
            MetadataKind::File | MetadataKind::Other => REGULAR_FILE | permissions()?,
        },
        size: metadata.len as i64,
        modified_millis: metadata.modified_millis,
        key: key_of(guest),
    })
}

// cite: libcore UnixNativeDispatcher.java#stat0, lstat0
fn fill_attributes(call: &FrameworkCall<'_>, attributes: &DexValue, status: &Status) {
    let seconds = status.modified_millis.div_euclid(1000);
    let nanos = status.modified_millis.rem_euclid(1000) * 1_000_000;
    let int = |name: &str, value: i32| (name.to_owned(), "I", DexValue::Int(value));
    let long = |name: &str, value: i64| (name.to_owned(), "J", DexValue::Long(value));
    for (name, type_descriptor, value) in [
        int("st_mode", status.mode),
        long("st_ino", status.key),
        long("st_dev", 1),
        long("st_rdev", 0),
        int("st_nlink", 1),
        int("st_uid", call.vm().process_uid()),
        int("st_gid", call.vm().process_uid()),
        long("st_size", status.size),
        long("st_atime_sec", seconds),
        long("st_atime_nsec", nanos),
        long("st_mtime_sec", seconds),
        long("st_mtime_nsec", nanos),
        long("st_ctime_sec", seconds),
        long("st_ctime_nsec", nanos),
    ] {
        let field = DexFieldId {
            class_descriptor: ATTRIBUTES.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name,
        };
        call.write_field(attributes, &field, value);
    }
}

fn open(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some([_, DexValue::Int(flags), DexValue::Int(mode)])) =
        (guest_path(call, 0), call.args())
    else {
        return Ok(None);
    };
    let is_new = *flags & O_CREAT != 0 && status_of(call, &guest).is_err();
    match call.vm().try_open_guest_file(&guest, *flags) {
        Ok(file) => {
            if is_new && *mode & OWNER != NEW_FILE {
                if let Err(errno) = set_mode(call, &guest, *mode & OWNER) {
                    return failure(call, errno);
                }
            }
            let mut resources = call.resources_mut();
            let number = resources.take_descriptor();
            resources.open_files.insert(numbered_key(number), file);
            Ok(Some(DexExecutionResult::Int(number)))
        }
        Err(failed) => failure(call, errno_of(failed.kind)),
    }
}

fn close(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Int(number)) = call.arg(0) else {
        return Ok(None);
    };
    call.resources_mut()
        .open_files
        .remove(&numbered_key(*number));
    Ok(Some(DexExecutionResult::Void))
}

fn unlink(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    let removed = resolved(call, &guest, ExternalStorageAccess::Write).and_then(|path| {
        let metadata = path.metadata().map_err(|error| errno_of(error.kind()))?;
        match metadata.kind {
            MetadataKind::Directory => Err(EISDIR),
            _ if path.is_mutation_protected() => Err(EACCES),
            _ => path.remove().map_err(|error| errno_of(error.kind())),
        }
    });
    done(removed, call)
}

fn rmdir(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    let removed = resolved(call, &guest, ExternalStorageAccess::Write).and_then(|path| {
        let metadata = path.metadata().map_err(|error| errno_of(error.kind()))?;
        match metadata.kind {
            MetadataKind::Directory if path.is_mutation_protected() => Err(EACCES),
            MetadataKind::Directory => path.remove().map_err(|error| errno_of(error.kind())),
            _ => Err(ENOTDIR),
        }
    });
    done(removed, call)
}

fn rename(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(from), Some(to)) = (guest_path(call, 0), guest_path(call, 1)) else {
        return Ok(None);
    };
    let renamed = resolved(call, &from, ExternalStorageAccess::Write).and_then(|from| {
        let to = resolved(call, &to, ExternalStorageAccess::Write)?;
        if from.mount() != to.mount() {
            return Err(EXDEV);
        }
        if from.is_mutation_protected() || to.is_mutation_protected() {
            return Err(EPERM);
        }
        from.rename_to(&to).map_err(|error| errno_of(error.kind()))
    });
    done(renamed, call)
}

fn mkdir(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some(DexValue::Int(mode))) = (guest_path(call, 0), call.arg(1)) else {
        return Ok(None);
    };
    let made = resolved(call, &guest, ExternalStorageAccess::Write)
        .and_then(|path| path.mkdir().map_err(|error| errno_of(error.kind())))
        .and_then(|()| match mode & OWNER {
            NEW_DIRECTORY => Ok(()),
            mode => set_mode(call, &guest, mode),
        });
    done(made, call)
}

fn set_mode(call: &FrameworkCall<'_>, guest: &str, mode: i32) -> std::result::Result<(), i32> {
    resolved(call, guest, ExternalStorageAccess::Write)?
        .set_mode(mode as u32)
        .map_err(|error| errno_of(error.kind()))
}

fn chmod(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some(DexValue::Int(mode))) = (guest_path(call, 0), call.arg(1)) else {
        return Ok(None);
    };
    done(set_mode(call, &guest, mode & PERMISSIONS), call)
}

fn realpath(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    match status_of(call, &guest) {
        Ok(_) => match canonical_guest_path(&guest) {
            Ok(canonical) => Ok(Some(DexExecutionResult::Value(byte_array(
                call,
                canonical.as_bytes(),
            )))),
            Err(_) => failure(call, EINVAL),
        },
        Err(errno) => failure(call, errno),
    }
}

fn stat(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some(attributes)) = (guest_path(call, 0), call.arg(1)) else {
        return Ok(None);
    };
    match status_of(call, &guest) {
        Ok(status) => {
            fill_attributes(call, attributes, &status);
            Ok(Some(DexExecutionResult::Void))
        }
        Err(errno) => failure(call, errno),
    }
}

fn stat_code(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        status_of(call, &guest).err().unwrap_or(0),
    )))
}

fn fstat(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(DexValue::Int(number)), Some(attributes)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let length = call
        .resources_mut()
        .open_files
        .get_mut(&numbered_key(*number))
        .map(|file| file.length());
    match length {
        Some(Ok(size)) => {
            let status = Status {
                mode: REGULAR_FILE | NEW_FILE,
                size: size as i64,
                modified_millis: 0,
                key: i64::from(*number),
            };
            fill_attributes(call, attributes, &status);
            Ok(Some(DexExecutionResult::Void))
        }
        _ => failure(call, EIO),
    }
}

fn access(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some(DexValue::Int(mode))) = (guest_path(call, 0), call.arg(1)) else {
        return Ok(None);
    };
    let allowed = status_of(call, &guest).and_then(|status| {
        if mode & EXECUTE != 0 && status.mode & OWNER_EXECUTES == 0 {
            return Err(EACCES);
        }
        let access = if mode & WRITE != 0 {
            ExternalStorageAccess::Write
        } else {
            ExternalStorageAccess::Read
        };
        match resolved(call, &guest, access)?.can_access(mode & WRITE != 0) {
            Ok(true) => Ok(()),
            _ => Err(EACCES),
        }
    });
    done(allowed, call)
}

fn exists(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        status_of(call, &guest).is_ok(),
    ))))
}

fn opendir(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    let names = resolved(call, &guest, ExternalStorageAccess::Read).and_then(|path| {
        path.read_dir_names()
            .map_err(|error| errno_of(error.kind()))
    });
    match names {
        Ok(names) => {
            let mut resources = call.resources_mut();
            let number = resources.take_descriptor();
            resources.open_directories.insert(number, names.into());
            Ok(Some(DexExecutionResult::Value(DexValue::Long(i64::from(
                number,
            )))))
        }
        Err(errno) => failure(call, errno),
    }
}

fn readdir(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(handle)) = call.arg(0) else {
        return Ok(None);
    };
    let next = call
        .resources_mut()
        .open_directories
        .get_mut(&(*handle as i32))
        .map(|names| names.pop_front());
    match next {
        Some(Some(name)) => Ok(Some(DexExecutionResult::Value(byte_array(
            call,
            name.as_bytes(),
        )))),
        Some(None) => Ok(Some(DexExecutionResult::Value(DexValue::Null))),
        None => failure(call, EIO),
    }
}

fn closedir(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(handle)) = call.arg(0) else {
        return Ok(None);
    };
    call.resources_mut()
        .open_directories
        .remove(&(*handle as i32));
    Ok(Some(DexExecutionResult::Void))
}

fn utimes(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some(DexValue::Long(micros))) = (guest_path(call, 0), call.arg(3)) else {
        return Ok(None);
    };
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_micros(*micros as u64);
    let set = resolved(call, &guest, ExternalStorageAccess::Write).and_then(|path| {
        path.open_update()
            .and_then(|file| file.set_modified(time))
            .map_err(|error| errno_of(error.kind()))
    });
    done(set, call)
}

fn owned_by_app(call: &FrameworkCall<'_>, user: i32, group: i32) -> std::result::Result<(), i32> {
    let app = call.vm().process_uid();
    if [user, group].iter().all(|owner| [-1, app].contains(owner)) {
        Ok(())
    } else {
        Err(EPERM)
    }
}

fn chown(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(guest), Some([_, DexValue::Int(user), DexValue::Int(group)])) =
        (guest_path(call, 0), call.args())
    else {
        return Ok(None);
    };
    let changed = status_of(call, &guest).and_then(|_| owned_by_app(call, *user, *group));
    done(changed, call)
}

fn readlink(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(guest) = guest_path(call, 0) else {
        return Ok(None);
    };
    failure(call, status_of(call, &guest).err().unwrap_or(EINVAL))
}

fn user_of_number(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Int(number)) = call.arg(0) else {
        return Ok(None);
    };
    if *number != call.vm().process_uid() {
        return failure(call, ENOENT);
    }
    let name = byte_array(call, user_name(call).as_bytes());
    Ok(Some(DexExecutionResult::Value(name)))
}

fn number_of_user(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::String(name)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        if **name == *user_name(call) {
            call.vm().process_uid()
        } else {
            -1
        },
    )))
}

fn strerror(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Int(errno)) = call.arg(0) else {
        return Ok(None);
    };
    let text = match *errno {
        EPERM => "Operation not permitted",
        ENOENT => "No such file or directory",
        EIO => "I/O error",
        EACCES => "Permission denied",
        EEXIST => "File exists",
        EXDEV => "Cross-device link",
        ENOTDIR => "Not a directory",
        EISDIR => "Is a directory",
        EINVAL => "Invalid argument",
        ENOSPC => "No space left on device",
        ENOTEMPTY => "Directory not empty",
        _ => "Unknown error",
    };
    Ok(Some(DexExecutionResult::Value(byte_array(
        call,
        text.as_bytes(),
    ))))
}
