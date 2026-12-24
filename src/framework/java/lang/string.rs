use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::utf16_string_slice;
use crate::framework::java::lang::character;
use crate::framework::java::lang::floating_decimal::{java_double_to_string, java_float_to_string};
use crate::framework::java::lang::primitives_impl as java_primitives;
use crate::framework::java::net::errors::throw;
use crate::framework::java::nio::charset_coding;
use crate::framework::java::text::impls::{
    self as java_text, cached_regex, regex_replace_all, translate_java_regex_quoting,
};
use crate::framework::java::util::regex::refused_pattern;
use crate::framework::java_calls::export;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind,
    HandlerResult, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL,
    ACC_PUBLIC,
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
        handler: character::code_point_at,
    },
    // cite: libcore String.java#codePointCount
    MethodSpec {
        name: "codePointCount",
        proto: "(II)I",
        handler: character::code_point_count,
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
    // cite: libcore String.java#String, compareTo, copyValueOf, formatted, getBytes, intern, repeat, startsWith, toCharArray, valueOf
    MethodSpec {
        name: "<init>",
        proto: "([BIII)V",
        handler: string_init_high_byte,
    },
    MethodSpec {
        name: "compareTo",
        proto: "(Ljava/lang/String;)I",
        handler: string_compare_to,
    },
    MethodSpec {
        name: "copyValueOf",
        proto: "([CII)Ljava/lang/String;",
        handler: string_copy_value_of,
    },
    MethodSpec {
        name: "formatted",
        proto: "([Ljava/lang/Object;)Ljava/lang/String;",
        handler: string_format,
    },
    MethodSpec {
        name: "getBytes",
        proto: "(II[BI)V",
        handler: string_get_low_bytes,
    },
    MethodSpec {
        name: "intern",
        proto: "()Ljava/lang/String;",
        handler: string_to_string,
    },
    MethodSpec {
        name: "repeat",
        proto: "(I)Ljava/lang/String;",
        handler: string_repeat,
    },
    MethodSpec {
        name: "startsWith",
        proto: "(Ljava/lang/String;I)Z",
        handler: string_starts_with_offset,
    },
    MethodSpec {
        name: "toCharArray",
        proto: "()[C",
        handler: string_to_char_array,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(F)Ljava/lang/String;",
        handler: string_value_of_float,
    },
    // cite: libcore String.java#codePointBefore, offsetByCodePoints, chars, codePoints, lines, strip, stripLeading, stripTrailing, isBlank, replaceFirst, join
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: string_init_copy,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/StringBuilder;)V",
        handler: string_init_copy,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/StringBuffer;)V",
        handler: string_init_copy,
    },
    MethodSpec {
        name: "<init>",
        proto: "([III)V",
        handler: string_init_code_points,
    },
    MethodSpec {
        name: "codePointBefore",
        proto: "(I)I",
        handler: character::code_point_before,
    },
    MethodSpec {
        name: "offsetByCodePoints",
        proto: "(II)I",
        handler: character::offset_by_code_points,
    },
    MethodSpec {
        name: "chars",
        proto: "()Ljava/util/stream/IntStream;",
        handler: char_stream,
    },
    MethodSpec {
        name: "codePoints",
        proto: "()Ljava/util/stream/IntStream;",
        handler: code_point_stream,
    },
    MethodSpec {
        name: "lines",
        proto: "()Ljava/util/stream/Stream;",
        handler: string_lines,
    },
    MethodSpec {
        name: "strip",
        proto: "()Ljava/lang/String;",
        handler: |call| {
            Ok(stripped(call, |text, is_blank| {
                text.trim_matches(is_blank).to_owned()
            })
            .map(string_result))
        },
    },
    MethodSpec {
        name: "stripLeading",
        proto: "()Ljava/lang/String;",
        handler: |call| {
            Ok(stripped(call, |text, is_blank| {
                text.trim_start_matches(is_blank).to_owned()
            })
            .map(string_result))
        },
    },
    MethodSpec {
        name: "stripTrailing",
        proto: "()Ljava/lang/String;",
        handler: |call| {
            Ok(stripped(call, |text, is_blank| {
                text.trim_end_matches(is_blank).to_owned()
            })
            .map(string_result))
        },
    },
    MethodSpec {
        name: "isBlank",
        proto: "()Z",
        handler: string_is_blank,
    },
    MethodSpec {
        name: "replaceFirst",
        proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        handler: string_replace_first,
    },
    MethodSpec {
        name: "join",
        proto: "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;",
        handler: string_join_array,
    },
    MethodSpec {
        name: "valueOf",
        proto: "([C)Ljava/lang/String;",
        handler: string_value_of_chars,
    },
    MethodSpec {
        name: "valueOf",
        proto: "([CII)Ljava/lang/String;",
        handler: string_copy_value_of,
    },
    MethodSpec {
        name: "copyValueOf",
        proto: "([C)Ljava/lang/String;",
        handler: string_value_of_chars,
    },
    MethodSpec {
        name: "compareTo",
        proto: "(Ljava/lang/Object;)I",
        handler: string_compare_to,
    },
];

