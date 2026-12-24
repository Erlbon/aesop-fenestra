use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::{FenestraError, Result};
use crate::framework::java::net::errors::{self, IO_EXCEPTION};
use crate::framework::java::net::socket_io;
use crate::framework::java_calls::{export, GuestFlow};
use crate::framework::javax::net::ssl::values::byte_array;
use crate::framework::sun::reflect::is_subclass_of;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, MethodSpec, ACC_FINAL, ACC_PUBLIC,
};

const READ_CHUNK: i32 = 8192;

// cite: libcore FileDescriptor.java#FileDescriptor
// cite: libcore IoUtils.java#closeQuietly, throwInterruptedIoException
// cite: libcore FileInputStream.java#FileInputStream
// cite: libcore FileOutputStream.java#FileOutputStream
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Llibcore/io/IoUtils;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods![
            "closeQuietly" "(Ljava/lang/AutoCloseable;)V" => close_quietly,
            "throwInterruptedIoException" "()V" => throw_interrupted_io_exception,
            "setFdOwner" "(Ljava/io/FileDescriptor;Ljava/lang/Object;)V" => |_| Ok(Some(DexExecutionResult::Void)),
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileDescriptor;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileDescriptor.java#FileDescriptor, valid
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: file_descriptor_init,
            },
            MethodSpec {
                name: "valid",
                proto: "()Z",
                handler: file_descriptor_valid,
            },
            // cite: libcore FileDescriptor.java#sync
            MethodSpec {
                name: "sync",
                proto: "()V",
                handler: file_descriptor_sync,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileInputStream;",
        superclass: Some("Ljava/io/InputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileInputStream.java#FileInputStream, read, skip, available, close
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;)V",
                handler: file_input_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: file_input_stream_init,
            },
            MethodSpec {
                name: "read",
                proto: "()I",
                handler: file_input_stream_read_byte,
            },
            MethodSpec {
                name: "read",
                proto: "([B)I",
                handler: file_input_stream_read_array,
            },
            MethodSpec {
                name: "read",
                proto: "([BII)I",
                handler: file_input_stream_read_range,
            },
            MethodSpec {
                name: "skip",
                proto: "(J)J",
                handler: file_input_stream_skip,
            },
            MethodSpec {
                name: "available",
                proto: "()I",
                handler: file_input_stream_available,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: file_input_stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileOutputStream;",
        superclass: Some("Ljava/io/OutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileOutputStream.java#FileOutputStream, getChannel, getFD, write, close
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;)V",
                handler: file_output_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;Z)V",
                handler: file_output_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: file_output_stream_init_name,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Z)V",
                handler: file_output_stream_init_name,
            },
            MethodSpec {
                name: "getChannel",
                proto: "()Ljava/nio/channels/FileChannel;",
                handler: file_output_stream_get_channel,
            },
            MethodSpec {
                name: "getFD",
                proto: "()Ljava/io/FileDescriptor;",
                handler: file_output_stream_get_fd,
            },
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: file_output_stream_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([B)V",
                handler: file_output_stream_write_array,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: file_output_stream_write_range,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: file_output_stream_close,
            },
        ],
    },
];

// cite: libcore ByteArrayInputStream.java#ByteArrayInputStream
pub(crate) fn byte_array_input_stream(call: &FrameworkCall<'_>, bytes: &[u8]) -> Result<DexValue> {
    call.vm().new_java_object(
        "Ljava/io/ByteArrayInputStream;",
        &["[B"],
        &[byte_array(call, bytes)],
        call.depth(),
    )
}

