use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::map_identity_key;
use crate::framework::java::io::streams::{
    close_stream, unencoded_write_byte, unencoded_write_range, write_to_stream,
};
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::java::net::errors;
use crate::framework::java_calls::export;
use crate::framework::state::InflaterState;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

const CRC32: &str = "Ljava/util/zip/CRC32;";
const CHECKSUM: &str = "Ljava/util/zip/Checksum;";

const CRC32_POLYNOMIAL: u32 = 0xEDB8_8320;

const CRC32_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: crc32_init,
    },
    MethodSpec {
        name: "update",
        proto: "(I)V",
        handler: crc32_update_byte,
    },
    MethodSpec {
        name: "update",
        proto: "([B)V",
        handler: crc32_update_bytes,
    },
    MethodSpec {
        name: "update",
        proto: "([BII)V",
        handler: crc32_update_slice,
    },
    MethodSpec {
        name: "getValue",
        proto: "()J",
        handler: crc32_get_value,
    },
    MethodSpec {
        name: "reset",
        proto: "()V",
        handler: crc32_init,
    },
];

const CHECKSUM_METHODS: &[MethodSpec] = CRC32_METHODS.split_at(1).1;

const DEFLATER_OUTPUT_STREAM: &str = "Ljava/util/zip/DeflaterOutputStream;";
const GZIP_OUTPUT_STREAM: &str = "Ljava/util/zip/GZIPOutputStream;";

// cite: libcore CRC32.java#CRC32, update, getValue, reset
// cite: libcore Checksum.java#Checksum
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: CHECKSUM,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CHECKSUM_METHODS,
    },
    FrameworkClassSpec {
        descriptor: CRC32,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[CHECKSUM],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CRC32_METHODS,
    },
    // cite: libcore DeflaterOutputStream.java#DeflaterOutputStream
    FrameworkClassSpec {
        descriptor: DEFLATER_OUTPUT_STREAM,
        superclass: Some("Ljava/io/FilterOutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore GZIPOutputStream.java#GZIPOutputStream, finish
    // cite: libcore DeflaterOutputStream.java#close, flush
    FrameworkClassSpec {
        descriptor: GZIP_OUTPUT_STREAM,
        superclass: Some(DEFLATER_OUTPUT_STREAM),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/OutputStream;)V",
                handler: gzip_output_stream_init,
            },
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: unencoded_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: unencoded_write_range,
            },
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: gzip_output_stream_flush,
            },
            MethodSpec {
                name: "finish",
                proto: "()V",
                handler: gzip_output_stream_finish,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: gzip_output_stream_close,
            },
        ],
    },
];

fn gzip_out_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: GZIP_OUTPUT_STREAM.to_owned(),
        type_descriptor: "Ljava/io/OutputStream;".to_owned(),
        name: "out".to_owned(),
    }
}

fn gzip_output_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(out)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    if !call.write_field(&receiver, &gzip_out_field(), out) {
        return Ok(None);
    }
    let key = call.value_identity_key(&receiver);
    call.io_net_mut()
        .unencoded_stream_bytes
        .insert(key, Vec::new());
    Ok(Some(DexExecutionResult::Void))
}

fn gzip_output_stream_flush(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn gzip_output_stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match gzip_output_stream_finish(call)? {
        Some(DexExecutionResult::Void) => {}
        unfinished => return Ok(unfinished),
    }
    let Some(out) = call
        .arg(0)
        .and_then(|receiver| call.read_field(receiver, &gzip_out_field()))
    else {
        return Ok(None);
    };
    export!(close_stream(call, &out));
    Ok(Some(DexExecutionResult::Void))
}

fn gzip_output_stream_finish(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let key = call.value_identity_key(&receiver);
    let Some(plain) = call.io_net_mut().unencoded_stream_bytes.remove(&key) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let Some(out) = call.read_field(&receiver, &gzip_out_field()) else {
        return Ok(None);
    };
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, &plain)?;
    let compressed = encoder.finish()?;
    export!(write_to_stream(call, &out, &compressed));
    Ok(Some(DexExecutionResult::Void))
}

fn crc_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: CRC32.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "crc".to_owned(),
    }
}

