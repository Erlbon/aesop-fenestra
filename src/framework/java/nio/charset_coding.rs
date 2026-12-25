use std::rc::Rc;

use super::char_buffer;
use super::decode::{decode, supported_charset_name, CoderOutcome};
use super::encode::encode;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::throwable::{
    throwable_class, throwable_get_message, throwable_init_message,
};
use crate::framework::javax::net::ssl::values::byte_array;
use crate::framework::state::{CharsetDecoderState, CharsetEncoderState, CodingAction};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const CHARSET_PREFIX: &str = "Ljava/nio/charset/Charset;:";
const CODER_RESULT_PREFIX: &str = "Ljava/nio/charset/CoderResult;:";
const CODING_ACTION_PREFIX: &str = "Ljava/nio/charset/CodingErrorAction;:";
const DECODER_DESCRIPTOR: &str = "Ljava/nio/charset/CharsetDecoder;";
const ENCODER_DESCRIPTOR: &str = "Ljava/nio/charset/CharsetEncoder;";

const CHARSET_NAME_EXCEPTION_METHODS: &[MethodSpec] = &[
    // cite: libcore UnsupportedCharsetException.java#UnsupportedCharsetException, getCharsetName
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: throwable_init_message,
    },
    MethodSpec {
        name: "getCharsetName",
        proto: "()Ljava/lang/String;",
        handler: throwable_get_message,
    },
];

