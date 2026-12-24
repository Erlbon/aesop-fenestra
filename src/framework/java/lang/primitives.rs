use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::boxed_integer_reference_value;
use crate::framework::java::lang::string::string_value_of_float;
use crate::framework::java::lang::system_math::{divide_by_zero, system_property};
use crate::framework::java::lang::{
    character, core_impl as java_core, primitives_impl as java_primitives,
};
use crate::framework::java::net::errors::throw;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const NUMBER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "intValue",
        proto: "()I",
        handler: |call| {
            Ok(boxed_number(call).map(|number| {
                DexExecutionResult::Int(match number {
                    BoxedNumber::Integer(value) => value as i32,
                    BoxedNumber::Floating(value) => value as i32,
                })
            }))
        },
    },
    MethodSpec {
        name: "longValue",
        proto: "()J",
        handler: |call| {
            Ok(boxed_number(call).map(|number| {
                DexExecutionResult::Value(DexValue::Long(match number {
                    BoxedNumber::Integer(value) => value,
                    BoxedNumber::Floating(value) => value as i64,
                }))
            }))
        },
    },
    MethodSpec {
        name: "floatValue",
        proto: "()F",
        handler: |call| {
            Ok(boxed_number(call).map(|number| {
                DexExecutionResult::Value(DexValue::Float(match number {
                    BoxedNumber::Integer(value) => value as f32,
                    BoxedNumber::Floating(value) => value as f32,
                }))
            }))
        },
    },
    MethodSpec {
        name: "doubleValue",
        proto: "()D",
        handler: |call| {
            Ok(boxed_number(call).map(|number| {
                let value = match number {
                    BoxedNumber::Integer(value) => value as f64,
                    BoxedNumber::Floating(value) => value,
                };
                DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64))
            }))
        },
    },
    // cite: libcore Number.java#byteValue, shortValue
    MethodSpec {
        name: "byteValue",
        proto: "()B",
        handler: number_byte_value,
    },
    MethodSpec {
        name: "shortValue",
        proto: "()S",
        handler: number_short_value,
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
    // cite: libcore Boolean.java#compare, valueOf, getBoolean
    MethodSpec {
        name: "compare",
        proto: "(ZZ)I",
        handler: compare_by_difference,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(Ljava/lang/String;)Ljava/lang/Boolean;",
        handler: boolean_value_of_string,
    },
    MethodSpec {
        name: "getBoolean",
        proto: "(Ljava/lang/String;)Z",
        handler: boolean_get_boolean,
    },
];

const SHORT_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "reverseBytes",
        proto: "(S)S",
        handler: short_reverse_bytes,
    },
    // cite: libcore Short.java#valueOf, shortValue, compare, compareUnsigned, parseShort
    MethodSpec {
        name: "valueOf",
        proto: "(S)Ljava/lang/Short;",
        handler: short_value_of,
    },
    MethodSpec {
        name: "shortValue",
        proto: "()S",
        handler: short_short_value,
    },
    MethodSpec {
        name: "compare",
        proto: "(SS)I",
        handler: compare_by_difference,
    },
    MethodSpec {
        name: "compareUnsigned",
        proto: "(SS)I",
        handler: short_compare_unsigned,
    },
    MethodSpec {
        name: "parseShort",
        proto: "(Ljava/lang/String;I)S",
        handler: short_parse_short_radix,
    },
];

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
    // cite: libcore Byte.java#compare, compareUnsigned, parseByte
    MethodSpec {
        name: "compare",
        proto: "(BB)I",
        handler: compare_by_difference,
    },
    MethodSpec {
        name: "compareUnsigned",
        proto: "(BB)I",
        handler: byte_compare_unsigned,
    },
    MethodSpec {
        name: "parseByte",
        proto: "(Ljava/lang/String;I)B",
        handler: byte_parse_byte_radix,
    },
];

