use std::io::SeekFrom;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::java::io::io_bridge::file_key;
use crate::framework::java::io::streams::bytes_in_range;
use crate::framework::java::net::errors::{self, IO_EXCEPTION};
use crate::framework::javax::net::ssl::values::byte_array;
use crate::framework::state::OpenFile;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, ACC_FINAL, ACC_PUBLIC,
};

const CHANNEL: &str = "Lsun/nio/ch/FileChannelImpl;";
const FILE_CHANNEL: &str = "Ljava/nio/channels/FileChannel;";
const FILE_DESCRIPTOR: &str = "Ljava/io/FileDescriptor;";
const BYTE_BUFFER: &str = "Ljava/nio/ByteBuffer;";
const STRING: &str = "Ljava/lang/String;";
const OBJECT: &str = "Ljava/lang/Object;";

// cite: libcore FileChannelImpl.java#open, FileChannelImpl, read, write, position, size, truncate, force, lock, tryLock, release, implCloseChannel
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: CHANNEL,
    superclass: Some(FILE_CHANNEL),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: methods![
        "open" "(Ljava/io/FileDescriptor;Ljava/lang/String;ZZLjava/lang/Object;)Ljava/nio/channels/FileChannel;" => open,
        "open" "(Ljava/io/FileDescriptor;Ljava/lang/String;ZZZLjava/lang/Object;)Ljava/nio/channels/FileChannel;" => open,
        "<init>" "(Ljava/io/FileDescriptor;Ljava/lang/String;ZZZLjava/lang/Object;)V" => init,
        "read" "(Ljava/nio/ByteBuffer;)I" => |call| read(call, false),
        "read" "(Ljava/nio/ByteBuffer;J)I" => |call| read(call, true),
        "write" "(Ljava/nio/ByteBuffer;)I" => |call| write(call, false),
        "write" "(Ljava/nio/ByteBuffer;J)I" => |call| write(call, true),
        "position" "()J" => position,
        "position" "(J)Ljava/nio/channels/FileChannel;" => set_position,
        "size" "()J" => size,
        "truncate" "(J)Ljava/nio/channels/FileChannel;" => truncate,
        "force" "(Z)V" => force,
        "lock" "(JJZ)Ljava/nio/channels/FileLock;" => lock,
        "tryLock" "(JJZ)Ljava/nio/channels/FileLock;" => lock,
        "release" "(Lsun/nio/ch/FileLockImpl;)V" => |_| Ok(Some(DexExecutionResult::Void)),
        "implCloseChannel" "()V" => close,
    ],
}];

fn field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: CHANNEL.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn open(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, path, readable, writable, rest @ ..]) = call.args() else {
        return Ok(None);
    };
    let (append, parent) = match rest {
        [append, parent] => (append.clone(), parent.clone()),
        [parent] => (DexValue::Int(0), parent.clone()),
        _ => return Ok(None),
    };
    let channel = call.vm().new_java_object(
        CHANNEL,
        &[FILE_DESCRIPTOR, STRING, "Z", "Z", "Z", OBJECT],
        &[
            descriptor.clone(),
            path.clone(),
            readable.clone(),
            writable.clone(),
            append,
            parent,
        ],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(channel)))
}

fn init(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([channel, descriptor, path, readable, writable, append, parent]) = call.args() else {
        return Ok(None);
    };
    call.vm()
        .construct_java_object(FILE_CHANNEL, channel, &[], &[], call.depth())?;
    for (name, type_descriptor, value) in [
        ("fd", FILE_DESCRIPTOR, descriptor),
        ("path", STRING, path),
        ("readable", "Z", readable),
        ("writable", "Z", writable),
        ("append", "Z", append),
        ("parent", OBJECT, parent),
    ] {
        call.write_field(channel, &field(name, type_descriptor), value.clone());
    }
    Ok(Some(DexExecutionResult::Void))
}

fn flag(call: &FrameworkCall<'_>, channel: &DexValue, name: &str) -> bool {
    matches!(
        call.read_field(channel, &field(name, "Z")),
        Some(DexValue::Int(value)) if value != 0
    )
}