// cite: libcore CharsetEncoder.java#CharsetEncoder, onMalformedInput, onUnmappableCharacter, encode, flush, reset, charset
// cite: libcore CharsetDecoder.java#CharsetDecoder, onMalformedInput, onUnmappableCharacter, decode, flush, reset, charset
// cite: libcore CoderResult.java#CoderResult, UNDERFLOW, OVERFLOW, isUnderflow, isOverflow, isError, isMalformed, isUnmappable, length, throwException
// cite: libcore CodingErrorAction.java#CodingErrorAction, IGNORE, REPLACE, REPORT
// cite: libcore CharacterCodingException.java#CharacterCodingException
// cite: libcore MalformedInputException.java#MalformedInputException
// cite: libcore UnmappableCharacterException.java#UnmappableCharacterException
// cite: libcore BufferUnderflowException.java#BufferUnderflowException
// cite: libcore IllegalCharsetNameException.java#IllegalCharsetNameException, getCharsetName
// cite: libcore UnsupportedCharsetException.java#UnsupportedCharsetException, getCharsetName
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    throwable_class(
        "Ljava/nio/charset/IllegalCharsetNameException;",
        "Ljava/lang/IllegalArgumentException;",
        CHARSET_NAME_EXCEPTION_METHODS,
    ),
    throwable_class(
        "Ljava/nio/charset/UnsupportedCharsetException;",
        "Ljava/lang/IllegalArgumentException;",
        CHARSET_NAME_EXCEPTION_METHODS,
    ),
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/CharsetDecoder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "onMalformedInput",
                proto: "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetDecoder;",
                handler: decoder_on_malformed_input,
            },
            MethodSpec {
                name: "onUnmappableCharacter",
                proto: "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetDecoder;",
                handler: decoder_on_unmappable_character,
            },
            MethodSpec {
                name: "decode",
                proto:
                    "(Ljava/nio/ByteBuffer;Ljava/nio/CharBuffer;Z)Ljava/nio/charset/CoderResult;",
                handler: decoder_decode,
            },
            MethodSpec {
                name: "decode",
                proto: "(Ljava/nio/ByteBuffer;)Ljava/nio/CharBuffer;",
                handler: decoder_decode_all,
            },
            MethodSpec {
                name: "flush",
                proto: "(Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;",
                handler: decoder_flush,
            },
            MethodSpec {
                name: "reset",
                proto: "()Ljava/nio/charset/CharsetDecoder;",
                handler: decoder_reset,
            },
            MethodSpec {
                name: "charset",
                proto: "()Ljava/nio/charset/Charset;",
                handler: decoder_charset,
            },
            // cite: libcore CharsetDecoder.java#maxCharsPerByte
            MethodSpec {
                name: "maxCharsPerByte",
                proto: "()F",
                handler: |_| Ok(Some(DexExecutionResult::Value(DexValue::Float(1.0)))),
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: ENCODER_DESCRIPTOR,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "onMalformedInput",
                proto: "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;",
                handler: encoder_on_malformed_input,
            },
            MethodSpec {
                name: "onUnmappableCharacter",
                proto: "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;",
                handler: encoder_on_unmappable_character,
            },
            MethodSpec {
                name: "encode",
                proto:
                    "(Ljava/nio/CharBuffer;Ljava/nio/ByteBuffer;Z)Ljava/nio/charset/CoderResult;",
                handler: encoder_encode,
            },
            MethodSpec {
                name: "encode",
                proto: "(Ljava/nio/CharBuffer;)Ljava/nio/ByteBuffer;",
                handler: encoder_encode_all,
            },
            MethodSpec {
                name: "flush",
                proto: "(Ljava/nio/ByteBuffer;)Ljava/nio/charset/CoderResult;",
                handler: decoder_flush,
            },
            MethodSpec {
                name: "reset",
                proto: "()Ljava/nio/charset/CharsetEncoder;",
                handler: encoder_reset,
            },
            MethodSpec {
                name: "charset",
                proto: "()Ljava/nio/charset/Charset;",
                handler: encoder_charset,
            },
            MethodSpec {
                name: "maxBytesPerChar",
                proto: "()F",
                handler: encoder_max_bytes_per_char,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/CoderResult;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "UNDERFLOW",
                type_descriptor: "Ljava/nio/charset/CoderResult;",
                value: StaticFieldValue::Dynamic(coder_result_underflow),
            },
            StaticFieldSpec {
                name: "OVERFLOW",
                type_descriptor: "Ljava/nio/charset/CoderResult;",
                value: StaticFieldValue::Dynamic(coder_result_overflow),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "isUnderflow",
                proto: "()Z",
                handler: coder_result_is_underflow,
            },
            MethodSpec {
                name: "isOverflow",
                proto: "()Z",
                handler: coder_result_is_overflow,
            },
            MethodSpec {
                name: "isError",
                proto: "()Z",
                handler: coder_result_is_error,
            },
            MethodSpec {
                name: "isMalformed",
                proto: "()Z",
                handler: coder_result_is_malformed,
            },
            MethodSpec {
                name: "isUnmappable",
                proto: "()Z",
                handler: coder_result_is_unmappable,
            },
            MethodSpec {
                name: "length",
                proto: "()I",
                handler: coder_result_length,
            },
            MethodSpec {
                name: "throwException",
                proto: "()V",
                handler: coder_result_throw_exception,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/CodingErrorAction;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "IGNORE",
                type_descriptor: "Ljava/nio/charset/CodingErrorAction;",
                value: StaticFieldValue::Dynamic(action_ignore),
            },
            StaticFieldSpec {
                name: "REPLACE",
                type_descriptor: "Ljava/nio/charset/CodingErrorAction;",
                value: StaticFieldValue::Dynamic(action_replace),
            },
            StaticFieldSpec {
                name: "REPORT",
                type_descriptor: "Ljava/nio/charset/CodingErrorAction;",
                value: StaticFieldValue::Dynamic(action_report),
            },
        ],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/CharacterCodingException;",
        superclass: Some("Ljava/io/IOException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/MalformedInputException;",
        superclass: Some("Ljava/nio/charset/CharacterCodingException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/UnmappableCharacterException;",
        superclass: Some("Ljava/nio/charset/CharacterCodingException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/BufferUnderflowException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

pub(crate) fn charset_reference_name(reference: &str) -> Option<String> {
    reference.strip_prefix(CHARSET_PREFIX).map(str::to_owned)
}

// cite: libcore Charset.java#decode
pub(crate) fn decode_text(charset: &str, bytes: &[u8]) -> Option<String> {
    let mut state = CharsetDecoderState {
        charset: supported_charset_name(charset)?.to_owned(),
        malformed: CodingAction::Replace,
        unmappable: CodingAction::Replace,
        utf16_big_endian: None,
    };
    let decoded = decode(&mut state, bytes, usize::MAX, true)?;
    String::from_utf16(&decoded.units).ok()
}

// cite: libcore Charset.java#encode
pub(crate) fn encode_text(charset: &str, text: &str) -> Option<Vec<u8>> {
    let mut state = CharsetEncoderState {
        charset: supported_charset_name(charset)?.to_owned(),
        malformed: CodingAction::Replace,
        unmappable: CodingAction::Replace,
        byte_order_mark_written: false,
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    encode(&mut state, &units, usize::MAX, true).map(|encoded| encoded.bytes)
}

fn reference(prefix: &str, suffix: &str) -> DexValue {
    DexValue::Reference(Rc::from(format!("{prefix}{suffix}")))
}

fn coder_result_ref(outcome: CoderOutcome) -> DexValue {
    match outcome {
        CoderOutcome::Underflow => reference(CODER_RESULT_PREFIX, "UNDERFLOW"),
        CoderOutcome::Overflow => reference(CODER_RESULT_PREFIX, "OVERFLOW"),
        CoderOutcome::Malformed(length) => {
            reference(CODER_RESULT_PREFIX, &format!("MALFORMED:{length}"))
        }
        CoderOutcome::Unmappable(length) => {
            reference(CODER_RESULT_PREFIX, &format!("UNMAPPABLE:{length}"))
        }
    }
}

fn coder_outcome(value: &DexValue) -> Option<CoderOutcome> {
    let DexValue::Reference(text) = value else {
        return None;
    };
    let suffix = text.strip_prefix(CODER_RESULT_PREFIX)?;
    match suffix {
        "UNDERFLOW" => Some(CoderOutcome::Underflow),
        "OVERFLOW" => Some(CoderOutcome::Overflow),
        _ => {
            let (kind, length) = suffix.split_once(':')?;
            let length = length.parse().ok()?;
            match kind {
                "MALFORMED" => Some(CoderOutcome::Malformed(length)),
                "UNMAPPABLE" => Some(CoderOutcome::Unmappable(length)),
                _ => None,
            }
        }
    }
}

fn coder_result_underflow(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(coder_result_ref(CoderOutcome::Underflow))
}

fn coder_result_overflow(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(coder_result_ref(CoderOutcome::Overflow))
}

fn action_ignore(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(reference(CODING_ACTION_PREFIX, "IGNORE"))
}

fn action_replace(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(reference(CODING_ACTION_PREFIX, "REPLACE"))
}

fn action_report(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(reference(CODING_ACTION_PREFIX, "REPORT"))
}

fn coding_action(value: &DexValue) -> Option<CodingAction> {
    let DexValue::Reference(text) = value else {
        return None;
    };
    match text.strip_prefix(CODING_ACTION_PREFIX)? {
        "IGNORE" => Some(CodingAction::Ignore),
        "REPLACE" => Some(CodingAction::Replace),
        "REPORT" => Some(CodingAction::Report),
        _ => None,
    }
}

pub(super) fn charset_new_decoder(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Reference(charset)) = call.arg(0) else {
        return Ok(None);
    };
    let Some(name) = charset.strip_prefix(CHARSET_PREFIX) else {
        return Ok(None);
    };
    let Some(canonical) = supported_charset_name(name) else {
        return Ok(None);
    };
    let decoder = call.alloc_object(DECODER_DESCRIPTOR);
    let key = call.value_identity_key(&decoder);
    call.nio_mut().decoders.insert(
        key,
        CharsetDecoderState {
            charset: canonical.to_string(),
            malformed: CodingAction::Report,
            unmappable: CodingAction::Report,
            utf16_big_endian: None,
        },
    );
    Ok(Some(DexExecutionResult::Value(decoder)))
}

// cite: libcore Charset.java#newEncoder
pub(super) fn charset_new_encoder(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Reference(charset)) = call.arg(0) else {
        return Ok(None);
    };
    let Some(name) = charset.strip_prefix(CHARSET_PREFIX) else {
        return Ok(None);
    };
    let Some(canonical) = supported_charset_name(name) else {
        return Ok(None);
    };
    let encoder = call.alloc_object(ENCODER_DESCRIPTOR);
    let key = call.value_identity_key(&encoder);
    call.nio_mut().encoders.insert(
        key,
        CharsetEncoderState {
            charset: canonical.to_string(),
            malformed: CodingAction::Report,
            unmappable: CodingAction::Report,
            byte_order_mark_written: false,
        },
    );
    Ok(Some(DexExecutionResult::Value(encoder)))
}

fn set_encoder_action(
    call: &mut FrameworkCall<'_>,
    apply: fn(&mut CharsetEncoderState, CodingAction),
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, action]) = call.args() else {
        return Ok(None);
    };
    let Some(action) = coding_action(action) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(state) = nio.encoders.get_mut(&key) else {
        return Ok(None);
    };
    apply(state, action);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn encoder_on_malformed_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_encoder_action(call, |state, action| state.malformed = action)
}