// cite: libcore AbstractStringBuilder.java#append, appendCodePoint, delete, deleteCharAt, replace, insert, indexOf, lastIndexOf, reverse, length, capacity, ensureCapacity, trimToSize, setLength, charAt, codePointAt, codePointBefore, codePointCount, offsetByCodePoints, getChars, setCharAt, subSequence, substring, chars, codePoints
macro_rules! builder_methods {
    ($class:literal) => {
        methods![
            "<init>" "()V" => sb_init,
            "<init>" "(I)V" => sb_init_capacity,
            "<init>" "(Ljava/lang/String;)V" => sb_init,
            "<init>" "(Ljava/lang/CharSequence;)V" => sb_init,
            "append" concat!("(Ljava/lang/Object;)", $class) => sb_append,
            "append" concat!("(Ljava/lang/String;)", $class) => sb_append,
            "append" concat!("(Ljava/lang/StringBuffer;)", $class) => sb_append_char_sequence,
            "append" concat!("(Ljava/lang/CharSequence;)", $class) => sb_append_char_sequence,
            "append" concat!("(Ljava/lang/CharSequence;II)", $class) => sb_append_char_sequence_range,
            "append" concat!("([C)", $class) => sb_append_char_array,
            "append" concat!("([CII)", $class) => sb_append_char_array_range,
            "append" concat!("(Z)", $class) => sb_append_boolean,
            "append" concat!("(C)", $class) => sb_append_char,
            "append" concat!("(I)", $class) => sb_append,
            "append" concat!("(J)", $class) => sb_append_long,
            "append" concat!("(F)", $class) => sb_append_float,
            "append" concat!("(D)", $class) => sb_append_double,
            "append" "(C)Ljava/lang/Appendable;" => sb_append_char,
            "append" "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;" => sb_append_char_sequence,
            "append" "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;" => sb_append_char_sequence_range,
            "appendCodePoint" concat!("(I)", $class) => sb_append_code_point,
            "insert" concat!("(ILjava/lang/Object;)", $class) => sb_insert_object,
            "insert" concat!("(ILjava/lang/String;)", $class) => sb_insert_object,
            "insert" concat!("(ILjava/lang/CharSequence;)", $class) => sb_insert_object,
            "insert" concat!("(ILjava/lang/CharSequence;II)", $class) => sb_insert_range,
            "insert" concat!("(I[C)", $class) => sb_insert_chars,
            "insert" concat!("(I[CII)", $class) => sb_insert_chars,
            "insert" concat!("(IZ)", $class) => sb_insert_boolean,
            "insert" concat!("(IC)", $class) => sb_insert_char,
            "insert" concat!("(II)", $class) => sb_insert_int,
            "insert" concat!("(IJ)", $class) => sb_insert_long,
            "insert" concat!("(IF)", $class) => sb_insert_float,
            "insert" concat!("(ID)", $class) => sb_insert_double,
            "delete" concat!("(II)", $class) => sb_delete,
            "deleteCharAt" concat!("(I)", $class) => sb_delete_char_at,
            "replace" concat!("(IILjava/lang/String;)", $class) => sb_replace,
            "reverse" concat!("()", $class) => sb_reverse,
            "indexOf" "(Ljava/lang/String;)I" => sb_index_of,
            "indexOf" "(Ljava/lang/String;I)I" => sb_index_of,
            "lastIndexOf" "(Ljava/lang/String;)I" => sb_last_index_of,
            "lastIndexOf" "(Ljava/lang/String;I)I" => sb_last_index_of,
            "toString" "()Ljava/lang/String;" => sb_to_string,
            "length" "()I" => sb_length,
            "capacity" "()I" => sb_length,
            "ensureCapacity" "(I)V" => |_| Ok(Some(DexExecutionResult::Void)),
            "trimToSize" "()V" => |_| Ok(Some(DexExecutionResult::Void)),
            "setLength" "(I)V" => sb_set_length,
            "charAt" "(I)C" => super::object::char_sequence_char_at,
            "setCharAt" "(IC)V" => sb_set_char_at,
            "codePointAt" "(I)I" => character::code_point_at,
            "codePointBefore" "(I)I" => character::code_point_before,
            "codePointCount" "(II)I" => character::code_point_count,
            "offsetByCodePoints" "(II)I" => character::offset_by_code_points,
            "getChars" "(II[CI)V" => string_get_chars,
            "subSequence" "(II)Ljava/lang/CharSequence;" => sb_substring,
            "substring" "(II)Ljava/lang/String;" => sb_substring,
            "substring" "(I)Ljava/lang/String;" => sb_substring,
            "chars" "()Ljava/util/stream/IntStream;" => char_stream,
            "codePoints" "()Ljava/util/stream/IntStream;" => code_point_stream,
            "compareTo" concat!("(", $class, ")I") => sb_compare_to,
            "compareTo" "(Ljava/lang/Object;)I" => sb_compare_to,
        ]
    };
}

