use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::streams::{
    close_stream, unencoded_write_byte, unencoded_write_range, write_to_stream,
};
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_PUBLIC,
};

const FLAG_NO_PADDING: i32 = 1;
const FLAG_NO_WRAP: i32 = 2;
const FLAG_CRLF: i32 = 4;
const FLAG_URL_SAFE: i32 = 8;
const FLAG_NO_CLOSE: i32 = 16;

const STD_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const OUTPUT_STREAM: &str = "Landroid/util/Base64OutputStream;";

// cite: frameworks-base Base64.java#Base64
// cite: frameworks-base Base64OutputStream.java#Base64OutputStream, close
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: OUTPUT_STREAM,
        superclass: Some("Ljava/io/FilterOutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/OutputStream;I)V",
                handler: output_stream_init,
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
                handler: output_stream_flush,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: output_stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/util/Base64;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base Base64.java#DEFAULT, NO_PADDING, NO_WRAP, CRLF, URL_SAFE, NO_CLOSE
            StaticFieldSpec {
                name: "DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "NO_PADDING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "NO_WRAP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "CRLF",
                type_descriptor: "I",
                value: StaticFieldValue::Int(4),
            },
            StaticFieldSpec {
                name: "URL_SAFE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(8),
            },
            StaticFieldSpec {
                name: "NO_CLOSE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(16),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Base64.java#decode
            MethodSpec {
                name: "decode",
                proto: "(Ljava/lang/String;I)[B",
                handler: decode_string,
            },
            MethodSpec {
                name: "decode",
                proto: "([BI)[B",
                handler: decode_bytes,
            },
            MethodSpec {
                name: "decode",
                proto: "([BIII)[B",
                handler: decode_bytes_slice,
            },
            // cite: frameworks-base Base64.java#encode
            MethodSpec {
                name: "encode",
                proto: "([BI)[B",
                handler: encode_bytes,
            },
            MethodSpec {
                name: "encode",
                proto: "([BIII)[B",
                handler: encode_bytes_slice,
            },
            // cite: frameworks-base Base64.java#encodeToString
            MethodSpec {
                name: "encodeToString",
                proto: "([BI)Ljava/lang/String;",
                handler: encode_to_string,
            },
            MethodSpec {
                name: "encodeToString",
                proto: "([BIII)Ljava/lang/String;",
                handler: encode_to_string_slice,
            },
        ],
    },
];

fn stream_field(type_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: OUTPUT_STREAM.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn output_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(out), Some(DexValue::Int(flags))) = (
        call.arg(0).cloned(),
        call.arg(1).cloned(),
        call.arg(2).cloned(),
    ) else {
        return Ok(None);
    };
    if !call.write_field(
        &receiver,
        &stream_field("Ljava/io/OutputStream;", "out"),
        out,
    ) || !call.write_field(&receiver, &stream_field("I", "flags"), DexValue::Int(flags))
    {
        return Ok(None);
    }
    let key = call.value_identity_key(&receiver);
    call.io_net_mut()
        .unencoded_stream_bytes
        .insert(key, Vec::new());
    Ok(Some(DexExecutionResult::Void))
}

fn output_stream_flush(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn output_stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let key = call.value_identity_key(&receiver);
    let Some(plain) = call.io_net_mut().unencoded_stream_bytes.remove(&key) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let (Some(out), Some(DexValue::Int(flags))) = (
        call.read_field(&receiver, &stream_field("Ljava/io/OutputStream;", "out")),
        call.read_field(&receiver, &stream_field("I", "flags")),
    ) else {
        return Ok(None);
    };
    export!(write_to_stream(call, &out, &base64_encode(&plain, flags)));
    if (flags & FLAG_NO_CLOSE) == 0 {
        export!(close_stream(call, &out));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn read_byte_array(call: &FrameworkCall<'_>, array: &DexValue) -> Option<Vec<u8>> {
    let values = call.vm().array_to_vec(array)?;
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        let DexValue::Int(b) = value else {
            return None;
        };
        out.push(b as u8);
    }
    Some(out)
}

fn allocate_byte_array(call: &FrameworkCall<'_>, bytes: &[u8]) -> DexValue {
    let values = bytes
        .iter()
        .map(|&b| DexValue::Int(i32::from(b as i8)))
        .collect();
    call.vm().allocate_filled_array("[B".to_owned(), values)
}

// cite: frameworks-base Base64.java#Encoder
pub(crate) fn base64_encode(input: &[u8], flags: i32) -> Vec<u8> {
    let alphabet = if (flags & FLAG_URL_SAFE) != 0 {
        URL_ALPHABET
    } else {
        STD_ALPHABET
    };
    let no_padding = (flags & FLAG_NO_PADDING) != 0;
    let no_wrap = (flags & FLAG_NO_WRAP) != 0;
    let use_crlf = (flags & FLAG_CRLF) != 0;

    let mut out = Vec::with_capacity(input.len().div_ceil(3) * 4 + 16);
    let mut line_len = 0usize;

    let mut push_byte = |out: &mut Vec<u8>, byte: u8| {
        out.push(byte);
        if !no_wrap {
            line_len += 1;
            if line_len == 76 {
                if use_crlf {
                    out.push(b'\r');
                }
                out.push(b'\n');
                line_len = 0;
            }
        }
    };

    let mut i = 0;
    while i + 3 <= input.len() {
        let triple =
            (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8) | u32::from(input[i + 2]);
        push_byte(&mut out, alphabet[((triple >> 18) & 0x3f) as usize]);
        push_byte(&mut out, alphabet[((triple >> 12) & 0x3f) as usize]);
        push_byte(&mut out, alphabet[((triple >> 6) & 0x3f) as usize]);
        push_byte(&mut out, alphabet[(triple & 0x3f) as usize]);
        i += 3;
    }

    let rem = input.len() - i;
    if rem == 1 {
        let v = u32::from(input[i]) << 16;
        push_byte(&mut out, alphabet[((v >> 18) & 0x3f) as usize]);
        push_byte(&mut out, alphabet[((v >> 12) & 0x3f) as usize]);
        if !no_padding {
            push_byte(&mut out, b'=');
            push_byte(&mut out, b'=');
        }
    } else if rem == 2 {
        let v = (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8);
        push_byte(&mut out, alphabet[((v >> 18) & 0x3f) as usize]);
        push_byte(&mut out, alphabet[((v >> 12) & 0x3f) as usize]);
        push_byte(&mut out, alphabet[((v >> 6) & 0x3f) as usize]);
        if !no_padding {
            push_byte(&mut out, b'=');
        }
    }

    if !no_wrap && line_len > 0 {
        if use_crlf {
            out.push(b'\r');
        }
        out.push(b'\n');
    }

    out
}

// cite: frameworks-base Base64.java#Decoder
pub(crate) fn base64_decode(input: &[u8], flags: i32) -> std::result::Result<Vec<u8>, ()> {
    let url_safe = (flags & FLAG_URL_SAFE) != 0;
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;

    for &byte in input {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            break;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' if !url_safe => 62,
            b'/' if !url_safe => 63,
            b'-' if url_safe => 62,
            b'_' if url_safe => 63,
            _ => return Err(()),
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn decode_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([str_arg, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(text) = call.vm().string_text(str_arg) else {
        return Ok(None);
    };
    match base64_decode(text.as_bytes(), *flags) {
        Ok(bytes) => Ok(Some(DexExecutionResult::Value(allocate_byte_array(
            call, &bytes,
        )))),
        Err(()) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        ))),
    }
}

fn decode_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bytes_arg, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(input) = read_byte_array(call, bytes_arg) else {
        return Ok(None);
    };
    match base64_decode(&input, *flags) {
        Ok(bytes) => Ok(Some(DexExecutionResult::Value(allocate_byte_array(
            call, &bytes,
        )))),
        Err(()) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        ))),
    }
}