fn encoder_on_unmappable_character(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_encoder_action(call, |state, action| state.unmappable = action)
}

fn encoder_encode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([encoder, input, output, DexValue::Int(end_of_input)]) = call.args() else {
        return Ok(None);
    };
    let encoder_key = call.value_identity_key(encoder);
    let input_key = call.value_identity_key(input);
    let output_key = call.value_identity_key(output);
    super::buffer::sync_backing_in(call, &output_key);
    let Some(mut state) = call.nio().encoders.get(&encoder_key).cloned() else {
        return Ok(None);
    };
    let Some(input_units) = char_buffer::remaining_unit_values(call, &input_key) else {
        return Ok(None);
    };
    let Some(output_room) = super::buffer::remaining_byte_room(call, &output_key) else {
        return Ok(None);
    };
    let Some(result) = encode(&mut state, &input_units, output_room, *end_of_input != 0) else {
        return Ok(None);
    };
    if !super::buffer::append_bytes(call, &output_key, &result.bytes) {
        return Ok(None);
    }
    char_buffer::consume_units(call, &input_key, result.consumed);
    call.nio_mut().encoders.insert(encoder_key, state);
    Ok(Some(DexExecutionResult::Value(coder_result_ref(
        result.outcome,
    ))))
}

// cite: libcore CharsetEncoder.java#encode
fn encoder_encode_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const BYTE_BUFFER: &str = "Ljava/nio/ByteBuffer;";
    let Some([encoder, input]) = call.args() else {
        return Ok(None);
    };
    let encoder_key = call.value_identity_key(encoder);
    let input_key = call.value_identity_key(input);
    let Some(mut state) = call.nio().encoders.get(&encoder_key).cloned() else {
        return Ok(None);
    };
    state.byte_order_mark_written = false;
    let units = char_buffer::remaining_unit_values(call, &input_key);
    let Some(result) = units.and_then(|units| encode(&mut state, &units, usize::MAX, true)) else {
        return Ok(None);
    };
    if result.outcome != CoderOutcome::Underflow {
        return Ok(Some(coding_failure(call, result.outcome)));
    }
    char_buffer::consume_units(call, &input_key, result.consumed);
    let bytes = [byte_array(call, &result.bytes)];
    let (vm, depth) = (call.vm(), call.depth());
    vm.call_java_static(BYTE_BUFFER, "wrap", &["[B"], BYTE_BUFFER, &bytes, depth)
        .map(|buffer| Some(DexExecutionResult::Value(buffer)))
}