const STRING_BUILDER_METHODS: &[MethodSpec] = builder_methods!("Ljava/lang/StringBuilder;");
const STRING_BUFFER_METHODS: &[MethodSpec] = builder_methods!("Ljava/lang/StringBuffer;");

// cite: libcore AbstractStringBuilder.java#AbstractStringBuilder
// cite: libcore String.java#String, StringFactory
// cite: libcore StringBuilder.java#StringBuilder
// cite: libcore StringBuffer.java#StringBuffer
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/StringFactory;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "newStringFromBytes",
            proto: "([BLjava/nio/charset/Charset;)Ljava/lang/String;",
            handler: string_factory_new_string_from_bytes,
        }],
    },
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
    Ok(constructed_string(call))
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
    Ok(constructed_string(call))
}

// cite: art well_known_classes.cc#StringInitToStringFactory
fn constructed_string(call: &FrameworkCall<'_>) -> Option<DexExecutionResult> {
    let text = call.vm().string_text(call.arg(0)?)?;
    Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(text),
    )))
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
    let (locale, format, arguments) = match call.args() {
        Some([format, arguments]) => (None, format, arguments),
        Some([locale, format, arguments]) => (Some(locale), format, arguments),
        _ => return Ok(None),
    };
    let formatted = call
        .vm()
        .format_java_string(locale, format, arguments, call.depth())?;
    Ok(Some(
        formatted.map_or_else(|thrown| thrown, DexExecutionResult::Value),
    ))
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
    string_init_from_bytes(call, &args[0], &args[1], 0, len, args.get(2))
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
    string_init_from_bytes(call, &args[0], &args[1], offset, length, args.get(4))
}

fn string_result(text: impl Into<std::rc::Rc<str>>) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::String(text.into()))
}

fn string_index_error(call: &FrameworkCall<'_>, message: &str) -> DexExecutionResult {
    throw(call, "Ljava/lang/StringIndexOutOfBoundsException;", message)
}

fn null_pointer_error(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/NullPointerException;"))
}

fn byte_array_range(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    range: std::ops::Range<usize>,
) -> Option<Vec<u8>> {
    call.vm()
        .array_to_vec(array)?
        .get(range)?
        .iter()
        .map(|value| match value {
            DexValue::Int(value) => Some(*value as u8),
            _ => None,
        })
        .collect()
}

fn charset_argument_name(call: &FrameworkCall<'_>, charset: Option<&DexValue>) -> Option<String> {
    match charset {
        None => Some("UTF-8".to_owned()),
        Some(DexValue::Reference(reference)) => charset_coding::charset_reference_name(reference),
        Some(name) => call.vm().string_text(name),
    }
}

// cite: libcore String.java#String, StringFactory
fn string_factory_new_string_from_bytes(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([array, charset]) = call.args() else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(array) else {
        return Ok(Some(null_pointer_error(call)));
    };
    Ok(byte_array_range(call, array, 0..length)
        .zip(charset_argument_name(call, Some(charset)))
        .and_then(|(bytes, charset)| charset_coding::decode_text(&charset, &bytes))
        .map(string_result))
}