// cite: libcore CRC32.java#update
fn crc32_extend(crc: u32, bytes: &[u8]) -> u32 {
    let mut value = !crc;
    for byte in bytes {
        value ^= u32::from(*byte);
        for _ in 0..8 {
            value = if value & 1 == 1 {
                (value >> 1) ^ CRC32_POLYNOMIAL
            } else {
                value >> 1
            };
        }
    }
    !value
}

fn read_crc(call: &FrameworkCall<'_>, receiver: &DexValue) -> u32 {
    match call.read_field(receiver, &crc_field()) {
        Some(DexValue::Int(value)) => value as u32,
        _ => 0,
    }
}

fn extend_crc(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    bytes: &[u8],
) -> Result<Option<DexExecutionResult>> {
    let crc = crc32_extend(read_crc(call, receiver), bytes);
    let written = call.write_field(receiver, &crc_field(), DexValue::Int(crc as i32));
    Ok(written.then_some(DexExecutionResult::Void))
}

fn crc32_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let written = call.write_field(&receiver, &crc_field(), DexValue::Int(0));
    Ok(written.then_some(DexExecutionResult::Void))
}

fn crc32_update_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(byte))) = (call.arg(0).cloned(), call.arg(1).cloned())
    else {
        return Ok(None);
    };
    extend_crc(call, &receiver, &[byte as u8])
}

fn crc32_update_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(array)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let bytes = array_bytes(call, &array);
    extend_crc(call, &receiver, &bytes)
}

fn crc32_update_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(array), Some(DexValue::Int(offset)), Some(DexValue::Int(length))) = (
        call.arg(0).cloned(),
        call.arg(1).cloned(),
        call.arg(2).cloned(),
        call.arg(3).cloned(),
    ) else {
        return Ok(None);
    };
    let bytes = array_bytes(call, &array);
    let (Ok(start), Ok(count)) = (usize::try_from(offset), usize::try_from(length)) else {
        return Ok(None);
    };
    let Some(slice) = start
        .checked_add(count)
        .and_then(|end| bytes.get(start..end))
    else {
        return Ok(None);
    };
    extend_crc(call, &receiver, slice)
}

fn crc32_get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(i64::from(
        read_crc(call, &receiver),
    )))))
}

fn array_bytes(call: &FrameworkCall<'_>, array: &DexValue) -> Vec<u8> {
    call.vm()
        .array_to_vec(array)
        .unwrap_or_default()
        .into_iter()
        .map(|value| match value {
            DexValue::Int(byte) => byte as u8,
            _ => 0,
        })
        .collect()
}

const INFLATER: &str = "Ljava/util/zip/Inflater;";
const DATA_FORMAT_EXCEPTION: &str = "Ljava/util/zip/DataFormatException;";

const INFLATER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: inflater_init_zlib,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Z)V",
        handler: inflater_init,
    },
    MethodSpec {
        name: "setInput",
        proto: "([B)V",
        handler: inflater_set_input,
    },
    MethodSpec {
        name: "setInput",
        proto: "([BII)V",
        handler: inflater_set_input_range,
    },
    MethodSpec {
        name: "needsInput",
        proto: "()Z",
        handler: inflater_needs_input,
    },
    MethodSpec {
        name: "finished",
        proto: "()Z",
        handler: inflater_finished,
    },
    MethodSpec {
        name: "getRemaining",
        proto: "()I",
        handler: inflater_get_remaining,
    },
    MethodSpec {
        name: "getBytesWritten",
        proto: "()J",
        handler: inflater_get_bytes_written,
    },
    MethodSpec {
        name: "inflate",
        proto: "([B)I",
        handler: inflater_inflate_all,
    },
    MethodSpec {
        name: "inflate",
        proto: "([BII)I",
        handler: inflater_inflate_range,
    },
    MethodSpec {
        name: "end",
        proto: "()V",
        handler: inflater_end,
    },
];

// cite: libcore Inflater.java#Inflater, setInput, needsInput, finished, getRemaining, getBytesWritten, inflate, end
pub(crate) const INFLATER_CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: DATA_FORMAT_EXCEPTION,
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: INFLATER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: INFLATER_METHODS,
    },
];

fn inflater_start(
    call: &mut FrameworkCall<'_>,
    nowrap: bool,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = map_identity_key(receiver);
    call.collections_mut().inflaters.insert(
        key,
        InflaterState {
            decompress: flate2::Decompress::new(!nowrap),
            input: Vec::new(),
            consumed: 0,
            finished: false,
            output_pending: false,
        },
    );
    Ok(Some(DexExecutionResult::Void))
}

