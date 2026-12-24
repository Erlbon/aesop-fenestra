use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::character;
use crate::framework::java::lang::primitives_impl as java_primitives;
use crate::framework::java::text::impls as java_text;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

const STRING_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "([CII)V",
        handler: string_init_char_array_range,
    },
    MethodSpec {
        name: "<init>",
        proto: "([C)V",
        handler: string_init_char_array,
    },
    // cite: libcore String.java#String
    MethodSpec {
        name: "<init>",
        proto: "([B)V",
        handler: string_init_byte_array,
    },
    MethodSpec {
        name: "<init>",
        proto: "([BLjava/nio/charset/Charset;)V",
        handler: string_init_byte_array,
    },
    MethodSpec {
        name: "<init>",
        proto: "([BLjava/lang/String;)V",
        handler: string_init_byte_array,
    },
    MethodSpec {
        name: "<init>",
        proto: "([BII)V",
        handler: string_init_byte_array_range,
    },
    MethodSpec {
        name: "<init>",
        proto: "([BIILjava/nio/charset/Charset;)V",
        handler: string_init_byte_array_range,
    },
    MethodSpec {
        name: "<init>",
        proto: "([BIILjava/lang/String;)V",
        handler: string_init_byte_array_range,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: string_to_string,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(Ljava/lang/Object;)Ljava/lang/String;",
        handler: string_value_of_object,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(Z)Ljava/lang/String;",
        handler: string_value_of_boolean,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(C)Ljava/lang/String;",
        handler: string_value_of_char,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(I)Ljava/lang/String;",
        handler: string_value_of_int,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(J)Ljava/lang/String;",
        handler: string_value_of_long,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(D)Ljava/lang/String;",
        handler: string_value_of_double,
    },
    MethodSpec {
        name: "format",
        proto: "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
        handler: string_format,
    },
    MethodSpec {
        name: "format",
        proto: "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
        handler: string_format,
    },
    // cite: libcore String.java#trim
    MethodSpec {
        name: "trim",
        proto: "()Ljava/lang/String;",
        handler: string_trim,
    },
    // cite: libcore String.java#join
    MethodSpec {
        name: "join",
        proto: "(Ljava/lang/CharSequence;Ljava/lang/Iterable;)Ljava/lang/String;",
        handler: string_join_iterable,
    },
    // cite: libcore String.java#getBytes
    MethodSpec {
        name: "getBytes",
        proto: "()[B",
        handler: string_get_bytes,
    },
    MethodSpec {
        name: "getBytes",
        proto: "(Ljava/nio/charset/Charset;)[B",
        handler: string_get_bytes,
    },
    MethodSpec {
        name: "getBytes",
        proto: "(Ljava/lang/String;)[B",
        handler: string_get_bytes,
    },
    MethodSpec {
        name: "equals",
        proto: "(Ljava/lang/Object;)Z",
        handler: string_equals,
    },
    MethodSpec {
        name: "contentEquals",
        proto: "(Ljava/lang/CharSequence;)Z",
        handler: string_content_equals,
    },
    MethodSpec {
        name: "contentEquals",
        proto: "(Ljava/lang/StringBuffer;)Z",
        handler: string_content_equals,
    },
    MethodSpec {
        name: "equalsIgnoreCase",
        proto: "(Ljava/lang/String;)Z",
        handler: string_equals_ignore_case,
    },
    MethodSpec {
        name: "regionMatches",
        proto: "(ILjava/lang/String;II)Z",
        handler: string_region_matches,
    },
    MethodSpec {
        name: "regionMatches",
        proto: "(ZILjava/lang/String;II)Z",
        handler: string_region_matches,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/CharSequence;)Z",
        handler: string_contains,
    },
    MethodSpec {
        name: "compareToIgnoreCase",
        proto: "(Ljava/lang/String;)I",
        handler: string_compare_to_ignore_case,
    },
    MethodSpec {
        name: "startsWith",
        proto: "(Ljava/lang/String;)Z",
        handler: string_starts_with,
    },
    // cite: libcore String.java#startsWith
    MethodSpec {
        name: "startsWith",
        proto: "(Ljava/lang/String;I)Z",
        handler: string_starts_with_offset,
    },
    MethodSpec {
        name: "endsWith",
        proto: "(Ljava/lang/String;)Z",
        handler: string_ends_with,
    },
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: string_length,
    },
    MethodSpec {
        name: "getChars",
        proto: "(II[CI)V",
        handler: string_get_chars,
    },
    MethodSpec {
        name: "hashCode",
        proto: "()I",
        handler: string_hash_code,
    },
    MethodSpec {
        name: "charAt",
        proto: "(I)C",
        handler: string_char_at,
    },
    MethodSpec {
        name: "codePointAt",
        proto: "(I)I",
        handler: string_code_point_at,
    },
    // cite: libcore String.java#codePointCount
    MethodSpec {
        name: "codePointCount",
        proto: "(II)I",
        handler: string_code_point_count,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: string_is_empty,
    },
    MethodSpec {
        name: "substring",
        proto: "(I)Ljava/lang/String;",
        handler: string_substring,
    },
    MethodSpec {
        name: "substring",
        proto: "(II)Ljava/lang/String;",
        handler: string_substring_range,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/String;)I",
        handler: string_index_of,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/String;I)I",
        handler: string_index_of,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(I)I",
        handler: string_index_of_code_point,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(II)I",
        handler: string_index_of_code_point,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(I)I",
        handler: string_last_index_of_code_point,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(II)I",
        handler: string_last_index_of_code_point,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(Ljava/lang/String;)I",
        handler: string_last_index_of,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(Ljava/lang/String;I)I",
        handler: string_last_index_of,
    },
    MethodSpec {
        name: "split",
        proto: "(Ljava/lang/String;)[Ljava/lang/String;",
        handler: string_split,
    },
    // cite: libcore String.java#replace
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
        handler: string_replace_char_sequence,
    },
    // cite: libcore String.java#replaceAll
    MethodSpec {
        name: "replaceAll",
        proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        handler: string_replace_all,
    },
    // cite: libcore String.java#matches
    MethodSpec {
        name: "matches",
        proto: "(Ljava/lang/String;)Z",
        handler: string_matches,
    },
    MethodSpec {
        name: "split",
        proto: "(Ljava/lang/String;I)[Ljava/lang/String;",
        handler: string_split,
    },
    MethodSpec {
        name: "replace",
        proto: "(CC)Ljava/lang/String;",
        handler: string_replace_chars,
    },
    MethodSpec {
        name: "concat",
        proto: "(Ljava/lang/String;)Ljava/lang/String;",
        handler: string_concat,
    },
    MethodSpec {
        name: "toLowerCase",
        proto: "(Ljava/util/Locale;)Ljava/lang/String;",
        handler: string_to_lower_case_locale,
    },
    MethodSpec {
        name: "toUpperCase",
        proto: "(Ljava/util/Locale;)Ljava/lang/String;",
        handler: string_to_upper_case_locale,
    },
    MethodSpec {
        name: "toLowerCase",
        proto: "()Ljava/lang/String;",
        handler: string_to_lower_case,
    },
    MethodSpec {
        name: "toUpperCase",
        proto: "()Ljava/lang/String;",
        handler: string_to_upper_case,
    },
    MethodSpec {
        name: "subSequence",
        proto: "(II)Ljava/lang/CharSequence;",
        handler: string_sub_sequence,
    },
];