fn thrown(call: &FrameworkCall<'_>, class_descriptor: &str) -> HandlerResult {
    Ok(Some(DexExecutionResult::Throw(
        call.alloc_object(class_descriptor),
    )))
}

fn closed(
    call: &FrameworkCall<'_>,
    channel: &DexValue,
) -> std::result::Result<bool, crate::error::FenestraError> {
    let open = call
        .vm()
        .call_java_method(channel, "isOpen", &[], "Z", &[], call.depth())?;
    Ok(matches!(open, DexValue::Int(0)))
}

fn on_file<T>(
    call: &FrameworkCall<'_>,
    channel: &DexValue,
    run: impl FnOnce(&mut OpenFile) -> std::io::Result<T>,
) -> std::result::Result<T, DexExecutionResult> {
    let Some(descriptor) = call.read_field(channel, &field("fd", FILE_DESCRIPTOR)) else {
        return Err(errors::throw(call, IO_EXCEPTION, "no file descriptor"));
    };
    let key = file_key(call, &descriptor);
    match call.resources_mut().open_files.get_mut(&key).map(run) {
        Some(Ok(value)) => Ok(value),
        Some(Err(error)) => Err(errors::throw(call, IO_EXCEPTION, &error.to_string())),
        None => Err(errors::throw(call, IO_EXCEPTION, "Stream Closed")),
    }
}

macro_rules! open_or_throw {
    ($call:expr, $channel:expr) => {
        if closed($call, $channel)? {
            return thrown($call, "Ljava/nio/channels/ClosedChannelException;");
        }
    };
}

macro_rules! or_exit {
    ($outcome:expr) => {
        match $outcome {
            Ok(value) => value,
            Err(exit) => return Ok(Some(exit)),
        }
    };
}

// cite: libcore FileChannelImpl.java#read
fn read(call: &mut FrameworkCall<'_>, positioned: bool) -> HandlerResult {
    let (Some(channel), Some(destination)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let position = match call.arg(2) {
        Some(DexValue::Long(position)) if positioned => Some(*position),
        _ => None,
    };
    open_or_throw!(call, channel);
    if !flag(call, channel, "readable") {
        return thrown(call, "Ljava/nio/channels/NonReadableChannelException;");
    }
    let remaining =
        call.vm()
            .call_java_method(destination, "remaining", &[], "I", &[], call.depth())?;
    let DexValue::Int(remaining) = remaining else {
        return Ok(None);
    };
    if remaining <= 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let mut bytes = vec![0u8; remaining as usize];
    let count = or_exit!(on_file(call, channel, |file| {
        let Some(position) = position else {
            return file.read(&mut bytes);
        };
        let start = file.seek(SeekFrom::Current(0))?;
        file.seek(SeekFrom::Start(position as u64))?;
        let count = file.read(&mut bytes);
        file.seek(SeekFrom::Start(start))?;
        count
    }));
    if count == 0 {
        return Ok(Some(DexExecutionResult::Int(-1)));
    }
    let array = byte_array(call, &bytes[..count]);
    call.vm().call_java_method(
        destination,
        "put",
        &["[B", "I", "I"],
        BYTE_BUFFER,
        &[array, DexValue::Int(0), DexValue::Int(count as i32)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(count as i32)))
}

// cite: libcore FileChannelImpl.java#write
fn write(call: &mut FrameworkCall<'_>, positioned: bool) -> HandlerResult {
    let (Some(channel), Some(source)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let position = match call.arg(2) {
        Some(DexValue::Long(position)) if positioned => Some(*position),
        _ => None,
    };
    open_or_throw!(call, channel);
    if !flag(call, channel, "writable") {
        return thrown(call, "Ljava/nio/channels/NonWritableChannelException;");
    }
    let remaining = call
        .vm()
        .call_java_method(source, "remaining", &[], "I", &[], call.depth())?;
    let DexValue::Int(remaining) = remaining else {
        return Ok(None);
    };
    let Some(array) = call.vm().allocate_array("[B".to_owned(), remaining) else {
        return Ok(None);
    };
    call.vm().call_java_method(
        source,
        "get",
        &["[B"],
        BYTE_BUFFER,
        &[array.clone()],
        call.depth(),
    )?;
    let bytes = or_exit!(bytes_in_range(call, &array, 0, remaining)?);
    or_exit!(on_file(call, channel, |file| {
        let Some(position) = position else {
            return file.write_all(&bytes);
        };
        let start = file.seek(SeekFrom::Current(0))?;
        file.seek(SeekFrom::Start(position as u64))?;
        let written = file.write_all(&bytes);
        file.seek(SeekFrom::Start(start))?;
        written
    }));
    Ok(Some(DexExecutionResult::Int(remaining)))
}

fn position(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(channel) = call.arg(0) else {
        return Ok(None);
    };
    open_or_throw!(call, channel);
    let at = or_exit!(on_file(call, channel, |file| file.seek(SeekFrom::Current(0))));
    Ok(Some(DexExecutionResult::Value(DexValue::Long(at as i64))))
}

fn set_position(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(channel), Some(DexValue::Long(target))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    open_or_throw!(call, channel);
    let Ok(target) = u64::try_from(*target) else {
        return thrown(call, "Ljava/lang/IllegalArgumentException;");
    };
    or_exit!(on_file(call, channel, |file| file.seek(SeekFrom::Start(target))));
    Ok(Some(DexExecutionResult::Value(channel.clone())))
}

fn size(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(channel) = call.arg(0) else {
        return Ok(None);
    };
    open_or_throw!(call, channel);
    let length = or_exit!(on_file(call, channel, |file| file.length()));
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        length as i64,
    ))))
}