// cite: libcore CharsetDecoder.java#decode
fn decoder_decode_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const CHAR_BUFFER: &str = "Ljava/nio/CharBuffer;";
    let Some([decoder, input]) = call.args() else {
        return Ok(None);
    };
    let decoder_key = call.value_identity_key(decoder);
    let input_key = call.value_identity_key(input);
    super::buffer::sync_backing_in(call, &input_key);
    let result = {
        let mut nio = call.nio_mut();
        let Some(mut state) = nio.decoders.get(&decoder_key).cloned() else {
            return Ok(None);
        };
        state.utf16_big_endian = None;
        let Some(buffer) = nio.buffers.get_mut(&input_key) else {
            return Ok(None);
        };
        let Some(result) = decode(&mut state, &buffer.remaining_bytes(), usize::MAX, true) else {
            return Ok(None);
        };
        buffer.position += result.consumed;
        result
    };
    if result.outcome != CoderOutcome::Underflow {
        return Ok(Some(coding_failure(call, result.outcome)));
    }
    let units = result.units.into_iter();
    let units = units.map(|unit| DexValue::Int(unit.into())).collect();
    let units = [call.alloc_filled_array("[C", units)];
    let (vm, depth) = (call.vm(), call.depth());
    vm.call_java_static(CHAR_BUFFER, "wrap", &["[C"], CHAR_BUFFER, &units, depth)
        .map(|buffer| Some(DexExecutionResult::Value(buffer)))
}

fn encoder_reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(state) = nio.encoders.get_mut(&key) else {
        return Ok(None);
    };
    state.byte_order_mark_written = false;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore CharsetEncoder.java#maxBytesPerChar
fn encoder_max_bytes_per_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    Ok(call.nio().encoders.get(&key).map(|state| {
        let bytes = match state.charset.as_ref() {
            "US-ASCII" | "ISO-8859-1" => 1.0,
            "UTF-16BE" | "UTF-16LE" => 2.0,
            "UTF-16" => 4.0,
            _ => 3.0,
        };
        DexExecutionResult::Value(DexValue::Float(bytes))
    }))
}

fn encoder_charset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(name) = call
        .nio()
        .encoders
        .get(&key)
        .map(|state| state.charset.clone())
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(reference(
        CHARSET_PREFIX,
        &name,
    ))))
}