const STRING_BUILDER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: sb_init,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/CharSequence;)V",
        handler: sb_init,
    },
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: sb_init,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: sb_init_capacity,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        handler: sb_append,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        handler: sb_append,
    },
    MethodSpec {
        name: "append",
        proto: "(I)Ljava/lang/StringBuilder;",
        handler: sb_append,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;",
        handler: sb_append_char_sequence,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/CharSequence;)Ljava/lang/StringBuilder;",
        handler: sb_append_char_sequence,
    },
    MethodSpec {
        name: "append",
        proto: "(F)Ljava/lang/StringBuilder;",
        handler: sb_append_float,
    },
    // cite: libcore StringBuilder.java#append
    MethodSpec {
        name: "append",
        proto: "(D)Ljava/lang/StringBuilder;",
        handler: sb_append_double,
    },
    MethodSpec {
        name: "append",
        proto: "(J)Ljava/lang/StringBuilder;",
        handler: sb_append_long,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/CharSequence;II)Ljava/lang/StringBuilder;",
        handler: sb_append_char_sequence_range,
    },
    MethodSpec {
        name: "append",
        proto: "(C)Ljava/lang/Appendable;",
        handler: sb_append_char,
    },
    MethodSpec {
        name: "append",
        proto: "(C)Ljava/lang/StringBuilder;",
        handler: sb_append_char,
    },
    MethodSpec {
        name: "append",
        proto: "([CII)Ljava/lang/StringBuilder;",
        handler: sb_append_char_array_range,
    },
    MethodSpec {
        name: "appendCodePoint",
        proto: "(I)Ljava/lang/StringBuilder;",
        handler: sb_append_code_point,
    },
    MethodSpec {
        name: "append",
        proto: "(Z)Ljava/lang/StringBuilder;",
        handler: sb_append_boolean,
    },
    MethodSpec {
        name: "insert",
        proto: "(IC)Ljava/lang/StringBuilder;",
        handler: sb_insert_char,
    },
    MethodSpec {
        name: "reverse",
        proto: "()Ljava/lang/StringBuilder;",
        handler: sb_reverse,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: sb_to_string,
    },
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: sb_length,
    },
    // cite: libcore AbstractStringBuilder.java#setLength
    MethodSpec {
        name: "setLength",
        proto: "(I)V",
        handler: sb_set_length,
    },
];

