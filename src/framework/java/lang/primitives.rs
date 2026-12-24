use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::{
    character, core_impl as java_core, primitives_impl as java_primitives,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const NUMBER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "intValue",
        proto: "()I",
        handler: integer_int_value,
    },
    MethodSpec {
        name: "longValue",
        proto: "()J",
        handler: long_long_value,
    },
    MethodSpec {
        name: "floatValue",
        proto: "()F",
        handler: float_float_value,
    },
    MethodSpec {
        name: "doubleValue",
        proto: "()D",
        handler: double_double_value,
    },
    // cite: libcore Number.java#shortValue
    MethodSpec {
        name: "shortValue",
        proto: "()S",
        handler: integer_short_value,
    },
];

const BOOLEAN_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Z)V",
        handler: boolean_init,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(Z)Ljava/lang/Boolean;",
        handler: boolean_value_of,
    },
    MethodSpec {
        name: "booleanValue",
        proto: "()Z",
        handler: boolean_boolean_value,
    },
    // cite: libcore Boolean.java#compareTo, compare
    MethodSpec {
        name: "compareTo",
        proto: "(Ljava/lang/Boolean;)I",
        handler: boolean_compare_to,
    },
    MethodSpec {
        name: "compareTo",
        proto: "(Ljava/lang/Object;)I",
        handler: boolean_compare_to,
    },
    // cite: libcore Boolean.java#toString
    MethodSpec {
        name: "toString",
        proto: "(Z)Ljava/lang/String;",
        handler: boolean_to_string_static,
    },
    // cite: libcore Boolean.java#parseBoolean
    MethodSpec {
        name: "parseBoolean",
        proto: "(Ljava/lang/String;)Z",
        handler: boolean_parse_boolean,
    },
    MethodSpec {
        name: "hashCode",
        proto: "(Z)I",
        handler: boolean_hash_code_static,
    },
    MethodSpec {
        name: "hashCode",
        proto: "()I",
        handler: boolean_hash_code,
    },
];

const SHORT_METHODS: &[MethodSpec] = &[MethodSpec {
    name: "reverseBytes",
    proto: "(S)S",
    handler: short_reverse_bytes,
}];

const BYTE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "valueOf",
        proto: "(B)Ljava/lang/Byte;",
        handler: byte_value_of,
    },
    MethodSpec {
        name: "byteValue",
        proto: "()B",
        handler: byte_byte_value,
    },
];

const INTEGER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "valueOf",
        proto: "(I)Ljava/lang/Integer;",
        handler: integer_value_of,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(Ljava/lang/String;)Ljava/lang/Integer;",
        handler: integer_value_of_string,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: integer_init,
    },
    MethodSpec {
        name: "parseInt",
        proto: "(Ljava/lang/String;)I",
        handler: integer_parse_int_dec,
    },
    MethodSpec {
        name: "parseInt",
        proto: "(Ljava/lang/String;I)I",
        handler: integer_parse_int_radix,
    },
    MethodSpec {
        name: "toString",
        proto: "(II)Ljava/lang/String;",
        handler: integer_to_string_radix,
    },
    MethodSpec {
        name: "rotateLeft",
        proto: "(II)I",
        handler: integer_rotate_left,
    },
    MethodSpec {
        name: "rotateRight",
        proto: "(II)I",
        handler: integer_rotate_right,
    },
    MethodSpec {
        name: "toHexString",
        proto: "(I)Ljava/lang/String;",
        handler: integer_to_hex_string,
    },
    // cite: libcore Integer.java#toBinaryString
    MethodSpec {
        name: "toBinaryString",
        proto: "(I)Ljava/lang/String;",
        handler: integer_to_binary_string,
    },
    MethodSpec {
        name: "intValue",
        proto: "()I",
        handler: integer_int_value,
    },
    MethodSpec {
        name: "numberOfLeadingZeros",
        proto: "(I)I",
        handler: integer_number_of_leading_zeros,
    },
    MethodSpec {
        name: "bitCount",
        proto: "(I)I",
        handler: integer_bit_count,
    },
    MethodSpec {
        name: "lowestOneBit",
        proto: "(I)I",
        handler: integer_lowest_one_bit,
    },
    MethodSpec {
        name: "highestOneBit",
        proto: "(I)I",
        handler: integer_highest_one_bit,
    },
    MethodSpec {
        name: "hashCode",
        proto: "(I)I",
        handler: integer_hash_code,
    },
    MethodSpec {
        name: "signum",
        proto: "(I)I",
        handler: integer_signum,
    },
    MethodSpec {
        name: "max",
        proto: "(II)I",
        handler: integer_max,
    },
    MethodSpec {
        name: "min",
        proto: "(II)I",
        handler: integer_min,
    },
    // cite: libcore Integer.java#toString
    MethodSpec {
        name: "toString",
        proto: "(I)Ljava/lang/String;",
        handler: integer_to_string_dec,
    },
    // cite: libcore Integer.java#shortValue
    MethodSpec {
        name: "shortValue",
        proto: "()S",
        handler: integer_short_value,
    },
];