// cite: libcore FileChannelImpl.java#truncate
fn truncate(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(channel), Some(DexValue::Long(length))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    open_or_throw!(call, channel);
    let Ok(length) = u64::try_from(*length) else {
        return thrown(call, "Ljava/lang/IllegalArgumentException;");
    };
    if !flag(call, channel, "writable") {
        return thrown(call, "Ljava/nio/channels/NonWritableChannelException;");
    }
    or_exit!(on_file(call, channel, |file| {
        if length < file.length()? {
            file.set_length(length)?;
        }
        if file.seek(SeekFrom::Current(0))? > length {
            file.seek(SeekFrom::Start(length))?;
        }
        Ok(())
    }));
    Ok(Some(DexExecutionResult::Value(channel.clone())))
}

fn force(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(channel) = call.arg(0) else {
        return Ok(None);
    };
    open_or_throw!(call, channel);
    or_exit!(on_file(call, channel, |file| file.sync()));
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore FileChannelImpl.java#lock, tryLock
fn lock(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(
        [channel, DexValue::Long(position), _, DexValue::Long(size), _, DexValue::Int(shared)],
    ) = call.args()
    else {
        return Ok(None);
    };
    open_or_throw!(call, channel);
    if *shared != 0 && !flag(call, channel, "readable") {
        return thrown(call, "Ljava/nio/channels/NonReadableChannelException;");
    }
    if *shared == 0 && !flag(call, channel, "writable") {
        return thrown(call, "Ljava/nio/channels/NonWritableChannelException;");
    }
    let lock = call.vm().new_java_object(
        "Lsun/nio/ch/FileLockImpl;",
        &[FILE_CHANNEL, "J", "J", "Z"],
        &[
            channel.clone(),
            DexValue::Long(*position),
            DexValue::Long(*size),
            DexValue::Int(*shared),
        ],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(lock)))
}

// cite: libcore FileChannelImpl.java#implCloseChannel
fn close(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(channel) = call.arg(0) else {
        return Ok(None);
    };
    let parent = call.read_field(channel, &field("parent", OBJECT));
    if let Some(parent) =
        parent.filter(|parent| matches!(parent, DexValue::Object(_) | DexValue::Reference(_)))
    {
        if let Err(exit) =
            call.vm()
                .try_java_method(&parent, "close", &[], "V", &[], call.depth())?
        {
            return Ok(Some(exit));
        }
        return Ok(Some(DexExecutionResult::Void));
    }
    if let Some(descriptor) = call.read_field(channel, &field("fd", FILE_DESCRIPTOR)) {
        let key = file_key(call, &descriptor);
        call.resources_mut().open_files.remove(&key);
    }
    Ok(Some(DexExecutionResult::Void))
}