const INTEGER_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "reverseBytes",
        proto: "(I)I",
        handler: integer_reverse_bytes,
    },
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
    // cite: libcore Integer.java#parseInt, compare, compareUnsigned, numberOfTrailingZeros, sum
    MethodSpec {
        name: "parseInt",
        proto: "(Ljava/lang/CharSequence;III)I",
        handler: integer_parse_int_range,
    },
    MethodSpec {
        name: "compare",
        proto: "(II)I",
        handler: integer_compare,
    },
    MethodSpec {
        name: "compareUnsigned",
        proto: "(II)I",
        handler: integer_compare_unsigned,
    },
    MethodSpec {
        name: "numberOfTrailingZeros",
        proto: "(I)I",
        handler: integer_number_of_trailing_zeros,
    },
    MethodSpec {
        name: "sum",
        proto: "(II)I",
        handler: integer_sum,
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
        name: "reverseBytes",
        proto: "(J)J",
        handler: long_reverse_bytes,
    },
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
    // cite: libcore Long.java#parseLong, decode, divideUnsigned, sum, toHexString
    MethodSpec {
        name: "parseLong",
        proto: "(Ljava/lang/String;I)J",
        handler: long_parse_long_radix,
    },
    MethodSpec {
        name: "parseLong",
        proto: "(Ljava/lang/CharSequence;III)J",
        handler: long_parse_long_range,
    },
    MethodSpec {
        name: "decode",
        proto: "(Ljava/lang/String;)Ljava/lang/Long;",
        handler: long_decode,
    },
    MethodSpec {
        name: "divideUnsigned",
        proto: "(JJ)J",
        handler: long_divide_unsigned,
    },
    MethodSpec {
        name: "sum",
        proto: "(JJ)J",
        handler: long_sum,
    },
    MethodSpec {
        name: "toHexString",
        proto: "(J)Ljava/lang/String;",
        handler: long_to_hex_string,
    },
    // cite: libcore Long.java#toOctalString
    MethodSpec {
        name: "toOctalString",
        proto: "(J)Ljava/lang/String;",
        handler: long_to_octal_string,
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
    // cite: libcore Float.java#toString, parseFloat
    MethodSpec {
        name: "toString",
        proto: "(F)Ljava/lang/String;",
        handler: string_value_of_float,
    },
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
    // cite: libcore Double.java#compare, doubleToLongBits, hashCode, isInfinite, longBitsToDouble
    MethodSpec {
        name: "compare",
        proto: "(DD)I",
        handler: double_compare,
    },
    MethodSpec {
        name: "doubleToLongBits",
        proto: "(D)J",
        handler: double_to_long_bits,
    },
    MethodSpec {
        name: "hashCode",
        proto: "(D)I",
        handler: double_hash_code,
    },
    MethodSpec {
        name: "isInfinite",
        proto: "(D)Z",
        handler: double_is_infinite,
    },
    // cite: libcore Double.java#isFinite, isNaN, isInfinite, toHexString
    MethodSpec {
        name: "isFinite",
        proto: "(D)Z",
        handler: |call| Ok(double_argument(call).map(|value| truth(value.is_finite()))),
    },
    MethodSpec {
        name: "isNaN",
        proto: "()Z",
        handler: |call| Ok(double_receiver(call).map(|value| truth(value.is_nan()))),
    },
    MethodSpec {
        name: "isInfinite",
        proto: "()Z",
        handler: |call| Ok(double_receiver(call).map(|value| truth(value.is_infinite()))),
    },
    MethodSpec {
        name: "toHexString",
        proto: "(D)Ljava/lang/String;",
        handler: double_to_hex_string,
    },
    MethodSpec {
        name: "longBitsToDouble",
        proto: "(J)D",
        handler: double_to_raw_long_bits,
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

fn parsed_boolean_argument(call: &FrameworkCall<'_>) -> bool {
    call.arg(0)
        .and_then(|value| call.vm().string_text(value))
        .is_some_and(|text| text.eq_ignore_ascii_case("true"))
}

// cite: libcore Boolean.java#parseBoolean
fn boolean_parse_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parsed = parsed_boolean_argument(call);
    Ok(Some(DexExecutionResult::Int(i32::from(parsed))))
}

// cite: libcore Boolean.java#valueOf
fn boolean_value_of_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parsed = parsed_boolean_argument(call);
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!("Ljava/lang/Boolean;:{parsed}")),
    ))))
}

