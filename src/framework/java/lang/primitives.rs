use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::{boxed_float_reference_value, boxed_integer_reference_value};
use crate::framework::java::lang::system_math::system_property;
use crate::framework::java::lang::{character, primitives_impl as java_primitives};
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind,
    InstanceFieldGetterFn, InstanceFieldSpec, MethodSpec, StaticFieldSpec, StaticFieldValue,
    ACC_FINAL, ACC_PUBLIC,
};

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
    // cite: libcore Boolean.java#Boolean, logicalAnd, logicalOr, logicalXor, compareTo
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: |call| {
            let value = i32::from(parsed_boolean(call, 1));
            Ok(call.arg(0).map(|receiver| {
                call.write_field(receiver, &boolean_value_field(), DexValue::Int(value));
                DexExecutionResult::Void
            }))
        },
    },
    MethodSpec {
        name: "logicalAnd",
        proto: "(ZZ)Z",
        handler: |call| Ok(two_int_arguments(call).map(|(a, b)| DexExecutionResult::Int(a & b))),
    },
    MethodSpec {
        name: "logicalOr",
        proto: "(ZZ)Z",
        handler: |call| Ok(two_int_arguments(call).map(|(a, b)| DexExecutionResult::Int(a | b))),
    },
    MethodSpec {
        name: "logicalXor",
        proto: "(ZZ)Z",
        handler: |call| Ok(two_int_arguments(call).map(|(a, b)| DexExecutionResult::Int(a ^ b))),
    },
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
];

// cite: libcore Integer.java#valueOf
// cite: libcore Long.java#valueOf
// cite: libcore Short.java#valueOf
// cite: libcore Byte.java#valueOf
// cite: libcore Float.java#valueOf, floatToRawIntBits, intBitsToFloat
// cite: libcore Double.java#valueOf, doubleToRawLongBits, longBitsToDouble
pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    (
        "Ljava/lang/Integer;",
        methods!["valueOf" "(I)Ljava/lang/Integer;" => integer_value_of],
    ),
    (
        "Ljava/lang/Long;",
        methods!["valueOf" "(J)Ljava/lang/Long;" => long_value_of],
    ),
    (
        "Ljava/lang/Short;",
        methods!["valueOf" "(S)Ljava/lang/Short;" => short_value_of],
    ),
    (
        "Ljava/lang/Byte;",
        methods!["valueOf" "(B)Ljava/lang/Byte;" => byte_value_of],
    ),
    (
        "Ljava/lang/Float;",
        methods![
            "valueOf" "(F)Ljava/lang/Float;" => float_value_of,
            "floatToRawIntBits" "(F)I" => float_to_raw_int_bits,
            "intBitsToFloat" "(I)F" => float_int_bits_to_float,
        ],
    ),
    (
        "Ljava/lang/Double;",
        methods![
            "valueOf" "(D)Ljava/lang/Double;" => double_value_of,
            "doubleToRawLongBits" "(D)J" => double_to_raw_long_bits,
            "longBitsToDouble" "(J)D" => double_to_raw_long_bits,
        ],
    ),
];

const fn box_value(
    type_descriptor: &'static str,
    read: InstanceFieldGetterFn,
) -> InstanceFieldSpec {
    InstanceFieldSpec {
        name: "value",
        type_descriptor,
        default: read,
        writable: true,
    }
}

const INT_VALUE: InstanceFieldGetterFn = |_, boxed| {
    Some(DexValue::Int(
        boxed_integer_reference_value(reference(boxed)?)? as i32,
    ))
};

// cite: libcore Integer.java#value
// cite: libcore Long.java#value
// cite: libcore Short.java#value
// cite: libcore Byte.java#value
// cite: libcore Float.java#value
// cite: libcore Double.java#value
pub(crate) const BOX_VALUES: &[(&str, InstanceFieldSpec)] = &[
    ("Ljava/lang/Integer;", box_value("I", INT_VALUE)),
    ("Ljava/lang/Short;", box_value("S", INT_VALUE)),
    ("Ljava/lang/Byte;", box_value("B", INT_VALUE)),
    (
        "Ljava/lang/Long;",
        box_value("J", |_, boxed| {
            boxed_integer_reference_value(reference(boxed)?).map(DexValue::Long)
        }),
    ),
    (
        "Ljava/lang/Float;",
        box_value("F", |_, boxed| {
            boxed_float_reference_value(reference(boxed)?).map(DexValue::Float)
        }),
    ),
    (
        "Ljava/lang/Double;",
        box_value("D", |_, boxed| {
            java_primitives::boxed_double_reference_value(reference(boxed)?).map(DexValue::Long)
        }),
    ),
];

// cite: libcore Boolean.java#compareTo
fn boolean_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([left, right]) = call.args() else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let value = |boxed: &DexValue| vm.call_java_method(boxed, "booleanValue", &[], "Z", &[], depth);
    Ok(match (value(left)?, value(right)?) {
        (DexValue::Int(left), DexValue::Int(right)) => Some(DexExecutionResult::Int(left - right)),
        _ => None,
    })
}

fn reference(value: &DexValue) -> Option<&str> {
    match value {
        DexValue::Reference(reference) => Some(reference),
        _ => None,
    }
}

// cite: libcore Boolean.java#Boolean, TYPE, TRUE, FALSE
// cite: libcore Character.java#Character, TYPE
// cite: libcore Void.java#Void, TYPE
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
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
fn primitive_class_c(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:C",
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

fn parsed_boolean(call: &FrameworkCall<'_>, index: usize) -> bool {
    call.arg(index)
        .and_then(|value| call.vm().string_text(value))
        .is_some_and(|text| text.eq_ignore_ascii_case("true"))
}

// cite: libcore Boolean.java#parseBoolean
fn boolean_parse_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parsed = parsed_boolean(call, 0);
    Ok(Some(DexExecutionResult::Int(i32::from(parsed))))
}

// cite: libcore Boolean.java#valueOf
fn boolean_value_of_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parsed = parsed_boolean(call, 0);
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

// cite: libcore Short.java#valueOf
fn short_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!("Ljava/lang/Short;:{}", *value as i16)),
    ))))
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

fn integer_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::integer_value_of(invocation).map(DexExecutionResult::Value))
}

fn long_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::long_value_of(invocation).map(DexExecutionResult::Value))
}

fn float_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::float_value_of(invocation).map(DexExecutionResult::Value))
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

fn double_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::double_value_of(invocation).map(DexExecutionResult::Value))
}

fn double_to_raw_long_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::double_to_raw_long_bits(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}