// cite: libcore InputStream.java#readAllBytes
pub(crate) fn read_to_end(
    call: &FrameworkCall<'_>,
    stream: &DexValue,
) -> Result<GuestFlow<Vec<u8>>> {
    let vm = call.vm();
    let (Some(invocation), Some(buffer)) = (
        call.invocation(),
        vm.allocate_array("[B".to_owned(), READ_CHUNK),
    ) else {
        return Err(FenestraError::new(
            "a Java stream can only be read inside an invocation",
        ));
    };
    let key = call.value_identity_key(stream);
    loop {
        if let Some(bytes) = vm.take_finished_guest_stream(&key) {
            return Ok(Ok(bytes));
        }
        let result = vm.dispatch_object_method(
            stream,
            "read",
            DexProto {
                shorty: "ILII".to_owned(),
                return_type: "I".to_owned(),
                parameters: vec!["[B".to_owned(), "I".to_owned(), "I".to_owned()],
            },
            vec![buffer.clone(), DexValue::Int(0), DexValue::Int(READ_CHUNK)],
            "InputStream.read",
            call.depth(),
        )?;
        match result {
            DexExecutionResult::Int(count) => {
                vm.record_guest_stream_read(&key, &buffer, count);
            }
            DexExecutionResult::Parked(mut execution) => {
                if !execution.retries_invocation() {
                    vm.append_parked_guest_stream_read(
                        &mut execution,
                        call.method().clone(),
                        invocation.clone(),
                        key,
                        buffer,
                    );
                }
                return Ok(Err(DexExecutionResult::Parked(execution)));
            }
            DexExecutionResult::Throw(exception) => {
                vm.discard_guest_stream(&key);
                return Ok(Err(DexExecutionResult::Throw(exception)));
            }
            DexExecutionResult::Void | DexExecutionResult::Value(_) => {
                vm.discard_guest_stream(&key);
                return Err(FenestraError::new(format!(
                    "InputStream.read returned no number\nstream: {stream}"
                )));
            }
        }
    }
}

// cite: libcore OutputStream.java#write
pub(crate) fn write_to_stream(
    call: &FrameworkCall<'_>,
    stream: &DexValue,
    bytes: &[u8],
) -> Result<GuestFlow<()>> {
    Ok(call
        .vm()
        .try_java_method(
            stream,
            "write",
            &["[B"],
            "V",
            &[byte_array(call, bytes)],
            call.depth(),
        )?
        .map(|_| ()))
}

// cite: libcore OutputStream.java#close
pub(crate) fn close_stream(call: &FrameworkCall<'_>, stream: &DexValue) -> Result<GuestFlow<()>> {
    Ok(call
        .vm()
        .try_java_method(stream, "close", &[], "V", &[], call.depth())?
        .map(|_| ()))
}

pub(crate) fn unencoded_write_byte(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(byte)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(keep_unencoded(call, receiver, &[*byte as u8])))
}

pub(crate) fn unencoded_write_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let bytes = export!(bytes_in_range(call, array, *offset, *length));
    Ok(Some(keep_unencoded(call, receiver, &bytes)))
}

// cite: libcore DeflaterOutputStream.java#write
fn keep_unencoded(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    bytes: &[u8],
) -> DexExecutionResult {
    let key = call.value_identity_key(receiver);
    if let Some(kept) = call.io_net_mut().unencoded_stream_bytes.get_mut(&key) {
        kept.extend_from_slice(bytes);
        return DexExecutionResult::Void;
    }
    errors::throw(call, IO_EXCEPTION, "write beyond end of stream")
}

fn array_range(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: i32,
    length: i32,
) -> std::result::Result<(usize, usize), DexExecutionResult> {
    let Some(size) = call.vm().array_len(array) else {
        return Err(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        ));
    };
    match (usize::try_from(offset), usize::try_from(length)) {
        (Ok(offset), Ok(length)) if offset <= size && length <= size - offset => {
            Ok((offset, length))
        }
        _ => Err(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )),
    }
}