fn inflater_init_zlib(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    inflater_start(call, false)
}

fn inflater_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(nowrap)) = call.arg(1) else {
        return Ok(None);
    };
    let nowrap = *nowrap != 0;
    inflater_start(call, nowrap)
}

fn set_input(
    call: &mut FrameworkCall<'_>,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = map_identity_key(receiver);
    let bytes = array_bytes(call, array);
    let Some(slice) = offset
        .checked_add(length)
        .and_then(|end| bytes.get(offset..end))
    else {
        return Ok(None);
    };
    let mut collections = call.collections_mut();
    let Some(state) = collections.inflaters.get_mut(&key) else {
        return Ok(None);
    };
    state.input = slice.to_vec();
    state.consumed = 0;
    Ok(Some(DexExecutionResult::Void))
}

fn inflater_set_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let length = call.vm().array_len(&array).unwrap_or(0);
    set_input(call, &array, 0, length)
}

fn inflater_set_input_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(array), Some(DexValue::Int(offset)), Some(DexValue::Int(length))) =
        (call.arg(1).cloned(), call.arg(2), call.arg(3))
    else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(None);
    };
    set_input(call, &array, offset, length)
}

fn inflater_query(
    call: &mut FrameworkCall<'_>,
    read: fn(&InflaterState) -> i32,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = map_identity_key(receiver);
    let collections = call.collections();
    Ok(collections
        .inflaters
        .get(&key)
        .map(|state| DexExecutionResult::Int(read(state))))
}

fn inflater_needs_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    inflater_query(call, |state| {
        i32::from(state.consumed >= state.input.len() && !state.output_pending)
    })
}

fn inflater_finished(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    inflater_query(call, |state| i32::from(state.finished))
}

fn inflater_get_remaining(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    inflater_query(call, |state| (state.input.len() - state.consumed) as i32)
}

fn inflater_get_bytes_written(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = map_identity_key(receiver);
    Ok(call.collections().inflaters.get(&key).map(|state| {
        DexExecutionResult::Value(DexValue::Long(state.decompress.total_out() as i64))
    }))
}

fn inflater_inflate_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let length = call.vm().array_len(&array).unwrap_or(0);
    inflate(call, &array, 0, length)
}

fn inflater_inflate_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(array), Some(DexValue::Int(offset)), Some(DexValue::Int(length))) =
        (call.arg(1).cloned(), call.arg(2), call.arg(3))
    else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(None);
    };
    inflate(call, &array, offset, length)
}

// cite: libcore Inflater.java#inflate
fn inflate(
    call: &mut FrameworkCall<'_>,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = map_identity_key(receiver);
    let mut output = vec![0u8; length];
    let outcome = {
        let mut collections = call.collections_mut();
        let Some(state) = collections.inflaters.get_mut(&key) else {
            return Ok(None);
        };
        if state.finished {
            Ok(0)
        } else {
            let before_in = state.decompress.total_in();
            let before_out = state.decompress.total_out();
            let status = state.decompress.decompress(
                &state.input[state.consumed..],
                &mut output,
                flate2::FlushDecompress::None,
            );
            match status {
                Ok(status) => {
                    state.consumed += (state.decompress.total_in() - before_in) as usize;
                    state.finished = matches!(status, flate2::Status::StreamEnd);
                    let produced = (state.decompress.total_out() - before_out) as usize;
                    state.output_pending = produced == length && !state.finished;
                    Ok(produced)
                }
                Err(error) => Err(error.to_string()),
            }
        }
    };
    let produced = match outcome {
        Ok(produced) => produced,
        Err(message) => {
            return Ok(Some(errors::throw(call, DATA_FORMAT_EXCEPTION, &message)));
        }
    };
    for (index, byte) in output[..produced].iter().enumerate() {
        call.vm()
            .array_set(array, offset + index, DexValue::Int(i32::from(*byte as i8)));
    }
    Ok(Some(DexExecutionResult::Int(produced as i32)))
}

fn inflater_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = map_identity_key(receiver);
    call.collections_mut().inflaters.remove(&key);
    Ok(Some(DexExecutionResult::Void))
}