const STRING_BUFFER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: sb_init,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/CharSequence;)V",
        handler: sb_init,
    },
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: sb_init,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: sb_init_capacity,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/String;)Ljava/lang/StringBuffer;",
        handler: sb_append,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/Object;)Ljava/lang/StringBuffer;",
        handler: sb_append,
    },
    MethodSpec {
        name: "append",
        proto: "(I)Ljava/lang/StringBuffer;",
        handler: sb_append,
    },
    MethodSpec {
        name: "append",
        proto: "(Ljava/lang/CharSequence;)Ljava/lang/StringBuffer;",
        handler: sb_append_char_sequence,
    },
    MethodSpec {
        name: "append",
        proto: "(F)Ljava/lang/StringBuffer;",
        handler: sb_append_float,
    },
    MethodSpec {
        name: "append",
        proto: "(J)Ljava/lang/StringBuffer;",
        handler: sb_append_long,
    },
    MethodSpec {
        name: "append",
        proto: "(C)Ljava/lang/StringBuffer;",
        handler: sb_append_char,
    },
    MethodSpec {
        name: "append",
        proto: "(Z)Ljava/lang/StringBuffer;",
        handler: sb_append_boolean,
    },
    MethodSpec {
        name: "reverse",
        proto: "()Ljava/lang/StringBuffer;",
        handler: sb_reverse,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: sb_to_string,
    },
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: sb_length,
    },
    MethodSpec {
        name: "setLength",
        proto: "(I)V",
        handler: sb_set_length,
    },
];

// cite: libcore AbstractStringBuilder.java#AbstractStringBuilder
// cite: libcore String.java#String
// cite: libcore StringBuilder.java#StringBuilder
// cite: libcore StringBuffer.java#StringBuffer
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/AbstractStringBuilder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Appendable;", "Ljava/lang/CharSequence;"],
        modifiers: ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/String;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/io/Serializable;",
            "Ljava/lang/Comparable;",
            "Ljava/lang/CharSequence;",
        ],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "CASE_INSENSITIVE_ORDER",
            type_descriptor: "Ljava/util/Comparator;",
            value: StaticFieldValue::Dynamic(case_insensitive_order),
        }],
        instance_fields: &[],
        methods: STRING_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Comparator;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/String$CaseInsensitiveComparator;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/Comparator;", "Ljava/io/Serializable;"],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CASE_INSENSITIVE_COMPARATOR_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/StringBuilder;",
        superclass: Some("Ljava/lang/AbstractStringBuilder;"),
        interfaces: &[
            "Ljava/io/Serializable;",
            "Ljava/lang/Comparable;",
            "Ljava/lang/CharSequence;",
        ],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STRING_BUILDER_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/StringBuffer;",
        superclass: Some("Ljava/lang/AbstractStringBuilder;"),
        interfaces: &[
            "Ljava/io/Serializable;",
            "Ljava/lang/Comparable;",
            "Ljava/lang/CharSequence;",
        ],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: STRING_BUFFER_METHODS,
    },
];

fn string_init_char_array_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .initialize_string_from_char_array(invocation)
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn string_init_char_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .initialize_string_from_full_char_array(invocation)
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn string_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_text(&invocation.arguments[0])
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

// cite: libcore String.java#valueOf
fn string_value_of_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 1 {
        return Ok(None);
    }
    let value = call
        .vm()
        .string_value_of_object(&invocation.arguments[0], call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(value),
    ))))
}