// cite: libcore Boolean.java#getBoolean
fn boolean_get_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = match call.arg(0).and_then(|name| call.vm().string_text(name)) {
        Some(name) => system_property(call, &name)?,
        None => None,
    };
    let enabled = value.is_some_and(|text| text.eq_ignore_ascii_case("true"));
    Ok(Some(DexExecutionResult::Int(i32::from(enabled))))
}

fn two_int_arguments(call: &FrameworkCall<'_>) -> Option<(i32, i32)> {
    match call.args()? {
        [DexValue::Int(first), DexValue::Int(second)] => Some((*first, *second)),
        _ => None,
    }
}

// cite: libcore Boolean.java#compare
// cite: libcore Byte.java#compare
// cite: libcore Short.java#compare
// cite: libcore Character.java#compare
pub(super) fn compare_by_difference(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(two_int_arguments(call).map(|(first, second)| DexExecutionResult::Int(first - second)))
}

// cite: libcore Byte.java#compareUnsigned
fn byte_compare_unsigned(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(two_int_arguments(call).map(|(first, second)| {
        DexExecutionResult::Int(i32::from(first as u8) - i32::from(second as u8))
    }))
}

// cite: libcore Short.java#compareUnsigned
fn short_compare_unsigned(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(two_int_arguments(call).map(|(first, second)| {
        DexExecutionResult::Int(i32::from(first as u16) - i32::from(second as u16))
    }))
}

// cite: libcore Short.java#valueOf
fn short_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!("Ljava/lang/Short;:{}", *value as i16)),
    ))))
}

// cite: libcore Integer.java#compare
fn integer_compare(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(two_int_arguments(call).map(|(first, second)| {
        DexExecutionResult::Int(java_primitives::ordering_to_compare_value(
            first.cmp(&second),
        ))
    }))
}

// cite: libcore Integer.java#compareUnsigned
fn integer_compare_unsigned(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(two_int_arguments(call).map(|(first, second)| {
        DexExecutionResult::Int(java_primitives::ordering_to_compare_value(
            (first as u32).cmp(&(second as u32)),
        ))
    }))
}

// cite: libcore Integer.java#sum
fn integer_sum(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(two_int_arguments(call)
        .map(|(first, second)| DexExecutionResult::Int(first.wrapping_add(second))))
}

// cite: libcore Integer.java#numberOfTrailingZeros
fn integer_number_of_trailing_zeros(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(value.trailing_zeros() as i32)))
}

fn number_format_error(call: &FrameworkCall<'_>, message: &str) -> DexExecutionResult {
    throw(call, "Ljava/lang/NumberFormatException;", message)
}

fn parse_text_argument(
    call: &FrameworkCall<'_>,
    radix: i32,
    max: i64,
    null_message: &str,
) -> std::result::Result<i64, DexExecutionResult> {
    let Some(text) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Err(number_format_error(call, null_message));
    };
    java_primitives::parse_java_integer_text(&text, radix, max)
        .map_err(|message| number_format_error(call, &message))
}

// cite: libcore Integer.java#parseInt
fn parse_int_argument(
    call: &FrameworkCall<'_>,
    radix: i32,
) -> std::result::Result<i32, DexExecutionResult> {
    parse_text_argument(call, radix, i64::from(i32::MAX), "s == null").map(|value| value as i32)
}