const LONG_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "valueOf",
        proto: "(J)Ljava/lang/Long;",
        handler: long_value_of,
    },
    MethodSpec {
        name: "<init>",
        proto: "(J)V",
        handler: long_init,
    },
    MethodSpec {
        name: "toString",
        proto: "(J)Ljava/lang/String;",
        handler: long_to_string_dec,
    },
    MethodSpec {
        name: "toString",
        proto: "(JI)Ljava/lang/String;",
        handler: long_to_string_radix,
    },
    MethodSpec {
        name: "getLong",
        proto: "(Ljava/lang/String;J)Ljava/lang/Long;",
        handler: long_get_long,
    },
    MethodSpec {
        name: "parseLong",
        proto: "(Ljava/lang/String;)J",
        handler: long_parse_long_dec,
    },
    MethodSpec {
        name: "longValue",
        proto: "()J",
        handler: long_long_value,
    },
    MethodSpec {
        name: "numberOfLeadingZeros",
        proto: "(J)I",
        handler: long_number_of_leading_zeros,
    },
    MethodSpec {
        name: "numberOfTrailingZeros",
        proto: "(J)I",
        handler: long_number_of_trailing_zeros,
    },
    // cite: libcore Long.java#bitCount
    MethodSpec {
        name: "bitCount",
        proto: "(J)I",
        handler: long_bit_count,
    },
    MethodSpec {
        name: "hashCode",
        proto: "(J)I",
        handler: long_hash_code,
    },
    MethodSpec {
        name: "signum",
        proto: "(J)I",
        handler: long_signum,
    },
    MethodSpec {
        name: "compareUnsigned",
        proto: "(JJ)I",
        handler: long_compare_unsigned,
    },
    MethodSpec {
        name: "rotateLeft",
        proto: "(JI)J",
        handler: long_rotate_left,
    },
    MethodSpec {
        name: "rotateRight",
        proto: "(JI)J",
        handler: long_rotate_right,
    },
    MethodSpec {
        name: "compare",
        proto: "(JJ)I",
        handler: long_compare,
    },
];

const FLOAT_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "valueOf",
        proto: "(F)Ljava/lang/Float;",
        handler: float_value_of,
    },
    MethodSpec {
        name: "<init>",
        proto: "(F)V",
        handler: float_init,
    },
    MethodSpec {
        name: "floatValue",
        proto: "()F",
        handler: float_float_value,
    },
    MethodSpec {
        name: "intBitsToFloat",
        proto: "(I)F",
        handler: float_int_bits_to_float,
    },
    MethodSpec {
        name: "floatToRawIntBits",
        proto: "(F)I",
        handler: float_to_raw_int_bits,
    },
    MethodSpec {
        name: "floatToIntBits",
        proto: "(F)I",
        handler: float_to_int_bits,
    },
    MethodSpec {
        name: "hashCode",
        proto: "(F)I",
        handler: float_to_int_bits,
    },
    MethodSpec {
        name: "compare",
        proto: "(FF)I",
        handler: float_compare,
    },
    MethodSpec {
        name: "isNaN",
        proto: "(F)Z",
        handler: float_is_nan,
    },
    MethodSpec {
        name: "isInfinite",
        proto: "(F)Z",
        handler: float_is_infinite,
    },
    // cite: libcore Float.java#parseFloat
    MethodSpec {
        name: "parseFloat",
        proto: "(Ljava/lang/String;)F",
        handler: float_parse_float,
    },
];