// cite: libcore String.java#String, StringFactory
fn string_init_high_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array, DexValue::Int(high), DexValue::Int(offset), DexValue::Int(count)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(array) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let range = usize::try_from(*offset)
        .ok()
        .zip(usize::try_from(*count).ok())
        .map(|(offset, count)| offset..offset + count)
        .filter(|range| range.end <= length);
    let Some(range) = range else {
        return Ok(Some(string_index_error(
            call,
            &format!("length={length}; regionStart={offset}; regionLength={count}"),
        )));
    };
    let Some(bytes) = byte_array_range(call, array, range) else {
        return Ok(None);
    };
    let units: Vec<u16> = bytes
        .into_iter()
        .map(|byte| ((*high as u16) << 8) | u16::from(byte))
        .collect();
    let Ok(text) = String::from_utf16(&units) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.text_mut().string_values.insert(key, text);
    Ok(constructed_string(call))
}

// cite: libcore String.java#compareTo
fn string_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    let (Some(text), Some(other)) = (
        call.vm().string_text(receiver),
        call.vm().string_text(other),
    ) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let first_difference = text
        .encode_utf16()
        .zip(other.encode_utf16())
        .find(|(left, right)| left != right);
    let result = match first_difference {
        Some((left, right)) => i32::from(left) - i32::from(right),
        None => text.encode_utf16().count() as i32 - other.encode_utf16().count() as i32,
    };
    Ok(Some(DexExecutionResult::Int(result)))
}

// cite: libcore String.java#copyValueOf
fn string_copy_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(count)]) = call.args() else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(array) else {
        return Ok(Some(null_pointer_error(call)));
    };
    if *offset < 0 || *count < 0 || i64::from(*offset) + i64::from(*count) > length as i64 {
        return Ok(Some(string_index_error(
            call,
            &format!("length={length}; regionStart={offset}; regionLength={count}"),
        )));
    }
    Ok(call
        .vm()
        .char_array_string(array, DexValue::Int(*offset), DexValue::Int(*count))
        .map(string_result))
}

// cite: libcore String.java#getBytes, checkBoundsBeginEnd, checkBoundsOffCount
fn string_get_low_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [receiver, DexValue::Int(begin), DexValue::Int(end), target, DexValue::Int(target_begin)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let Some(text) = call.vm().string_text(receiver) else {
        return Ok(None);
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    if *begin < 0 || begin > end || *end as usize > units.len() {
        return Ok(Some(string_index_error(
            call,
            &format!("begin {begin}, end {end}, length {}", units.len()),
        )));
    }
    let Some(length) = call.vm().array_len(target) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let count = end - begin;
    if *target_begin < 0 || i64::from(*target_begin) + i64::from(count) > length as i64 {
        return Ok(Some(string_index_error(
            call,
            &format!("offset {target_begin}, count {count}, length {length}"),
        )));
    }
    for (index, unit) in units[*begin as usize..*end as usize].iter().enumerate() {
        call.vm().array_set(
            target,
            *target_begin as usize + index,
            DexValue::Int(i32::from(*unit as i8)),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore String.java#repeat
fn string_repeat(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(count)]) = call.args() else {
        return Ok(None);
    };
    let Some(text) = call.vm().string_text(receiver) else {
        return Ok(None);
    };
    let Ok(times) = usize::try_from(*count) else {
        return Ok(Some(throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            &format!("count is negative: {count}"),
        )));
    };
    let length = text.encode_utf16().count();
    if length * times > i32::MAX as usize {
        return Ok(Some(throw(
            call,
            "Ljava/lang/OutOfMemoryError;",
            &format!(
                "Repeating {length} bytes String {count} times will produce a String exceeding maximum size."
            ),
        )));
    }
    Ok(Some(string_result(text.repeat(times))))
}

// cite: libcore String.java#startsWith
fn string_starts_with_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, prefix, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let (Some(text), Some(prefix)) = (
        call.vm().string_text(receiver),
        call.vm().string_text(prefix),
    ) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let length = prefix.encode_utf16().count() as i32;
    let matches = region_matches(&text, false, *offset, &prefix, 0, length);
    Ok(Some(DexExecutionResult::Int(i32::from(matches))))
}

// cite: libcore String.java#toCharArray
fn string_to_char_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(text) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    let units = text
        .encode_utf16()
        .map(|unit| DexValue::Int(i32::from(unit)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[C", units),
    )))
}

// cite: libcore String.java#valueOf
pub(super) fn string_value_of_float(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(java_primitives::read_float_argument)
        .map(|value| string_result(java_float_to_string(value))))
}