// cite: libcore String.java#valueOf
fn string_value_of_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    let text = if *value != 0 { "true" } else { "false" };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(text),
    ))))
}

fn string_value_of_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::string_value_of_char(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_value_of_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::string_value_of_int(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_value_of_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::string_value_of_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_value_of_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::string_value_of_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_format(invocation, call.depth() + 1)?
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_equals(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore String.java#String
fn string_init_byte_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() < 2 {
        return Ok(None);
    }
    let Some(len) = call.vm().array_len(&args[1]) else {
        return Ok(None);
    };
    string_init_from_bytes(call, &args[0], &args[1], 0, len)
}

// cite: libcore String.java#String
fn string_init_byte_array_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() < 4 {
        return Ok(None);
    }
    let DexValue::Int(offset) = args[2] else {
        return Ok(None);
    };
    let DexValue::Int(length) = args[3] else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(offset), usize::try_from(length)) else {
        return Ok(None);
    };
    string_init_from_bytes(call, &args[0], &args[1], offset, length)
}

fn string_init_from_bytes(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(total) = call.vm().array_len(array) else {
        return Ok(None);
    };
    if offset.checked_add(length).is_none_or(|end| end > total) {
        return Ok(None);
    }
    let mut bytes = Vec::with_capacity(length);
    for idx in offset..offset + length {
        match call.vm().array_get(array, idx) {
            Some(DexValue::Int(v)) => bytes.push(v as u8),
            _ => return Ok(None),
        }
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let key = call.value_identity_key(receiver);
    call.text_mut().string_values.insert(key, text);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore String.java#trim
fn string_trim(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    let Some(text) = call.vm().string_text(arg) else {
        return Ok(None);
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut start = 0usize;
    let mut end = units.len();
    while start < end && units[start] <= 0x20 {
        start += 1;
    }
    while start < end && units[end - 1] <= 0x20 {
        end -= 1;
    }
    let trimmed = String::from_utf16_lossy(&units[start..end]);
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(trimmed),
    ))))
}

// cite: libcore String.java#matches
// cite: libcore String.java#replaceAll
fn string_replace_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pattern_arg, replacement_arg]) = call.args() else {
        return Ok(None);
    };
    let (Some(text), Some(pattern), Some(replacement)) = (
        call.vm().string_text(receiver),
        call.vm().string_text(pattern_arg),
        call.vm().string_text(replacement_arg),
    ) else {
        return Ok(None);
    };
    Ok(
        crate::framework::java::text::impls::regex_replace_all(&text, &pattern, &replacement)
            .map(|result| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(result)))),
    )
}

fn string_matches(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pattern_arg]) = call.args() else {
        return Ok(None);
    };
    let (Some(text), Some(pattern)) = (
        call.vm().string_text(receiver),
        call.vm().string_text(pattern_arg),
    ) else {
        return Ok(None);
    };
    let anchored = format!("^(?:{pattern})$");
    let matched = regex::Regex::new(&anchored)
        .map(|re| re.is_match(&text))
        .unwrap_or(false);
    Ok(Some(DexExecutionResult::Int(i32::from(matched))))
}

// cite: libcore String.java#replace
fn string_replace_char_sequence(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, target_arg, repl_arg]) = call.args() else {
        return Ok(None);
    };
    let (Some(text), Some(target), Some(repl)) = (
        call.vm().string_text(receiver),
        call.char_sequence_text(target_arg),
        call.char_sequence_text(repl_arg),
    ) else {
        return Ok(None);
    };
    let replaced = text.replace(&target, &repl);
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(replaced),
    ))))
}

// cite: libcore AbstractStringBuilder.java#setLength
fn sb_set_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(new_len)]) = call.args() else {
        return Ok(None);
    };
    if *new_len < 0 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    }
    let key = call.value_identity_key(receiver);
    let target = *new_len as usize;
    let mut text = call.text_mut();
    let buf = text.string_builder_values.entry(key).or_default();
    let mut units: Vec<u16> = buf.encode_utf16().collect();
    units.resize(target, 0);
    *buf = String::from_utf16_lossy(&units);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore String.java#join