const DOUBLE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "valueOf",
        proto: "(D)Ljava/lang/Double;",
        handler: double_value_of,
    },
    MethodSpec {
        name: "<init>",
        proto: "(D)V",
        handler: double_init,
    },
    MethodSpec {
        name: "doubleValue",
        proto: "()D",
        handler: double_double_value,
    },
    MethodSpec {
        name: "isNaN",
        proto: "(D)Z",
        handler: double_is_nan,
    },
    MethodSpec {
        name: "doubleToRawLongBits",
        proto: "(D)J",
        handler: double_to_raw_long_bits,
    },
    MethodSpec {
        name: "parseDouble",
        proto: "(Ljava/lang/String;)D",
        handler: double_parse_double,
    },
    MethodSpec {
        name: "toString",
        proto: "(D)Ljava/lang/String;",
        handler: double_to_string,
    },
];

// cite: libcore Number.java#Number
// cite: libcore Boolean.java#Boolean, TYPE, TRUE, FALSE
// cite: libcore Byte.java#Byte, TYPE
// cite: libcore Short.java#Short, TYPE
// cite: libcore Character.java#Character, TYPE
// cite: libcore Integer.java#Integer, TYPE
// cite: libcore Long.java#Long, TYPE
// cite: libcore Float.java#Float, TYPE
// cite: libcore Double.java#Double, TYPE
// cite: libcore Void.java#Void, TYPE
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Number;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: NUMBER_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Boolean;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "TYPE",
                type_descriptor: "Ljava/lang/Class;",
                value: StaticFieldValue::Dynamic(primitive_class_z),
            },
            StaticFieldSpec {
                name: "TRUE",
                type_descriptor: "Ljava/lang/Boolean;",
                value: StaticFieldValue::Dynamic(boolean_true),
            },
            StaticFieldSpec {
                name: "FALSE",
                type_descriptor: "Ljava/lang/Boolean;",
                value: StaticFieldValue::Dynamic(boolean_false),
            },
        ],
        instance_fields: &[],
        methods: BOOLEAN_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Byte;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_b),
        }],
        instance_fields: &[],
        methods: BYTE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Short;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_s),
        }],
        instance_fields: &[],
        methods: SHORT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Character;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_c),
        }],
        instance_fields: &[],
        methods: character::METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Integer;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_i),
        }],
        instance_fields: &[],
        methods: INTEGER_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Long;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_j),
        }],
        instance_fields: &[],
        methods: LONG_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Float;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_f),
        }],
        instance_fields: &[],
        methods: FLOAT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Double;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::MissingZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_d),
        }],
        instance_fields: &[],
        methods: DOUBLE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Void;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "TYPE",
            type_descriptor: "Ljava/lang/Class;",
            value: StaticFieldValue::Dynamic(primitive_class_v),
        }],
        instance_fields: &[],
        methods: &[],
    },
];

fn primitive_class_z(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:Z",
    )))
}
fn primitive_class_b(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:B",
    )))
}
fn primitive_class_c(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:C",
    )))
}
fn primitive_class_s(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:S",
    )))
}
fn primitive_class_i(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:I",
    )))
}
fn primitive_class_j(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:J",
    )))
}
fn primitive_class_f(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:F",
    )))
}
fn primitive_class_d(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:D",
    )))
}
fn primitive_class_v(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:V",
    )))
}

fn boolean_true(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Boolean;:true",
    )))
}

fn boolean_false(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Boolean;:false",
    )))
}

fn boolean_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::boolean_value_of(invocation).map(DexExecutionResult::Value))
}

fn boolean_boolean_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(value) = java_primitives::boolean_boolean_value(invocation) {
        return Ok(Some(DexExecutionResult::Int(value)));
    }
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(match call.read_field(receiver, &boolean_value_field()) {
        Some(DexValue::Int(value)) => Some(DexExecutionResult::Int(value)),
        _ => None,
    })
}