// cite: libcore Integer.java#parseInt
// cite: libcore Long.java#parseLong
// cite: libcore NumberFormatException.java#forCharSequence
fn parse_range_argument(
    call: &FrameworkCall<'_>,
    max: i64,
    empty_message: impl Fn(i32) -> String,
) -> Option<std::result::Result<i64, DexExecutionResult>> {
    let [sequence, DexValue::Int(begin), DexValue::Int(end), DexValue::Int(radix)] = call.args()?
    else {
        return None;
    };
    let Some(text) = call.char_sequence_text(sequence) else {
        return Some(Err(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    let range = usize::try_from(*begin)
        .ok()
        .zip(usize::try_from(*end).ok())
        .and_then(|(begin, end)| units.get(begin..end));
    let Some(range) = range else {
        return Some(Err(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let parsed = java_primitives::check_java_radix(*radix).and_then(|()| {
        if range.is_empty() {
            return Err(empty_message(*radix));
        }
        java_primitives::parse_java_integer(range, *radix, max).map_err(|index| {
            let part = String::from_utf16_lossy(range);
            format!("Error at index {index} in: \"{part}\"")
        })
    });
    Some(parsed.map_err(|message| number_format_error(call, &message)))
}

// cite: libcore Integer.java#parseInt
fn integer_parse_int_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parsed = parse_range_argument(call, i64::from(i32::MAX), |radix| {
        java_primitives::number_format_message("", radix)
    });
    Ok(parsed.map(|parsed| {
        parsed.map_or_else(
            |thrown| thrown,
            |value| DexExecutionResult::Int(value as i32),
        )
    }))
}

// cite: libcore Long.java#parseLong
fn long_parse_long_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(parse_range_argument(call, i64::MAX, |_| String::new()).map(long_result))
}

fn long_result(parsed: std::result::Result<i64, DexExecutionResult>) -> DexExecutionResult {
    parsed.map_or_else(
        |thrown| thrown,
        |value| DexExecutionResult::Value(DexValue::Long(value)),
    )
}

fn parse_narrow_argument(
    call: &FrameworkCall<'_>,
    range: std::ops::RangeInclusive<i32>,
) -> Option<DexExecutionResult> {
    let Some(DexValue::Int(radix)) = call.arg(1) else {
        return None;
    };
    Some(match parse_int_argument(call, *radix) {
        Err(thrown) => thrown,
        Ok(value) if range.contains(&value) => DexExecutionResult::Int(value),
        Ok(_) => {
            let text = call.vm().string_text(call.arg(0)?)?;
            number_format_error(
                call,
                &format!("Value out of range. Value:\"{text}\" Radix:{radix}"),
            )
        }
    })
}

// cite: libcore Byte.java#parseByte
fn byte_parse_byte_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(parse_narrow_argument(
        call,
        i32::from(i8::MIN)..=i32::from(i8::MAX),
    ))
}

// cite: libcore Short.java#parseShort
fn short_parse_short_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(parse_narrow_argument(
        call,
        i32::from(i16::MIN)..=i32::from(i16::MAX),
    ))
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

// cite: libcore Integer.java#reverseBytes
fn integer_reverse_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(value.swap_bytes())))
}

// cite: libcore Long.java#reverseBytes
fn long_reverse_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        value.swap_bytes(),
    ))))
}

// cite: libcore Byte.java#byteValue
fn short_short_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Reference(reference)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(reference
        .strip_prefix("Ljava/lang/Short;:")
        .and_then(|text| text.parse::<i16>().ok())
        .map(|value| DexExecutionResult::Int(value.into())))
}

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
    Ok(Some(match parse_int_argument(call, 10) {
        Ok(value) => DexExecutionResult::Value(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/lang/Integer;:{value}"
        )))),
        Err(thrown) => thrown,
    }))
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
    Ok(Some(
        parse_int_argument(call, 10).map_or_else(|thrown| thrown, DexExecutionResult::Int),
    ))
}

// cite: libcore Integer.java#parseInt
fn integer_parse_int_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(radix)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(
        parse_int_argument(call, *radix).map_or_else(|thrown| thrown, DexExecutionResult::Int),
    ))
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

fn number_int_value(call: &FrameworkCall<'_>) -> Result<Option<i32>> {
    let Some(number) = call.arg(0) else {
        return Ok(None);
    };
    match call
        .vm()
        .call_java_method(number, "intValue", &[], "I", &[], call.depth())?
    {
        DexValue::Int(value) => Ok(Some(value)),
        _ => Ok(None),
    }
}

enum BoxedNumber {
    Integer(i64),
    Floating(f64),
}

// cite: libcore Number.java#intValue, longValue, floatValue, doubleValue
fn boxed_number(call: &FrameworkCall<'_>) -> Option<BoxedNumber> {
    let (vm, invocation) = (call.vm(), call.invocation()?);
    let integer = match call.arg(0)? {
        DexValue::Reference(reference) => boxed_integer_reference_value(reference),
        _ => vm
            .integer_int_value(invocation)
            .map(i64::from)
            .or_else(|| vm.long_long_value(invocation)),
    };
    integer.map(BoxedNumber::Integer).or_else(|| {
        vm.float_float_value(invocation)
            .map(f64::from)
            .or_else(|| {
                let bits = vm.double_double_value(invocation)?;
                Some(f64::from_bits(bits as u64))
            })
            .map(BoxedNumber::Floating)
    })
}