fn string_init_from_bytes(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    array: &DexValue,
    offset: usize,
    length: usize,
    charset: Option<&DexValue>,
) -> Result<Option<DexExecutionResult>> {
    let Some(text) = byte_array_range(call, array, offset..offset + length)
        .zip(charset_argument_name(call, charset))
        .and_then(|(bytes, charset)| charset_coding::decode_text(&charset, &bytes))
    else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.text_mut().string_values.insert(key, text);
    Ok(constructed_string(call))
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
    match regex_replace_all(&text, &pattern, &replacement) {
        Some(result) => Ok(Some(string_result(result))),
        None => refused_pattern(call, pattern_arg, 0),
    }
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
    let translated = translate_java_regex_quoting(&pattern);
    let whole =
        cached_regex(&translated).and_then(|_| cached_regex(&format!("\\A(?:{translated})\\z")));
    match whole {
        Some(regex) => Ok(regex
            .is_match(&text)
            .ok()
            .map(|matched| DexExecutionResult::Int(i32::from(matched)))),
        None => refused_pattern(call, pattern_arg, 0),
    }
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
    if matches!(args[1], DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let depth = call.depth();
    let vm = call.vm();
    let iterator = export!(vm.try_java_method(
        &args[1],
        "iterator",
        &[],
        "Ljava/util/Iterator;",
        &[],
        depth
    ));
    let mut items = Vec::new();
    loop {
        let has_next = export!(vm.try_java_method(&iterator, "hasNext", &[], "Z", &[], depth));
        if !matches!(has_next, DexValue::Int(value) if value != 0) {
            break;
        }
        items.push(export!(vm.try_java_method(
            &iterator,
            "next",
            &[],
            "Ljava/lang/Object;",
            &[],
            depth
        )));
    }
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
    let Some([receiver, charset @ ..]) = call.args() else {
        return Ok(None);
    };
    let Some(bytes) = call
        .vm()
        .string_text(receiver)
        .zip(charset_argument_name(call, charset.first()))
        .and_then(|(text, charset)| charset_coding::encode_text(&charset, &text))
    else {
        return Ok(None);
    };
    let elements = bytes
        .into_iter()
        .map(|byte| DexValue::Int(i32::from(byte as i8)))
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
    let (Some(invocation), Some(pattern)) = (call.invocation(), call.arg(1)) else {
        return Ok(None);
    };
    match call.vm().string_split(invocation) {
        Some(parts) => Ok(Some(DexExecutionResult::Value(parts))),
        None => refused_pattern(call, pattern, 0),
    }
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
    let Some([receiver, low, high]) = call.args() else {
        return Ok(None);
    };
    Ok(java_primitives::read_wide_double(low, high)
        .and_then(|value| {
            call.vm()
                .append_string_builder_text(receiver.clone(), &java_double_to_string(value))
        })
        .map(DexExecutionResult::Value))
}

fn edit_string_builder(
    call: &FrameworkCall<'_>,
    builder: &DexValue,
    edit: impl FnOnce(&mut Vec<u16>) -> std::result::Result<(), String>,
) -> std::result::Result<Option<DexValue>, DexExecutionResult> {
    let mut state = call.text_mut();
    let text = state.string_builder_values.entry_or_default_value(builder);
    let mut units: Vec<u16> = text.encode_utf16().collect();
    if let Err(message) = edit(&mut units) {
        drop(state);
        return Err(string_index_error(call, &message));
    }
    let Ok(edited) = String::from_utf16(&units) else {
        return Ok(None);
    };
    *text = edited;
    Ok(Some(builder.clone()))
}

// cite: libcore String.java#checkIndex
fn check_index(index: i32, length: usize) -> std::result::Result<usize, String> {
    usize::try_from(index)
        .ok()
        .filter(|index| *index < length)
        .ok_or_else(|| format!("index {index},length {length}"))
}

fn builder_result(
    edited: std::result::Result<Option<DexValue>, DexExecutionResult>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match edited {
        Ok(builder) => builder.map(DexExecutionResult::Value),
        Err(thrown) => Some(thrown),
    })
}

// cite: libcore AbstractStringBuilder.java#deleteCharAt
fn sb_delete_char_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    builder_result(edit_string_builder(call, receiver, |units| {
        units.remove(check_index(*index, units.len())?);
        Ok(())
    }))
}