fn string_join_iterable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let delimiter = call.char_sequence_text(&args[0]).unwrap_or_default();
    let key = call.value_identity_key(&args[1]);
    let items = call
        .collections()
        .list_entries
        .get(&key)
        .cloned()
        .unwrap_or_default();
    let parts: Vec<String> = items
        .iter()
        .map(|item| match item {
            DexValue::Null => "null".to_owned(),
            other => call.char_sequence_text(other).unwrap_or_default(),
        })
        .collect();
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(parts.join(&delimiter)),
    ))))
}

// cite: libcore String.java#getBytes
fn string_get_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(text)) = call.arg(0) else {
        return Ok(None);
    };
    let elements = text
        .as_bytes()
        .iter()
        .map(|&byte| DexValue::Int(i32::from(byte as i8)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[B", elements),
    )))
}

fn string_content_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore String.java#contentEquals
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(this) = call.vm().char_sequence_full_text(&invocation.arguments[0]) else {
        return Ok(None);
    };
    let Some(other) = call.vm().char_sequence_full_text(&invocation.arguments[1]) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    Ok(Some(DexExecutionResult::Int(i32::from(this == other))))
}

fn string_region_matches(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore String.java#regionMatches
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let (ignore_case, arguments) = match invocation.arguments.as_slice() {
        [receiver, rest @ ..] if rest.len() == 4 => (false, (receiver, rest)),
        [receiver, DexValue::Int(flag), rest @ ..] if rest.len() == 4 => {
            (*flag != 0, (receiver, rest))
        }
        _ => return Ok(None),
    };
    let (receiver, [offset, other, other_offset, length]) = arguments else {
        return Ok(None);
    };
    let (DexValue::Int(this_offset), DexValue::Int(other_offset), DexValue::Int(length)) =
        (offset, other_offset, length)
    else {
        return Ok(None);
    };
    let (Some(this), Some(other)) = (
        call.vm().string_text(receiver),
        call.vm().string_text(other),
    ) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(region_matches(
        &this,
        ignore_case,
        *this_offset,
        &other,
        *other_offset,
        *length,
    )))))
}

fn region_matches(
    this: &str,
    ignore_case: bool,
    this_offset: i32,
    other: &str,
    other_offset: i32,
    length: i32,
) -> bool {
    let this_units: Vec<u16> = this.encode_utf16().collect();
    let other_units: Vec<u16> = other.encode_utf16().collect();
    let this_offset = i64::from(this_offset);
    let other_offset = i64::from(other_offset);
    let length = i64::from(length);
    if this_offset < 0
        || other_offset < 0
        || this_offset > this_units.len() as i64 - length
        || other_offset > other_units.len() as i64 - length
    {
        return false;
    }
    if length <= 0 {
        return true;
    }
    let this_start = this_offset as usize;
    let other_start = other_offset as usize;
    let length = length as usize;
    let this_region = &this_units[this_start..this_start + length];
    let other_region = &other_units[other_start..other_start + length];
    if !ignore_case {
        return this_region == other_region;
    }
    this_region
        .iter()
        .zip(other_region)
        .all(|(&left, &right)| units_equal_ignoring_case(left, right))
}

// cite: libcore String.java#regionMatches
// cite: libcore Character.java#toUpperCase, toLowerCase
fn units_equal_ignoring_case(left: u16, right: u16) -> bool {
    if left == right {
        return true;
    }
    let upper_left = character::simple_upper_case(i32::from(left));
    let upper_right = character::simple_upper_case(i32::from(right));
    upper_left == upper_right
        || character::simple_lower_case(upper_left) == character::simple_lower_case(upper_right)
}

fn string_equals_ignore_case(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_equals_ignore_case(invocation)
        .map(DexExecutionResult::Int))
}

fn string_contains(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_contains(invocation)
        .map(DexExecutionResult::Int))
}

const CASE_INSENSITIVE_COMPARATOR_METHODS: &[MethodSpec] = &[MethodSpec {
    name: "compare",
    proto: "(Ljava/lang/Object;Ljava/lang/Object;)I",
    handler: case_insensitive_compare,
}];

// cite: libcore String.java#CASE_INSENSITIVE_ORDER
fn case_insensitive_order(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/String$CaseInsensitiveComparator;:CASE_INSENSITIVE_ORDER",
    )))
}

// cite: libcore String.java#CaseInsensitiveComparator, compare
fn case_insensitive_compare(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 3 {
        return Ok(None);
    }
    Ok(call
        .vm()
        .compare_ignore_case(&invocation.arguments[1], &invocation.arguments[2])
        .map(DexExecutionResult::Int))
}

