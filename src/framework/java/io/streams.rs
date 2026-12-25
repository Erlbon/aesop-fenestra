use crate::dex::DexProto;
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

// cite: libcore IoUtils.java#closeQuietly, throwInterruptedIoException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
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
}];

// cite: libcore SocketInputStream.java#read, skip, available, close
pub(crate) const BUFFERED_INPUT: &[MethodSpec] = methods![
    "read" "()I" => buffered_input_read_byte,
    "read" "([B)I" => buffered_input_read_array,
    "read" "([BII)I" => buffered_input_read_range,
    "skip" "(J)J" => buffered_input_skip,
    "available" "()I" => buffered_input_available,
    "close" "()V" => buffered_input_close,
];

// cite: libcore SocketOutputStream.java#write, close
pub(crate) const SOCKET_OUTPUT: &[MethodSpec] = methods![
    "write" "(I)V" => socket_output_write_byte,
    "write" "([B)V" => socket_output_write_array,
    "write" "([BII)V" => socket_output_write_range,
    "close" "()V" => socket_output_close,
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

fn buffered_input_read_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(match read_chunk(call, receiver, 1)? {
        Ok(chunk) => DexExecutionResult::Int(chunk.first().map_or(-1, |byte| i32::from(*byte))),
        Err(exit) => exit,
    }))
}

fn buffered_input_read_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, buffer]) = call.args() else {
        return Ok(None);
    };
    let length = call.vm().array_len(buffer).unwrap_or_default() as i32;
    read_into(call, receiver, buffer, 0, length)
}

fn buffered_input_read_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, buffer, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    read_into(call, receiver, buffer, *offset, *length)
}

fn buffered_input_skip(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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

fn buffered_input_available(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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

fn buffered_input_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut io_net = call.io_net_mut();
    if let Some(socket_key) = io_net.socket_input_streams.get(&key).cloned() {
        io_net.close_socket(&socket_key);
    }
    if let Some(exchange) = io_net.http_exchanges.get_mut(&key) {
        exchange.close();
    }
    io_net.input_stream_values.remove(&key);
    Ok(Some(DexExecutionResult::Void))
}

fn write_bytes(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    bytes: &[u8],
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    socket_io::write_all(call, &key, bytes)
}

fn socket_output_write_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(byte)]) = call.args() else {
        return Ok(None);
    };
    write_bytes(call, receiver, &[*byte as u8])
}

fn socket_output_write_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array]) = call.args() else {
        return Ok(None);
    };
    let length = call.vm().array_len(array).unwrap_or_default() as i32;
    write_range(call, receiver, array, 0, length)
}

fn socket_output_write_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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

fn socket_output_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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
