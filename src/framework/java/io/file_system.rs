use crate::capability_fs::MetadataKind;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::external_storage::ExternalStorageAccess;
use crate::framework::java::io::impls::{file_path_from_value, guest_io_error_detail};
use crate::framework::java::net::errors;
use crate::framework::javax::net::ssl::values::string_value;
use crate::framework::{methods, FrameworkCall, HandlerResult, MethodSpec};
use crate::guest_filesystem::{canonical_guest_path, ResolvedGuestPath};

const IO_EXCEPTION: &str = "Ljava/io/IOException;";
const LONGEST_NAME: i64 = 255;
const EVERYONE_WRITES: u32 = 0o222;

pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    // cite: libcore UnixFileSystem_md.c#canonicalize0, getBooleanAttributes0, getLastModifiedTime0, setPermission0, createFileExclusively0, list0, createDirectory0, setLastModifiedTime0, setReadOnly0, getSpace0, getNameMax0, initIDs
    (
        "Ljava/io/UnixFileSystem;",
        methods![
            "canonicalize0" "(Ljava/lang/String;)Ljava/lang/String;" => canonicalize,
            "getBooleanAttributes0" "(Ljava/lang/String;)I" => attributes,
            "getLastModifiedTime0" "(Ljava/io/File;)J" => last_modified,
            "setPermission0" "(Ljava/io/File;IZZ)Z" => set_permission,
            "createFileExclusively0" "(Ljava/lang/String;)Z" => create_file,
            "list0" "(Ljava/io/File;)[Ljava/lang/String;" => list,
            "createDirectory0" "(Ljava/io/File;)Z" => |call| {
                let path = resolved(call, ExternalStorageAccess::Write);
                truth(path.is_some_and(|path| path.mkdir().is_ok()))
            },
            "setLastModifiedTime0" "(Ljava/io/File;J)Z" => set_last_modified,
            "setReadOnly0" "(Ljava/io/File;)Z" => |call| {
                truth(change_mode(call, |mode| mode & !EVERYONE_WRITES))
            },
            "getSpace0" "(Ljava/io/File;I)J" => space,
            "getNameMax0" "(Ljava/lang/String;)J" => |_| long(LONGEST_NAME),
            "initIDs" "()V" => |_| Ok(Some(DexExecutionResult::Void)),
        ],
    ),
];

fn truth(value: bool) -> HandlerResult {
    Ok(Some(DexExecutionResult::Int(i32::from(value))))
}

fn long(value: i64) -> HandlerResult {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(value))))
}

fn guest_path(call: &FrameworkCall<'_>) -> Option<String> {
    let value = call.arg(1)?;
    call.vm()
        .string_text(value)
        .or_else(|| file_path_from_value(call.vm(), value))
}

fn resolved(call: &FrameworkCall<'_>, access: ExternalStorageAccess) -> Option<ResolvedGuestPath> {
    let path = guest_path(call)?;
    call.vm().resolved_guest_path(&path, access)
}

fn canonicalize(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(path) = guest_path(call) else {
        return Ok(None);
    };
    Ok(Some(match canonical_guest_path(&path) {
        Ok(path) => DexExecutionResult::Value(string_value(&path)),
        Err(error) => errors::throw(call, IO_EXCEPTION, &error.to_string()),
    }))
}

// cite: libcore FileSystem.java#BA_EXISTS, BA_REGULAR, BA_DIRECTORY
fn attributes(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const EXISTS: i32 = 1;
    const REGULAR: i32 = 2;
    const DIRECTORY: i32 = 4;
    let Some(path) = guest_path(call) else {
        return Ok(None);
    };
    let kind = match call.vm().read_virtual_guest_file(&path) {
        Some(_) => Some(MetadataKind::File),
        None => resolved(call, ExternalStorageAccess::Read)
            .and_then(|path| path.metadata().ok())
            .map(|metadata| metadata.kind),
    };
    Ok(Some(DexExecutionResult::Int(match kind {
        None | Some(MetadataKind::Symlink) => 0,
        Some(MetadataKind::File) => EXISTS | REGULAR,
        Some(MetadataKind::Directory) => EXISTS | DIRECTORY,
        Some(MetadataKind::Other) => EXISTS,
    })))
}

fn last_modified(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let metadata =
        resolved(call, ExternalStorageAccess::Read).and_then(|path| path.metadata().ok());
    long(match metadata {
        Some(metadata) if metadata.kind != MetadataKind::Symlink => metadata.modified_millis,
        _ => 0,
    })
}

fn set_last_modified(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(millis)) = call.arg(2) else {
        return Ok(None);
    };
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(*millis as u64);
    let file = resolved(call, ExternalStorageAccess::Write).filter(|path| {
        path.metadata()
            .is_ok_and(|metadata| metadata.kind == MetadataKind::File)
    });
    truth(file.is_some_and(|path| {
        path.open_update()
            .and_then(|file| file.set_modified(time))
            .is_ok()
    }))
}

fn change_mode(call: &FrameworkCall<'_>, change: impl Fn(u32) -> u32) -> bool {
    let changed = resolved(call, ExternalStorageAccess::Write)
        .map(|path| path.mode().and_then(|mode| path.set_mode(change(mode))));
    matches!(changed, Some(Ok(())))
}

// cite: libcore FileSystem.java#ACCESS_READ, ACCESS_WRITE, ACCESS_EXECUTE
fn set_permission(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, _, DexValue::Int(access), DexValue::Int(enable), DexValue::Int(owner_only)]) =
        call.args()
    else {
        return Ok(None);
    };
    let bits = *access as u32 * if *owner_only != 0 { 0o100 } else { 0o111 };
    truth(change_mode(call, |mode| {
        if *enable != 0 {
            mode | bits
        } else {
            mode & !bits
        }
    }))
}

fn create_file(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(path) = resolved(call, ExternalStorageAccess::Write) else {
        return Ok(Some(errors::throw(call, IO_EXCEPTION, "Permission denied")));
    };
    match path.create_new() {
        Ok(_) => truth(true),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => truth(false),
        Err(error) => {
            let detail = guest_io_error_detail(&error);
            Ok(Some(errors::throw(call, IO_EXCEPTION, &detail)))
        }
    }
}

fn list(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let names =
        resolved(call, ExternalStorageAccess::Read).and_then(|path| path.read_dir_names().ok());
    let Some(names) = names else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let names = names.iter().map(|name| string_value(name)).collect();
    let array = call
        .vm()
        .allocate_filled_array("[Ljava/lang/String;".to_owned(), names);
    Ok(Some(DexExecutionResult::Value(array)))
}

// cite: libcore FileSystem.java#SPACE_TOTAL, SPACE_FREE, SPACE_USABLE
fn space(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Int(kind)) = call.arg(2) else {
        return Ok(None);
    };
    let stats =
        resolved(call, ExternalStorageAccess::Read).and_then(|path| path.volume_stats().ok());
    long(stats.map_or(0, |stats| {
        let blocks = match kind {
            0 => stats.total_blocks,
            1 => stats.free_blocks,
            _ => stats.available_blocks,
        };
        blocks as i64 * stats.block_size as i64
    }))
}