// cite: libcore AbstractStringBuilder.java#insert
// cite: libcore String.java#checkOffset
fn insert_units(
    call: &FrameworkCall<'_>,
    inserted: impl IntoIterator<Item = u16>,
) -> HandlerResult {
    let (Some(receiver), Some(DexValue::Int(offset))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    builder_result(edit_string_builder(call, receiver, |units| {
        let length = units.len();
        let index = usize::try_from(*offset)
            .ok()
            .filter(|index| *index <= length)
            .ok_or_else(|| format!("offset {offset},length {length}"))?;
        units.splice(index..index, inserted);
        Ok(())
    }))
}

fn sb_insert_object(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(value) = call.arg(2) else {
        return Ok(None);
    };
    let text = call.vm().string_value_of_object(value, call.depth() + 1)?;
    insert_units(call, text.encode_utf16())
}

fn sb_insert_range(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, _, value, DexValue::Int(start), DexValue::Int(end)]) = call.args() else {
        return Ok(None);
    };
    let text = call.vm().string_value_of_object(value, call.depth() + 1)?;
    match utf16_string_slice(&text, *start, *end) {
        Some(text) => insert_units(call, text.encode_utf16()),
        None => Ok(Some(throw(
            call,
            "Ljava/lang/IndexOutOfBoundsException;",
            &format!(
                "start {start}, end {end}, length {}",
                text.encode_utf16().count()
            ),
        ))),
    }
}

fn sb_insert_chars(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, _, array, range @ ..]) = call.args() else {
        return Ok(None);
    };
    let (offset, count) = match range {
        [offset, count] => (offset.clone(), count.clone()),
        _ => {
            let length = call.vm().array_length(array).unwrap_or_default();
            (DexValue::Int(0), DexValue::Int(length))
        }
    };
    match call.vm().char_array_string(array, offset, count) {
        Some(text) => insert_units(call, text.encode_utf16()),
        None => Ok(None),
    }
}

fn sb_insert_boolean(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(2) {
        Some(DexValue::Int(0)) => insert_units(call, "false".encode_utf16()),
        Some(DexValue::Int(_)) => insert_units(call, "true".encode_utf16()),
        _ => Ok(None),
    }
}

fn sb_insert_char(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(2) {
        Some(DexValue::Int(unit)) => insert_units(call, [*unit as u16]),
        _ => Ok(None),
    }
}

fn sb_insert_int(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(2) {
        Some(DexValue::Int(value)) => insert_units(call, value.to_string().encode_utf16()),
        _ => Ok(None),
    }
}

fn sb_insert_long(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(2) {
        Some(DexValue::Long(value)) => insert_units(call, value.to_string().encode_utf16()),
        _ => Ok(None),
    }
}

fn sb_insert_float(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(2).and_then(java_primitives::read_float_argument) {
        Some(value) => insert_units(call, java_float_to_string(value).encode_utf16()),
        None => Ok(None),
    }
}

fn sb_insert_double(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(2) {
        Some(DexValue::Long(bits)) => {
            let text = java_double_to_string(f64::from_bits(*bits as u64));
            insert_units(call, text.encode_utf16())
        }
        _ => Ok(None),
    }
}

// cite: libcore AbstractStringBuilder.java#delete, checkRangeSIOOBE
fn sb_delete(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([receiver, DexValue::Int(start), DexValue::Int(end)]) = call.args() else {
        return Ok(None);
    };
    builder_result(edit_string_builder(call, receiver, |units| {
        let length = units.len();
        let end = (*end).min(length as i32);
        if *start < 0 || *start > end {
            return Err(format!("start {start}, end {end}, length {length}"));
        }
        units.drain(*start as usize..end as usize);
        Ok(())
    }))
}

// cite: libcore String.java#indexOf, lastIndexOf
fn builder_and_needle(call: &FrameworkCall<'_>) -> Option<(Vec<u16>, Vec<u16>)> {
    let units = |index| {
        let text = call.char_sequence_text(call.arg(index)?)?;
        Some(text.encode_utf16().collect::<Vec<u16>>())
    };
    units(0).zip(units(1))
}

fn sb_index_of(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some((units, needle)) = builder_and_needle(call) else {
        return Ok(None);
    };
    let from = match call.arg(2) {
        Some(DexValue::Int(from)) => (*from).max(0) as usize,
        _ => 0,
    };
    let last = units.len().checked_sub(needle.len());
    let found = last.and_then(|last| {
        let from = from.min(units.len());
        (from..=last).find(|&start| units[start..].starts_with(&needle))
    });
    Ok(Some(DexExecutionResult::Int(
        found.map_or(-1, |start| start as i32),
    )))
}

