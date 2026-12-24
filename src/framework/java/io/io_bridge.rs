use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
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

const WRITE_ONLY_OR_BOTH: i32 = 3;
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
    // cite: libcore Os.java#lseek, fstat, ftruncate, strerror
    plain_class(
        OS,
        ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        &[],
        methods![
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
    // cite: libcore OsConstants.java#O_RDONLY, O_RDWR, O_CREAT, SEEK_SET, SEEK_CUR, errnoName
    plain_class(
        "Landroid/system/OsConstants;",
        ACC_PUBLIC | ACC_FINAL,
        &[
            StaticFieldSpec::int("O_RDONLY", 0),
            StaticFieldSpec::int("O_RDWR", 2),
            StaticFieldSpec::int("O_CREAT", 64),
            StaticFieldSpec::int("SEEK_SET", 0),
            StaticFieldSpec::int("SEEK_CUR", 1),
        ],
        methods!["errnoName" "(I)Ljava/lang/String;" => |call| error_text(call, 0, |(name, _)| name)],
    ),
    // cite: libcore FileChannelImpl.java#open
    plain_class(
        "Lsun/nio/ch/FileChannelImpl;",
        ACC_PUBLIC,
        &[],
        methods![
            "open" "(Ljava/io/FileDescriptor;Ljava/lang/String;ZZLjava/lang/Object;)Ljava/nio/channels/FileChannel;" => open_channel,
        ],
    ),
];

fn error_text(
    call: &mut FrameworkCall<'_>,
    index: usize,
    pick: fn((&'static str, &'static str)) -> &'static str,
) -> HandlerResult {
    let Some(DexValue::Int(number)) = call.arg(index) else {
        return Ok(None);
    };
    let known = match *number {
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
    let key = call.value_identity_key(descriptor);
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
    let exception = call.vm().new_java_object(
        "Landroid/system/ErrnoException;",
        &["Ljava/lang/String;", "I"],
        &[string_value(function), DexValue::Int(number)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Throw(exception)))
}

fn open(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([path, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(path) = text_of(call, path) else {
        return Ok(None);
    };
    let writes = flags & WRITE_ONLY_OR_BOTH != 0;
    let file = match call.vm().open_guest_file(&path, writes) {
        Ok(file) => file,
        Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
    };
    let descriptor = call.alloc_object(FILE_DESCRIPTOR);
    let key = call.value_identity_key(&descriptor);
    let mut resources = call.resources_mut();
    if writes {
        resources.writable_fd_paths.insert(key.clone(), path);
    }
    resources.open_files.insert(key, file);
    Ok(Some(DexExecutionResult::Value(descriptor)))
}

fn close(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(descriptor) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(descriptor);
    let mut resources = call.resources_mut();
    resources.open_files.remove(&key);
    resources.writable_fd_paths.remove(&key);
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
    let key = call.value_identity_key(descriptor);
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
    let key = call.value_identity_key(descriptor);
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
    const REGULAR_FILE: i32 = 0o100_600;
    const BLOCK: i64 = 4096;
    let size = on_file(call, 1, "fstat", |file| {
        let length = file.length()?;
        Ok(DexExecutionResult::Value(DexValue::Long(length as i64)))
    })?;
    let Some(DexExecutionResult::Value(DexValue::Long(size))) = size else {
        return Ok(size);
    };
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

fn open_channel(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let path = call.arg(1).and_then(|path| text_of(call, path));
    Ok(path.map(|path| {
        let channel = format!("Ljava/nio/channels/FileChannel;:{path}");
        DexExecutionResult::Value(DexValue::Reference(channel.into()))
    }))
}

impl OpenFile {
    fn sync(&mut self) -> std::io::Result<()> {
        match self {
            Self::Stored(file) => file.sync_data(),
            Self::Made(_) => Ok(()),
        }
    }

    fn length(&mut self) -> std::io::Result<u64> {
        match self {
            Self::Stored(file) => file.metadata().map(|metadata| metadata.len()),
            Self::Made(_) => Ok(0),
        }
    }

    fn set_length(&mut self, length: u64) -> std::io::Result<()> {
        match self {
            Self::Stored(file) => file.set_len(length),
            Self::Made(_) => Err(std::io::ErrorKind::InvalidInput.into()),
        }
    }

    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Stored(file) => file.read(bytes),
            Self::Made(content) => content.read(bytes),
        }
    }

    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        match self {
            Self::Stored(file) => file.write_all(bytes),
            Self::Made(_) => Err(std::io::ErrorKind::PermissionDenied.into()),
        }
    }

    fn seek(&mut self, target: SeekFrom) -> std::io::Result<u64> {
        match self {
            Self::Stored(file) => file.seek(target),
            Self::Made(content) => content.seek(target),
        }
    }

    pub(crate) fn made(content: Vec<u8>) -> Self {
        Self::Made(Cursor::new(content))
    }
}