fn close_quietly(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(closeable) = call.arg(0) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let is_runtime_exception = |thrown: &DexValue| {
        call.value_class_descriptor(thrown)
            .is_some_and(|class| is_subclass_of(vm, class, "Ljava/lang/RuntimeException;"))
    };
    if call.value_is_object_like(closeable) {
        if let Err(DexExecutionResult::Throw(thrown)) =
            vm.try_java_method(closeable, "close", &[], "V", &[], depth)?
        {
            if is_runtime_exception(&thrown) {
                return Ok(Some(DexExecutionResult::Throw(thrown)));
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn throw_interrupted_io_exception(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const THREAD: &str = "Ljava/lang/Thread;";
    let (vm, depth) = (call.vm(), call.depth());
    let thread = vm.call_java_static(THREAD, "currentThread", &[], THREAD, &[], depth)?;
    vm.call_java_method(&thread, "interrupt", &[], "V", &[], depth)?;
    let class = "Ljava/io/InterruptedIOException;";
    vm.new_java_object(class, &[], &[], depth)
        .map(|thrown| Some(DexExecutionResult::Throw(thrown)))
}

fn file_descriptor_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn file_descriptor_valid(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: libcore FileDescriptor.java#sync
fn file_descriptor_sync(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let fd_key = call.value_identity_key(receiver);
    let Some(path) = call.resources().writable_fd_paths.get(&fd_key).cloned() else {
        return Ok(None);
    };
    Ok(Some(call.vm().sync_guest_file(&path)))
}

fn file_input_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().initialize_file_input_stream_from_file(invocation))
}

fn read_chunk(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    limit: usize,
) -> Result<GuestFlow<Vec<u8>>> {
    let key = call.value_identity_key(receiver);
    if let Some(exit) = socket_io::ensure_buffered(call, &key, 1)? {
        return Ok(Err(exit));
    }
    let chunk = call
        .io_net_mut()
        .input_stream_values
        .get_mut(&key)
        .map(|stream| stream.take(limit));
    Ok(chunk.ok_or_else(|| errors::throw(call, IO_EXCEPTION, "Stream Closed")))
}

fn read_into(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    buffer: &DexValue,
    offset: i32,
    length: i32,
) -> Result<Option<DexExecutionResult>> {
    let (offset, length) = match array_range(call, buffer, offset, length) {
        Ok(range) => range,
        Err(thrown) => return Ok(Some(thrown)),
    };
    if length == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let chunk = match read_chunk(call, receiver, length)? {
        Ok(chunk) => chunk,
        Err(exit) => return Ok(Some(exit)),
    };
    for (index, byte) in chunk.iter().enumerate() {
        call.vm().array_set(
            buffer,
            offset + index,
            DexValue::Int(i32::from(*byte as i8)),
        );
    }
    Ok(Some(DexExecutionResult::Int(if chunk.is_empty() {
        -1
    } else {
        chunk.len() as i32
    })))
}

fn file_input_stream_read_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(match read_chunk(call, receiver, 1)? {
        Ok(chunk) => DexExecutionResult::Int(chunk.first().map_or(-1, |byte| i32::from(*byte))),
        Err(exit) => exit,
    }))
}

fn file_input_stream_read_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, buffer]) = call.args() else {
        return Ok(None);
    };
    let length = call.vm().array_len(buffer).unwrap_or_default() as i32;
    read_into(call, receiver, buffer, 0, length)
}

fn file_input_stream_read_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, buffer, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    read_into(call, receiver, buffer, *offset, *length)
}

fn file_input_stream_skip(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Long(count), ..]) = call.args() else {
        return Ok(None);
    };
    let Ok(count) = usize::try_from(*count) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Long(0))));
    };
    if count == 0 {
        return Ok(Some(DexExecutionResult::Value(DexValue::Long(0))));
    }
    Ok(Some(match read_chunk(call, receiver, count)? {
        Ok(skipped) => DexExecutionResult::Value(DexValue::Long(skipped.len() as i64)),
        Err(exit) => exit,
    }))
}

fn file_input_stream_available(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    socket_io::fill_available_now(call.vm(), &key);
    let buffered = call
        .io_net()
        .input_stream_values
        .get(&key)
        .map(|stream| stream.buffered());
    Ok(Some(match buffered {
        Some(count) => DexExecutionResult::Int(i32::try_from(count).unwrap_or(i32::MAX)),
        None => errors::throw(call, IO_EXCEPTION, "Stream Closed"),
    }))
}