fn boolean_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [left, right] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let value_of = |value: &DexValue| {
        let mut unbox = invocation.clone();
        unbox.arguments.truncate(1);
        unbox.arguments[0] = value.clone();
        java_primitives::boolean_boolean_value(&unbox).or_else(|| {
            match call.read_field(value, &boolean_value_field()) {
                Some(DexValue::Int(value)) => Some(value),
                _ => None,
            }
        })
    };
    Ok(match (value_of(left), value_of(right)) {
        (Some(left), Some(right)) => Some(DexExecutionResult::Int((left - right).signum())),
        _ => None,
    })
}

fn boolean_value_field() -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "value".to_owned(),
    }
}

// cite: libcore Boolean.java#Boolean
fn boolean_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let value = DexValue::Int(i32::from(*value != 0));
    let receiver = receiver.clone();
    call.write_field(&receiver, &boolean_value_field(), value);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Boolean.java#toString
fn boolean_to_string_static(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let text = if *value != 0 { "true" } else { "false" };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        text.into(),
    ))))
}

// cite: libcore Boolean.java#parseBoolean
fn boolean_parse_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parsed = call
        .arg(0)
        .and_then(|value| call.vm().string_text(value))
        .is_some_and(|text| text.eq_ignore_ascii_case("true"));
    Ok(Some(DexExecutionResult::Int(i32::from(parsed))))
}

fn boolean_hash_code_static(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Boolean.java#hashCode
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = invocation.arguments.first() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(if *value != 0 {
        1231
    } else {
        1237
    })))
}

fn boolean_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Boolean.java#hashCode
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(value) = java_primitives::boolean_boolean_value(invocation) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(if value != 0 {
        1231
    } else {
        1237
    })))
}

// cite: libcore Byte.java#valueOf
fn byte_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!("Ljava/lang/Byte;:{}", *value as i8)),
    ))))
}

// cite: libcore Short.java#reverseBytes
fn short_reverse_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        (*value as i16).swap_bytes(),
    ))))
}

// cite: libcore Byte.java#byteValue
fn byte_byte_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Reference(reference)) = call.arg(0) else {
        return Ok(None);
    };
    let Some(value) = reference
        .strip_prefix("Ljava/lang/Byte;:")
        .and_then(|text| text.parse::<i8>().ok())
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(value))))
}

fn integer_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_value_of(invocation).map(DexExecutionResult::Value))
}

fn integer_value_of_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#valueOf
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(value) = java_primitives::integer_parse_int(invocation, 10) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!("Ljava/lang/Integer;:{value}")),
    ))))
}

fn integer_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_integer_box(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Integer.java#parseInt
fn integer_parse_int_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match java_primitives::integer_parse_int(invocation, 10) {
        Some(value) => Ok(Some(DexExecutionResult::Int(value))),
        None => {
            let ex = call.alloc_object("Ljava/lang/NumberFormatException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
    }
}

// cite: libcore Integer.java#parseInt
fn integer_parse_int_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(radix)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    match java_primitives::integer_parse_int(invocation, *radix) {
        Some(value) => Ok(Some(DexExecutionResult::Int(value))),
        None => {
            let ex = call.alloc_object("Ljava/lang/NumberFormatException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
    }
}

fn integer_to_string_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#toString
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(value.to_string()),
    ))))
}

fn integer_to_string_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#toString
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = invocation.arguments.first() else {
        return Ok(None);
    };
    let Some(DexValue::Int(radix)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    let radix = if !(2..=36).contains(radix) {
        10
    } else {
        *radix
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(java_core::int_to_string_radix(
            i64::from(*value),
            radix as u32,
        )),
    ))))
}

fn integer_rotate_left(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#rotateLeft
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = invocation.arguments.first() else {
        return Ok(None);
    };
    let Some(DexValue::Int(distance)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        value.rotate_left(*distance as u32),
    )))
}

fn integer_rotate_right(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#rotateRight
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = invocation.arguments.first() else {
        return Ok(None);
    };
    let Some(DexValue::Int(distance)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        value.rotate_right(*distance as u32),
    )))
}

fn integer_to_hex_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_to_hex_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

// cite: libcore Integer.java#toBinaryString
fn integer_to_binary_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    let text = format!("{:b}", *value as u32);
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(text),
    ))))
}