fn set_action(
    call: &mut FrameworkCall<'_>,
    apply: fn(&mut CharsetDecoderState, CodingAction),
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, action]) = call.args() else {
        return Ok(None);
    };
    let Some(action) = coding_action(action) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(state) = nio.decoders.get_mut(&key) else {
        return Ok(None);
    };
    apply(state, action);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn decoder_on_malformed_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_action(call, |state, action| state.malformed = action)
}

fn decoder_on_unmappable_character(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_action(call, |state, action| state.unmappable = action)
}

fn decoder_decode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([decoder, input, output, DexValue::Int(end_of_input)]) = call.args() else {
        return Ok(None);
    };
    let decoder_key = call.value_identity_key(decoder);
    let input_key = call.value_identity_key(input);
    let output_key = call.value_identity_key(output);
    super::buffer::sync_backing_in(call, &input_key);
    let Some(mut state) = call.nio().decoders.get(&decoder_key).cloned() else {
        return Ok(None);
    };
    let Some(input_bytes) = call
        .nio()
        .buffers
        .get(&input_key)
        .map(|buffer| buffer.remaining_bytes())
    else {
        return Ok(None);
    };
    let Some(output_room) = char_buffer::remaining_units(call, &output_key) else {
        return Ok(None);
    };
    let Some(result) = decode(&mut state, &input_bytes, output_room, *end_of_input != 0) else {
        return Ok(None);
    };
    if !char_buffer::append_units(call, &output_key, &result.units) {
        return Ok(None);
    }
    {
        let mut nio = call.nio_mut();
        nio.decoders.insert(decoder_key, state);
        if let Some(buffer) = nio.buffers.get_mut(&input_key) {
            buffer.position += result.consumed;
        }
    }
    Ok(Some(DexExecutionResult::Value(coder_result_ref(
        result.outcome,
    ))))
}

fn decoder_flush(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(coder_result_ref(
        CoderOutcome::Underflow,
    ))))
}

fn decoder_reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(state) = nio.decoders.get_mut(&key) else {
        return Ok(None);
    };
    state.utf16_big_endian = None;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn decoder_charset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(name) = call
        .nio()
        .decoders
        .get(&key)
        .map(|state| state.charset.clone())
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(reference(
        CHARSET_PREFIX,
        &name,
    ))))
}

fn outcome_of(call: &FrameworkCall<'_>) -> Option<CoderOutcome> {
    coder_outcome(call.arg(0)?)
}

fn flag(value: bool) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(i32::from(value))))
}

fn coder_result_is_underflow(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match outcome_of(call) {
        Some(outcome) => flag(outcome == CoderOutcome::Underflow),
        None => Ok(None),
    }
}

fn coder_result_is_overflow(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match outcome_of(call) {
        Some(outcome) => flag(outcome == CoderOutcome::Overflow),
        None => Ok(None),
    }
}

fn coder_result_is_error(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match outcome_of(call) {
        Some(outcome) => flag(matches!(
            outcome,
            CoderOutcome::Malformed(_) | CoderOutcome::Unmappable(_)
        )),
        None => Ok(None),
    }
}

fn coder_result_is_malformed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match outcome_of(call) {
        Some(outcome) => flag(matches!(outcome, CoderOutcome::Malformed(_))),
        None => Ok(None),
    }
}

fn coder_result_is_unmappable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match outcome_of(call) {
        Some(outcome) => flag(matches!(outcome, CoderOutcome::Unmappable(_))),
        None => Ok(None),
    }
}

fn coder_result_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match outcome_of(call) {
        Some(CoderOutcome::Malformed(length) | CoderOutcome::Unmappable(length)) => {
            Ok(Some(DexExecutionResult::Int(length as i32)))
        }
        Some(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/UnsupportedOperationException;"),
        ))),
        None => Ok(None),
    }
}

fn coder_result_throw_exception(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(outcome_of(call).map(|outcome| coding_failure(call, outcome)))
}

fn coding_failure(call: &FrameworkCall<'_>, outcome: CoderOutcome) -> DexExecutionResult {
    let exception = match outcome {
        CoderOutcome::Underflow => "Ljava/nio/BufferUnderflowException;",
        CoderOutcome::Overflow => "Ljava/nio/BufferOverflowException;",
        CoderOutcome::Malformed(_) => "Ljava/nio/charset/MalformedInputException;",
        CoderOutcome::Unmappable(_) => "Ljava/nio/charset/UnmappableCharacterException;",
    };
    DexExecutionResult::Throw(call.alloc_object(exception))
}