fn sb_last_index_of(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some((units, needle)) = builder_and_needle(call) else {
        return Ok(None);
    };
    let from = match call.arg(2) {
        Some(DexValue::Int(from)) => usize::try_from(*from).ok(),
        _ => Some(units.len()),
    };
    let last = units.len().checked_sub(needle.len());
    let found = from.zip(last).and_then(|(from, last)| {
        (0..=from.min(last))
            .rev()
            .find(|&start| units[start..].starts_with(&needle))
    });
    Ok(Some(DexExecutionResult::Int(
        found.map_or(-1, |start| start as i32),
    )))
}

fn sb_compare_to(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some((left, right)) = builder_and_needle(call) else {
        return Ok(None);
    };
    let difference = left.iter().zip(&right).find(|(left, right)| left != right);
    Ok(Some(DexExecutionResult::Int(match difference {
        Some((left, right)) => i32::from(*left) - i32::from(*right),
        None => left.len() as i32 - right.len() as i32,
    })))
}

// cite: libcore String.java#chars, codePoints
fn int_stream(call: &FrameworkCall<'_>, values: Vec<DexValue>) -> HandlerResult {
    const INT_STREAM: &str = "Ljava/util/stream/IntStream;";
    let values = [call.alloc_filled_array("[I", values)];
    let (vm, depth) = (call.vm(), call.depth());
    vm.call_java_static(INT_STREAM, "of", &["[I"], INT_STREAM, &values, depth)
        .map(|stream| Some(DexExecutionResult::Value(stream)))
}

fn char_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(text) = call.arg(0).and_then(|text| call.char_sequence_text(text)) else {
        return Ok(None);
    };
    let units = text.encode_utf16().map(|unit| DexValue::Int(unit.into()));
    int_stream(call, units.collect())
}

fn code_point_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(text) = call.arg(0).and_then(|text| call.char_sequence_text(text)) else {
        return Ok(None);
    };
    let points = text
        .chars()
        .map(|character| DexValue::Int(character as i32));
    int_stream(call, points.collect())
}

// cite: libcore String.java#lines
fn string_lines(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const STREAM: &str = "Ljava/util/stream/Stream;";
    let Some(text) = call.arg(0).and_then(|text| call.vm().string_text(text)) else {
        return Ok(None);
    };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines = text.lines().map(|line| DexValue::String(line.into()));
    let lines = [call.alloc_filled_array("[Ljava/lang/String;", lines.collect())];
    let (vm, depth) = (call.vm(), call.depth());
    let types = ["[Ljava/lang/Object;"];
    vm.call_java_static(
        "Ljava/util/Arrays;",
        "stream",
        &types,
        STREAM,
        &lines,
        depth,
    )
    .map(|stream| Some(DexExecutionResult::Value(stream)))
}

// cite: libcore String.java#strip, stripLeading, stripTrailing, isBlank
fn stripped(
    call: &FrameworkCall<'_>,
    strip: impl Fn(&str, fn(char) -> bool) -> String,
) -> Option<String> {
    let text = call.vm().string_text(call.arg(0)?)?;
    Some(strip(&text, |character| {
        character::is_whitespace(character as i32)
    }))
}

fn string_is_blank(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let rest = stripped(call, |text, is_blank| {
        text.trim_start_matches(is_blank).to_owned()
    });
    Ok(rest.map(|rest| DexExecutionResult::Int(rest.is_empty().into())))
}

// cite: libcore String.java#join
fn string_join_array(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([delimiter, items]) = call.args() else {
        return Ok(None);
    };
    let (Some(delimiter), Some(items)) = (
        call.char_sequence_text(delimiter),
        call.vm().array_to_vec(items),
    ) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let depth = call.depth() + 1;
    let texts: Result<Vec<String>> = items
        .iter()
        .map(|item| call.vm().string_value_of_object(item, depth))
        .collect();
    Ok(Some(string_result(texts?.join(&delimiter))))
}

// cite: libcore String.java#valueOf, copyValueOf
fn string_value_of_chars(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(array) = call.arg(0) else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_length(array) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let text = call
        .vm()
        .char_array_string(array, DexValue::Int(0), DexValue::Int(length));
    Ok(text.map(string_result))
}