fn integer_int_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .integer_int_value(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore Integer.java#shortValue
fn integer_short_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .integer_int_value(invocation)
        .map(|value| DexExecutionResult::Int(i32::from(value as i16))))
}

fn integer_number_of_leading_zeros(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_number_of_leading_zeros(invocation).map(DexExecutionResult::Int))
}

fn integer_bit_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_bit_count(invocation).map(DexExecutionResult::Int))
}

fn integer_lowest_one_bit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_lowest_one_bit(invocation).map(DexExecutionResult::Int))
}

fn integer_highest_one_bit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_highest_one_bit(invocation).map(DexExecutionResult::Int))
}

fn integer_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_hash_code(invocation).map(DexExecutionResult::Int))
}

fn integer_signum(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_signum(invocation).map(DexExecutionResult::Int))
}

fn integer_max(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#max
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_max_int(invocation).map(DexExecutionResult::Int))
}

fn integer_min(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Integer.java#min
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_min_int(invocation).map(DexExecutionResult::Int))
}

fn long_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_value_of(invocation).map(DexExecutionResult::Value))
}

fn long_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_long_box(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Long.java#parseLong
fn long_parse_long_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(text) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    match i64::from_str_radix(&text, 10) {
        Ok(value) => Ok(Some(DexExecutionResult::Value(DexValue::Long(value)))),
        Err(_) => {
            let exception = call.alloc_object("Ljava/lang/NumberFormatException;");
            Ok(Some(DexExecutionResult::Throw(exception)))
        }
    }
}

fn long_to_string_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_to_string(invocation, None)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn long_to_string_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_to_string(invocation, Some(2))
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn long_get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_get_long(invocation).map(DexExecutionResult::Value))
}

fn long_long_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .long_long_value(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn long_number_of_leading_zeros(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_number_of_leading_zeros(invocation).map(DexExecutionResult::Int))
}

fn long_number_of_trailing_zeros(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_number_of_trailing_zeros(invocation).map(DexExecutionResult::Int))
}

// cite: libcore Long.java#bitCount
fn long_bit_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        (*value as u64).count_ones() as i32
    )))
}

fn long_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_hash_code(invocation).map(DexExecutionResult::Int))
}

fn long_signum(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_signum(invocation).map(DexExecutionResult::Int))
}

fn long_compare_unsigned(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_compare_unsigned(invocation).map(DexExecutionResult::Int))
}

fn long_rotate_left(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_rotate_left(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn long_rotate_right(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_rotate_right(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn long_compare(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Long.java#compare
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some((first, second)) = java_primitives::math_two_longs(invocation) else {
        return Ok(None);
    };
    let value = match first.cmp(&second) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn float_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_value_of(invocation).map(DexExecutionResult::Value))
}

fn float_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_float_box(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn float_float_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .float_float_value(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn float_int_bits_to_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_int_bits_to_float(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn float_to_raw_int_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_to_raw_int_bits(invocation).map(DexExecutionResult::Int))
}

fn float_to_int_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_to_int_bits(invocation).map(DexExecutionResult::Int))
}

fn float_compare(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_compare(invocation).map(DexExecutionResult::Int))
}

fn float_is_nan(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_is_nan(invocation).map(DexExecutionResult::Int))
}

fn float_is_infinite(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_is_infinite(invocation).map(DexExecutionResult::Int))
}

// cite: libcore Float.java#parseFloat
fn float_parse_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([arg]) = call.args() else {
        return Ok(None);
    };
    let Some(text) = call.vm().string_text(arg) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    match text.trim().parse::<f32>() {
        Ok(value) => Ok(Some(DexExecutionResult::Value(DexValue::Float(value)))),
        Err(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NumberFormatException;"),
        ))),
    }
}

fn double_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::double_value_of(invocation).map(DexExecutionResult::Value))
}

fn double_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_double_box(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn double_double_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .double_double_value(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn double_is_nan(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::double_is_nan(invocation).map(DexExecutionResult::Int))
}

fn double_to_raw_long_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::double_to_raw_long_bits(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn double_parse_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::double_parse_double(invocation)
        .map(|bits| DexExecutionResult::Value(DexValue::Long(bits))))
}

fn double_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::string_value_of_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}