fn number_byte_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(number_int_value(call)?.map(|value| DexExecutionResult::Int(i32::from(value as i8))))
}

fn number_short_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(number_int_value(call)?.map(|value| DexExecutionResult::Int(i32::from(value as i16))))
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
    Ok(Some(long_result(parse_long_argument(call, 10))))
}

// cite: libcore Long.java#parseLong
fn parse_long_argument(
    call: &FrameworkCall<'_>,
    radix: i32,
) -> std::result::Result<i64, DexExecutionResult> {
    parse_text_argument(call, radix, i64::MAX, "Cannot parse null string")
}

// cite: libcore Long.java#parseLong
fn long_parse_long_radix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(radix)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(long_result(parse_long_argument(call, *radix))))
}

// cite: libcore Long.java#decode
fn long_decode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(text) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    Ok(Some(match java_primitives::decode_java_long(&text) {
        Ok(value) => DexExecutionResult::Value(DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/lang/Long;:{value}"
        )))),
        Err(message) => number_format_error(call, &message),
    }))
}

// cite: libcore Long.java#divideUnsigned
fn long_divide_unsigned(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((dividend, divisor)) = call.invocation().and_then(java_primitives::math_two_longs)
    else {
        return Ok(None);
    };
    if divisor == 0 {
        return Ok(Some(divide_by_zero(call)));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        (dividend as u64 / divisor as u64) as i64,
    ))))
}

// cite: libcore Long.java#sum
fn long_sum(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .invocation()
        .and_then(java_primitives::math_two_longs)
        .map(|(first, second)| {
            DexExecutionResult::Value(DexValue::Long(first.wrapping_add(second)))
        }))
}

// cite: libcore Long.java#toHexString
fn long_to_octal_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        format!("{value:o}").into(),
    ))))
}

fn long_to_hex_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(format!("{value:x}")),
    ))))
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

// cite: libcore Double.java#compare
fn double_compare(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .invocation()
        .and_then(java_primitives::double_pair_arguments)
        .map(|(first, second)| {
            DexExecutionResult::Int(java_primitives::compare_java_double_values(first, second))
        }))
}

fn truth(value: bool) -> DexExecutionResult {
    DexExecutionResult::Int(value.into())
}

fn double_receiver(call: &FrameworkCall<'_>) -> Option<f64> {
    let bits = call.vm().double_double_value(call.invocation()?)?;
    Some(f64::from_bits(bits as u64))
}

// cite: libcore Double.java#toHexString
fn double_to_hex_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(value) = double_argument(call) else {
        return Ok(None);
    };
    if !value.is_finite() {
        return double_to_string(call);
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let value = value.abs();
    let text = if value == 0.0 {
        format!("{sign}0x0.0p0")
    } else {
        let is_subnormal = value < f64::MIN_POSITIVE;
        let fraction = format!("{:013x}", value.to_bits() & ((1 << 52) - 1));
        let fraction = match fraction.trim_end_matches('0') {
            "" => "0",
            digits => digits,
        };
        let exponent = if is_subnormal {
            -1022
        } else {
            java_primitives::binary_exponent(value)
        };
        format!("{sign}0x{}.{fraction}p{exponent}", i32::from(!is_subnormal))
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        text.into(),
    ))))
}

fn double_argument(call: &FrameworkCall<'_>) -> Option<f64> {
    java_primitives::single_double_argument(call.invocation()?)
}

// cite: libcore Double.java#doubleToLongBits
fn double_to_long_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(double_argument(call).map(|value| {
        DexExecutionResult::Value(DexValue::Long(java_primitives::java_double_to_long_bits(
            value,
        )))
    }))
}

// cite: libcore Double.java#hashCode
fn double_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(double_argument(call).map(|value| {
        let bits = java_primitives::java_double_to_long_bits(value) as u64;
        DexExecutionResult::Int((bits ^ (bits >> 32)) as i32)
    }))
}

// cite: libcore Double.java#isInfinite
fn double_is_infinite(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(double_argument(call).map(|value| DexExecutionResult::Int(i32::from(value.is_infinite()))))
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