// cite: libcore String.java#replaceFirst
fn string_replace_first(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const STRING: &str = "Ljava/lang/String;";
    const PATTERN: &str = "Ljava/util/regex/Pattern;";
    const MATCHER: &str = "Ljava/util/regex/Matcher;";
    let Some([text, pattern, replacement]) = call.args() else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let compiled = vm
        .string_text(pattern)
        .and_then(|pattern| cached_regex(&translate_java_regex_quoting(&pattern)));
    if compiled.is_none() {
        return refused_pattern(call, pattern, 0);
    }
    let pattern = std::slice::from_ref(pattern);
    let pattern = vm.call_java_static(PATTERN, "compile", &[STRING], PATTERN, pattern, depth)?;
    let types = ["Ljava/lang/CharSequence;"];
    let text = std::slice::from_ref(text);
    let matcher = vm.call_java_method(&pattern, "matcher", &types, MATCHER, text, depth)?;
    let replacement = std::slice::from_ref(replacement);
    let replaced = export!(vm.try_java_method(
        &matcher,
        "replaceFirst",
        &[STRING],
        STRING,
        replacement,
        depth
    ));
    Ok(Some(DexExecutionResult::Value(replaced)))
}

// cite: libcore String.java#String
fn string_init_copy(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match call.arg(1) {
        Some(DexValue::Null) => Ok(Some(null_pointer_error(call))),
        Some(text) => Ok(call.char_sequence_text(text).map(string_result)),
        None => Ok(None),
    }
}

fn string_init_code_points(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, points, DexValue::Int(offset), DexValue::Int(count)]) = call.args() else {
        return Ok(None);
    };
    let Some(points) = call.vm().array_to_vec(points) else {
        return Ok(Some(null_pointer_error(call)));
    };
    let range = *offset as usize..(*offset + *count) as usize;
    let Some(points) = points.get(range.clone()).filter(|_| *offset >= 0) else {
        let message = format!("offset {offset}, count {count}, length {}", points.len());
        return Ok(Some(string_index_error(call, &message)));
    };
    let mut text = String::new();
    for point in points {
        let DexValue::Int(point) = point else {
            return Ok(None);
        };
        match char::from_u32(*point as u32) {
            Some(character) => text.push(character),
            None => {
                let class = "Ljava/lang/IllegalArgumentException;";
                return Ok(Some(throw(call, class, &point.to_string())));
            }
        }
    }
    Ok(Some(string_result(text)))
}

// cite: libcore AbstractStringBuilder.java#replace, checkRangeSIOOBE
fn sb_replace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(start), DexValue::Int(end), replacement]) = call.args()
    else {
        return Ok(None);
    };
    let Some(replacement) = call.vm().string_text(replacement) else {
        return Ok(Some(null_pointer_error(call)));
    };
    builder_result(edit_string_builder(call, receiver, |units| {
        let length = units.len();
        let end = (*end).min(length as i32);
        if *start < 0 || *start > end {
            return Err(format!("start {start}, end {end}, length {length}"));
        }
        units.splice(*start as usize..end as usize, replacement.encode_utf16());
        Ok(())
    }))
}

// cite: libcore AbstractStringBuilder.java#setCharAt
fn sb_set_char_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(unit)]) = call.args() else {
        return Ok(None);
    };
    let edited = edit_string_builder(call, receiver, |units| {
        let index = check_index(*index, units.len())?;
        units[index] = *unit as u16;
        Ok(())
    });
    Ok(match edited {
        Ok(builder) => builder.map(|_| DexExecutionResult::Void),
        Err(thrown) => Some(thrown),
    })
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

fn sb_append_char_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, array]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let Some(length) = vm.array_length(array) else {
        return Ok(None);
    };
    Ok(vm
        .char_array_string(array, DexValue::Int(0), DexValue::Int(length))
        .and_then(|text| vm.append_string_builder_text(builder.clone(), &text))
        .map(DexExecutionResult::Value))
}

fn sb_substring(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, DexValue::Int(start), end @ ..]) = call.args() else {
        return Ok(None);
    };
    let Some(text) = call.vm().char_sequence_text(builder) else {
        return Ok(None);
    };
    let length = text.encode_utf16().count();
    let end = match end {
        [DexValue::Int(end)] => *end,
        _ => length as i32,
    };
    Ok(Some(
        crate::framework::helpers::utf16_string_slice(&text, *start, end).map_or_else(
            || {
                throw(
                    call,
                    "Ljava/lang/StringIndexOutOfBoundsException;",
                    &format!("start {start}, end {end}, length {length}"),
                )
            },
            |text| DexExecutionResult::Value(DexValue::String(text.into())),
        ),
    ))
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