fn decode_bytes_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bytes_arg, DexValue::Int(offset), DexValue::Int(len), DexValue::Int(flags)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(input) = read_byte_array(call, bytes_arg) else {
        return Ok(None);
    };
    let (Ok(start), Ok(count)) = (usize::try_from(*offset), usize::try_from(*len)) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let Some(slice) = start
        .checked_add(count)
        .and_then(|end| input.get(start..end))
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    match base64_decode(slice, *flags) {
        Ok(bytes) => Ok(Some(DexExecutionResult::Value(allocate_byte_array(
            call, &bytes,
        )))),
        Err(()) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        ))),
    }
}

fn encode_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bytes_arg, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(input) = read_byte_array(call, bytes_arg) else {
        return Ok(None);
    };
    let encoded = base64_encode(&input, *flags);
    Ok(Some(DexExecutionResult::Value(allocate_byte_array(
        call, &encoded,
    ))))
}

fn encode_bytes_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bytes_arg, DexValue::Int(offset), DexValue::Int(len), DexValue::Int(flags)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(input) = read_byte_array(call, bytes_arg) else {
        return Ok(None);
    };
    let (Ok(start), Ok(count)) = (usize::try_from(*offset), usize::try_from(*len)) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let Some(slice) = start
        .checked_add(count)
        .and_then(|end| input.get(start..end))
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let encoded = base64_encode(slice, *flags);
    Ok(Some(DexExecutionResult::Value(allocate_byte_array(
        call, &encoded,
    ))))
}

fn encode_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bytes_arg, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let Some(input) = read_byte_array(call, bytes_arg) else {
        return Ok(None);
    };
    let encoded = base64_encode(&input, *flags);
    let text = String::from_utf8_lossy(&encoded).into_owned();
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text,
    )))))
}

fn encode_to_string_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bytes_arg, DexValue::Int(offset), DexValue::Int(len), DexValue::Int(flags)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(input) = read_byte_array(call, bytes_arg) else {
        return Ok(None);
    };
    let (Ok(start), Ok(count)) = (usize::try_from(*offset), usize::try_from(*len)) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let Some(slice) = start
        .checked_add(count)
        .and_then(|end| input.get(start..end))
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let encoded = base64_encode(slice, *flags);
    let text = String::from_utf8_lossy(&encoded).into_owned();
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text,
    )))))
}

#[cfg(test)]
mod tests {
    use super::{base64_decode, base64_encode, FLAG_NO_PADDING, FLAG_NO_WRAP, FLAG_URL_SAFE};

    #[test]
    fn base64_encode_decode_matches_aosp_flags() {
        // cite: frameworks-base Base64.java#encodeToString, decode
        let input = b"hello world\xfb\xff";
        let std_no_wrap = base64_encode(input, FLAG_NO_WRAP);
        assert_eq!(std_no_wrap, b"aGVsbG8gd29ybGT7/w==");
        assert_eq!(base64_decode(&std_no_wrap, 0).unwrap(), input);

        let url_no_pad = base64_encode(input, FLAG_NO_WRAP | FLAG_NO_PADDING | FLAG_URL_SAFE);
        assert_eq!(url_no_pad, b"aGVsbG8gd29ybGT7_w");
        assert_eq!(base64_decode(&url_no_pad, FLAG_URL_SAFE).unwrap(), input);
    }
}