fn file_input_stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut io_net = call.io_net_mut();
    if let Some(socket_key) = io_net.socket_input_streams.get(&key).cloned() {
        io_net.close_socket(&socket_key);
    }
    io_net.input_stream_values.remove(&key);
    Ok(Some(DexExecutionResult::Void))
}

fn file_output_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_file_output_stream_from_file(invocation))
}

// cite: libcore FileOutputStream.java#FileOutputStream
fn file_output_stream_init_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([stream, name, append @ ..]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let append = matches!(append, [DexValue::Int(flag)] if *flag != 0);
    let path = crate::guest_filesystem::normalize_guest_file_path(&name);
    Ok(call.vm().open_file_output_stream_at(stream, path, append))
}

fn file_output_stream_get_channel(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_output_stream_channel(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore FileOutputStream.java#getFD
fn file_output_stream_get_fd(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let path_field = DexFieldId {
        class_descriptor: "Ljava/io/FileOutputStream;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    };
    let Some(path) = call
        .read_field(receiver, &path_field)
        .and_then(|val| call.vm().string_text(&val))
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object(IO_EXCEPTION),
        )));
    };
    let fd = call.alloc_object("Ljava/io/FileDescriptor;");
    let fd_key = call.value_identity_key(&fd);
    call.resources_mut().writable_fd_paths.insert(fd_key, path);
    Ok(Some(DexExecutionResult::Value(fd)))
}

fn write_bytes(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    bytes: &[u8],
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    if let Some(result) = socket_io::write_all(call, &key, bytes)? {
        return Ok(Some(result));
    }
    Ok(call.vm().file_output_stream_write(receiver, bytes))
}

fn file_output_stream_write_byte(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(byte)]) = call.args() else {
        return Ok(None);
    };
    write_bytes(call, receiver, &[*byte as u8])
}

fn file_output_stream_write_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array]) = call.args() else {
        return Ok(None);
    };
    let length = call.vm().array_len(array).unwrap_or_default() as i32;
    write_range(call, receiver, array, 0, length)
}

fn file_output_stream_write_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    write_range(call, receiver, array, *offset, *length)
}

fn write_range(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    array: &DexValue,
    offset: i32,
    length: i32,
) -> Result<Option<DexExecutionResult>> {
    match bytes_in_range(call, array, offset, length)? {
        Ok(bytes) => write_bytes(call, receiver, &bytes),
        Err(thrown) => Ok(Some(thrown)),
    }
}

pub(crate) fn store_bytes(call: &FrameworkCall<'_>, array: &DexValue, offset: i32, bytes: &[u8]) {
    for (index, byte) in bytes.iter().enumerate() {
        call.vm().array_set(
            array,
            offset as usize + index,
            DexValue::Int(i32::from(*byte as i8)),
        );
    }
}

pub(crate) fn bytes_in_range(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: i32,
    length: i32,
) -> Result<GuestFlow<Vec<u8>>> {
    let (offset, length) = match array_range(call, array, offset, length) {
        Ok(range) => range,
        Err(thrown) => return Ok(Err(thrown)),
    };
    let values = call
        .vm()
        .array_slice_values(array, offset, offset + length)
        .unwrap_or_default();
    values
        .into_iter()
        .map(|value| match value {
            DexValue::Int(byte) => Ok(byte as u8),
            _ => Err(FenestraError::new(format!("not a byte array: {array}"))),
        })
        .collect::<Result<Vec<u8>>>()
        .map(Ok)
}

fn file_output_stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut io_net = call.io_net_mut();
    if let Some(socket_key) = io_net.socket_output_streams.get(&key).cloned() {
        io_net.close_socket(&socket_key);
    }
    Ok(Some(DexExecutionResult::Void))
}