fn string_compare_to_ignore_case(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_compare_to_ignore_case(invocation)
        .map(DexExecutionResult::Int))
}

fn string_starts_with(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_starts_with(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore String.java#startsWith
fn string_starts_with_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::String(text), DexValue::String(prefix), DexValue::Int(offset)]) =
        call.args()
    else {
        return Ok(None);
    };
    let text: Vec<u16> = text.encode_utf16().collect();
    let prefix: Vec<u16> = prefix.encode_utf16().collect();
    let starts = usize::try_from(*offset)
        .ok()
        .and_then(|offset| text.get(offset..))
        .is_some_and(|rest| rest.starts_with(&prefix));
    Ok(Some(DexExecutionResult::Int(i32::from(starts))))
}

fn string_ends_with(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_ends_with(invocation)
        .map(DexExecutionResult::Int))
}

fn string_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_length(invocation)
        .map(DexExecutionResult::Int))
}

fn string_get_chars(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore String.java#getChars
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().string_get_chars(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn string_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_hash_code(invocation)
        .map(DexExecutionResult::Int))
}

fn string_char_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_char_at(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore String.java#codePointAt
fn string_code_point_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .character_code_point_at_char_sequence(invocation)
        .map(DexExecutionResult::Int))
}

fn string_code_point_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(value), Some(DexValue::Int(begin)), Some(DexValue::Int(end))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let (Ok(begin), Ok(end)) = (usize::try_from(*begin), usize::try_from(*end)) else {
        return Ok(None);
    };
    let Some(text) = call.vm().string_text(value) else {
        return Ok(None);
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    Ok(units.get(begin..end).map(|range| {
        DexExecutionResult::Int(char::decode_utf16(range.iter().copied()).count() as i32)
    }))
}

fn string_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_is_empty(invocation)
        .map(DexExecutionResult::Int))
}

fn string_substring(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_substring(invocation)
        .map(DexExecutionResult::Value))
}

fn string_substring_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_substring_range(invocation)
        .map(DexExecutionResult::Value))
}

fn string_index_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_index_of(invocation)
        .map(DexExecutionResult::Int))
}

fn string_index_of_code_point(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_index_of_code_point(invocation)
        .map(DexExecutionResult::Int))
}

fn string_last_index_of_code_point(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_last_index_of_code_point(invocation)
        .map(DexExecutionResult::Int))
}

fn string_last_index_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_last_index_of(invocation)
        .map(DexExecutionResult::Int))
}

fn string_split(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_split(invocation)
        .map(DexExecutionResult::Value))
}

fn string_replace_chars(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_replace_chars(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_concat(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_concat(invocation)
        .map(DexExecutionResult::Value))
}

fn string_to_lower_case_locale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_to_lower_case_locale(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_to_upper_case_locale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_to_upper_case_locale(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn string_to_lower_case(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore String.java#toLowerCase
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_text(&invocation.arguments[0])
        .map(|value| {
            DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value.to_lowercase())))
        }))
}

fn string_to_upper_case(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore String.java#toUpperCase
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_text(&invocation.arguments[0])
        .map(|value| {
            DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value.to_uppercase())))
        }))
}

fn string_sub_sequence(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .char_sequence_sub_sequence(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_string_builder(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn sb_init_capacity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if java_text::string_builder_capacity_constructor(invocation).is_none() {
        return Ok(None);
    }
    if call.vm().initialize_string_builder(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn sb_append(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder(invocation)
        .map(DexExecutionResult::Value))
}

pub(super) fn sb_append_char_sequence(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_char_sequence(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_append_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_float(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore AbstractStringBuilder.java#append
fn sb_append_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_double(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_append_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractStringBuilder.java#append
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_long(invocation)
        .map(DexExecutionResult::Value))
}

pub(super) fn sb_append_char_sequence_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_char_sequence_range(invocation)
        .map(DexExecutionResult::Value))
}

pub(super) fn sb_append_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_char(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_append_char_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractStringBuilder.java#append
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_char_array_range(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_append_code_point(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_code_point(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_append_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .append_string_builder_boolean(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_insert_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .insert_string_builder_char(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_reverse(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .reverse_string_builder(invocation)
        .map(DexExecutionResult::Value))
}

fn sb_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_builder_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn sb_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_builder_length(invocation)
        .map(DexExecutionResult::Int))
}
