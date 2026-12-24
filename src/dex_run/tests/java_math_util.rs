use super::super::*;
use super::helpers::*;

#[test]
fn builtin_uuid_random_uuid_returns_version_four_variant_ietf() {
    let program = DexProgram::new(Vec::new());
    let random_uuid = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "randomUUID".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/UUID;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    // cite: libcore UUID.java#randomUUID
    let Some(DexExecutionResult::Value(first)) = program.invoke_builtin_method(&random_uuid, None)
    else {
        panic!("UUID.randomUUID should return a UUID value");
    };
    let Some(DexExecutionResult::Value(second)) = program.invoke_builtin_method(&random_uuid, None)
    else {
        panic!("UUID.randomUUID should return a UUID value");
    };
    assert_ne!(first, second);

    let Some(DexExecutionResult::Value(DexValue::String(text))) =
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![first.clone()])))
    else {
        panic!("UUID.toString should return a string");
    };
    assert_eq!(text.len(), 36);
    assert_eq!(text.as_bytes()[14], b'4');
    assert!(matches!(text.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    let DexValue::Object(object) = first else {
        panic!("UUID.randomUUID should return a UUID object");
    };
    assert_eq!(object.class_descriptor.as_ref(), "Ljava/util/UUID;");
}

#[test]
fn builtin_uuid_from_string_parses_canonical_and_rejects_invalid() {
    // cite: libcore UUID.java#fromString, fromStringJava8, toString
    let program = DexProgram::new(Vec::new());
    let from_string = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "fromString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/UUID;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(parsed)) = program.invoke_builtin_method(
        &from_string,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "550E8400-e29b-41d4-a716-446655440000",
        ))])),
    ) else {
        panic!("UUID.fromString should parse valid UUID");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![parsed]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("550e8400-e29b-41d4-a716-446655440000")
        )))
    );

    let Some(DexExecutionResult::Throw(invalid_ex)) = program.invoke_builtin_method(
        &from_string,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "not-a-uuid",
        ))])),
    ) else {
        panic!("UUID.fromString should throw IllegalArgumentException on malformed input");
    };
    assert_eq!(
        value_class_descriptor(&invalid_ex),
        Some("Ljava/lang/IllegalArgumentException;")
    );
}

#[test]
fn builtin_big_decimal_zero_to_string_returns_zero() {
    let program = DexProgram::new(Vec::new());
    let zero_field = DexFieldId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        type_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "ZERO".to_owned(),
    };
    let one_field = DexFieldId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        type_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "ONE".to_owned(),
    };
    let ten_field = DexFieldId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        type_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "TEN".to_owned(),
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let float_value = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "floatValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let double_value = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "doubleValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "D".to_owned(),
            return_type: "D".to_owned(),
            parameters: Vec::new(),
        },
    };
    let int_value = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "intValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let value_of_double = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LD".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let constructor = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let int_constructor = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let double_constructor = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VD".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let big_decimal_big_integer_constructor = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/math/BigInteger;".to_owned()],
        },
    };
    let big_integer_constructor = DexMethodId {
        class_descriptor: "Ljava/math/BigInteger;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let big_integer_to_string = DexMethodId {
        class_descriptor: "Ljava/math/BigInteger;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let big_integer_value_of = DexMethodId {
        class_descriptor: "Ljava/math/BigInteger;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/math/BigInteger;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let big_integer_multiply = DexMethodId {
        class_descriptor: "Ljava/math/BigInteger;".to_owned(),
        name: "multiply".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/math/BigInteger;".to_owned(),
            parameters: vec!["Ljava/math/BigInteger;".to_owned()],
        },
    };
    let set_scale = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "setScale".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/math/RoundingMode;".to_owned()],
        },
    };
    let add = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["Ljava/math/BigDecimal;".to_owned()],
        },
    };
    let subtract = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "subtract".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["Ljava/math/BigDecimal;".to_owned()],
        },
    };
    let multiply = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "multiply".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["Ljava/math/BigDecimal;".to_owned()],
        },
    };
    let divide = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "divide".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["Ljava/math/BigDecimal;".to_owned()],
        },
    };
    let sqrt = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "sqrt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["Ljava/math/MathContext;".to_owned()],
        },
    };
    let pow = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "pow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/math/MathContext;".to_owned()],
        },
    };
    let compare_to = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "compareTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/math/BigDecimal;".to_owned()],
        },
    };
    let math_context_constructor = DexMethodId {
        class_descriptor: "Ljava/math/MathContext;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/math/RoundingMode;".to_owned()],
        },
    };
    let zero = DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:0"));
    let seven = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let seven_half = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let negative_two_quarter = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let one_point_two = DexValue::Object(DexObjectRef {
        id: 10,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let three_point_four_five = DexValue::Object(DexObjectRef {
        id: 11,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let multiply_left = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let multiply_right = DexValue::Object(DexObjectRef {
        id: 13,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let subtract_left = DexValue::Object(DexObjectRef {
        id: 14,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let subtract_right = DexValue::Object(DexObjectRef {
        id: 15,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let divide_left = DexValue::Object(DexObjectRef {
        id: 16,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let divide_right = DexValue::Object(DexObjectRef {
        id: 17,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let one = DexValue::Object(DexObjectRef {
        id: 18,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let three = DexValue::Object(DexObjectRef {
        id: 19,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let math_context = DexValue::Object(DexObjectRef {
        id: 20,
        class_descriptor: std::rc::Rc::from("Ljava/math/MathContext;"),
    });
    let square_root_nine = DexValue::Object(DexObjectRef {
        id: 21,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let square_root_two = DexValue::Object(DexObjectRef {
        id: 22,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let int_constructed = DexValue::Object(DexObjectRef {
        id: 23,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let double_constructed = DexValue::Object(DexObjectRef {
        id: 24,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let int_value_fraction = DexValue::Object(DexObjectRef {
        id: 25,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let int_value_overflow = DexValue::Object(DexObjectRef {
        id: 26,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let power_base = DexValue::Object(DexObjectRef {
        id: 27,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let big_integer = DexValue::Object(DexObjectRef {
        id: 28,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigInteger;"),
    });
    let big_decimal_from_big_integer = DexValue::Object(DexObjectRef {
        id: 29,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let rounded_scale = DexValue::Object(DexObjectRef {
        id: 30,
        class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
    });
    let half_even = DexValue::Reference(std::rc::Rc::from("Ljava/math/RoundingMode;.HALF_EVEN"));
    let half_even_field = DexFieldId {
        class_descriptor: "Ljava/math/RoundingMode;".to_owned(),
        type_descriptor: "Ljava/math/RoundingMode;".to_owned(),
        name: "HALF_EVEN".to_owned(),
    };
    let decimal64_field = DexFieldId {
        class_descriptor: "Ljava/math/MathContext;".to_owned(),
        type_descriptor: "Ljava/math/MathContext;".to_owned(),
        name: "DECIMAL64".to_owned(),
    };

    assert_eq!(bootstrap_static_field(&zero_field), Some(zero.clone()));
    assert_eq!(
        bootstrap_static_field(&one_field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/math/BigDecimal;:1"
        )))
    );
    assert_eq!(
        bootstrap_static_field(&ten_field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/math/BigDecimal;:10"
        )))
    );
    assert_eq!(
        bootstrap_static_field(&half_even_field),
        Some(half_even.clone())
    );
    assert_eq!(
        bootstrap_static_field(&decimal64_field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/math/MathContext;.DECIMAL64"
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![zero]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("0")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &math_context_constructor,
            Some(&test_invocation(vec![
                math_context.clone(),
                DexValue::Int(34),
                half_even.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .text
            .borrow()
            .math_context_values
            .get("object:20")
            .cloned(),
        Some(MathContextRuntimeValue {
            precision: 34,
            rounding_mode: "HALF_EVEN".to_owned(),
        })
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                seven.clone(),
                DexValue::String(std::rc::Rc::from("7"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![seven]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("7")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &int_constructor,
            Some(&test_invocation(vec![
                int_constructed.clone(),
                DexValue::Int(-42)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![int_constructed]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("-42")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &double_constructor,
            Some(&test_invocation(vec![
                double_constructed.clone(),
                DexValue::Long(0.1_f64.to_bits() as i64),
                DexValue::Long(0.1_f64.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![double_constructed]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("0.1000000000000000055511151231257827021181583404541015625")
        )))
    );
    let Some(DexExecutionResult::Value(value_of_decimal)) = program.invoke_builtin_method(
        &value_of_double,
        Some(&test_invocation(vec![
            DexValue::Long(8.0_f64.to_bits() as i64),
            DexValue::Long(8.0_f64.to_bits() as i64),
        ])),
    ) else {
        panic!("BigDecimal.valueOf should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![value_of_decimal]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("8.0")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &big_integer_constructor,
            Some(&test_invocation(vec![
                big_integer.clone(),
                DexValue::String(std::rc::Rc::from("+000120"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &big_integer_to_string,
            Some(&test_invocation(vec![big_integer.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("120")
        )))
    );
    let Some(DexExecutionResult::Value(value_of_big_integer)) = program.invoke_builtin_method(
        &big_integer_value_of,
        Some(&test_invocation(vec![
            DexValue::Long((-7_i64) as i64),
            DexValue::Long((-7_i64) as i64),
        ])),
    ) else {
        panic!("BigInteger.valueOf should return a BigInteger");
    };
    assert_eq!(
        program.invoke_builtin_method(
            &big_integer_to_string,
            Some(&test_invocation(vec![value_of_big_integer]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("-7")
        )))
    );
    let Some(DexExecutionResult::Value(value_of_ten)) = program.invoke_builtin_method(
        &big_integer_value_of,
        Some(&test_invocation(vec![
            DexValue::Long(10),
            DexValue::Long(10),
        ])),
    ) else {
        panic!("BigInteger.valueOf should return a BigInteger");
    };
    let Some(DexExecutionResult::Value(product)) = program.invoke_builtin_method(
        &big_integer_multiply,
        Some(&test_invocation(vec![big_integer.clone(), value_of_ten])),
    ) else {
        panic!("BigInteger.multiply should return a BigInteger");
    };
    assert_eq!(
        program.invoke_builtin_method(
            &big_integer_to_string,
            Some(&test_invocation(vec![product]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("1200")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &big_decimal_big_integer_constructor,
            Some(&test_invocation(vec![
                big_decimal_from_big_integer.clone(),
                big_integer
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &to_string,
            Some(&test_invocation(vec![big_decimal_from_big_integer]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("120")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                rounded_scale.clone(),
                DexValue::String(std::rc::Rc::from("2.675"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(rounded)) = program.invoke_builtin_method(
        &set_scale,
        Some(&test_invocation(vec![
            rounded_scale,
            DexValue::Int(2),
            half_even.clone(),
        ])),
    ) else {
        panic!("setScale should round and return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![rounded]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("2.68")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &float_value,
            Some(&test_invocation(vec![DexValue::Object(DexObjectRef {
                id: 7,
                class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
            })]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(7.0)))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &double_value,
            Some(&test_invocation(vec![DexValue::Object(DexObjectRef {
                id: 7,
                class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
            })]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            7.0_f64.to_bits() as i64
        )))
    );
    let Some(DexExecutionResult::Value(scaled)) = program.invoke_builtin_method(
        &set_scale,
        Some(&test_invocation(vec![
            DexValue::Object(DexObjectRef {
                id: 7,
                class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
            }),
            DexValue::Int(3),
            half_even,
        ])),
    ) else {
        panic!("setScale should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![scaled]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("7.000")
        )))
    );
    let Some(DexExecutionResult::Value(sum)) = program.invoke_builtin_method(
        &add,
        Some(&test_invocation(vec![
            DexValue::Object(DexObjectRef {
                id: 7,
                class_descriptor: std::rc::Rc::from("Ljava/math/BigDecimal;"),
            }),
            DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:0")),
        ])),
    ) else {
        panic!("add should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![sum]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("7")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                seven_half.clone(),
                DexValue::String(std::rc::Rc::from("7.50"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                negative_two_quarter.clone(),
                DexValue::String(std::rc::Rc::from("-2.25"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(sum)) = program.invoke_builtin_method(
        &add,
        Some(&test_invocation(vec![seven_half, negative_two_quarter])),
    ) else {
        panic!("add should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![sum]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("5.25")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                one_point_two.clone(),
                DexValue::String(std::rc::Rc::from("1.2"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                three_point_four_five.clone(),
                DexValue::String(std::rc::Rc::from("3.45"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(sum)) = program.invoke_builtin_method(
        &add,
        Some(&test_invocation(vec![one_point_two, three_point_four_five])),
    ) else {
        panic!("add should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![sum]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("4.65")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                multiply_left.clone(),
                DexValue::String(std::rc::Rc::from("7.50"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                multiply_right.clone(),
                DexValue::String(std::rc::Rc::from("-2.25"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(product)) = program.invoke_builtin_method(
        &multiply,
        Some(&test_invocation(vec![multiply_left, multiply_right])),
    ) else {
        panic!("multiply should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![product]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("-16.8750")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                subtract_left.clone(),
                DexValue::String(std::rc::Rc::from("7.50"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                subtract_right.clone(),
                DexValue::String(std::rc::Rc::from("2.25"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(difference)) = program.invoke_builtin_method(
        &subtract,
        Some(&test_invocation(vec![subtract_left, subtract_right])),
    ) else {
        panic!("subtract should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![difference]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("5.25")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                divide_left.clone(),
                DexValue::String(std::rc::Rc::from("8"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                divide_right.clone(),
                DexValue::String(std::rc::Rc::from("4"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(quotient)) = program.invoke_builtin_method(
        &divide,
        Some(&test_invocation(vec![divide_left, divide_right])),
    ) else {
        panic!("divide should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![quotient]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("2")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                one.clone(),
                DexValue::String(std::rc::Rc::from("1"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                three.clone(),
                DexValue::String(std::rc::Rc::from("3"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Throw(exception)) =
        program.invoke_builtin_method(&divide, Some(&test_invocation(vec![one, three])))
    else {
        panic!("1/3 has no exact quotient and should throw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/ArithmeticException;")
    );
    let divide_to_scale = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "divide".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLIL".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: vec![
                "Ljava/math/BigDecimal;".to_owned(),
                "I".to_owned(),
                "Ljava/math/RoundingMode;".to_owned(),
            ],
        },
    };
    let decimal =
        |value: &str| DexValue::Reference(format!("Ljava/math/BigDecimal;:{value}").into());
    let negate = DexMethodId {
        class_descriptor: "Ljava/math/BigDecimal;".to_owned(),
        name: "negate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/math/BigDecimal;".to_owned(),
            parameters: Vec::new(),
        },
    };
    // cite: libcore BigDecimal.java#negate
    for (value, expected) in [("5.20", "-5.20"), ("-5", "5"), ("0", "0")] {
        let Some(DexExecutionResult::Value(negated)) =
            program.invoke_builtin_method(&negate, Some(&test_invocation(vec![decimal(value)])))
        else {
            panic!("negate should return a BigDecimal");
        };
        assert_eq!(
            program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![negated]))),
            Some(DexExecutionResult::Value(DexValue::String(expected.into())))
        );
    }
    // cite: libcore BigDecimal.java#divide, divideAndRound, commonNeedIncrement
    for (dividend, divisor, scale, expected) in [
        ("1", "3", 10, "0.3333333333"),
        ("-2", "3", 2, "-0.67"),
        ("1", "8", 2, "0.12"),
        ("1.23456", "0.5", 3, "2.469"),
    ] {
        let Some(DexExecutionResult::Value(quotient)) = program.invoke_builtin_method(
            &divide_to_scale,
            Some(&test_invocation(vec![
                decimal(dividend),
                decimal(divisor),
                DexValue::Int(scale),
                DexValue::Reference("Ljava/math/RoundingMode;.HALF_DOWN".into()),
            ])),
        ) else {
            panic!("{dividend}/{divisor} should return a BigDecimal");
        };
        assert_eq!(
            program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![quotient]))),
            Some(DexExecutionResult::Value(DexValue::String(expected.into())))
        );
    }
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                square_root_nine.clone(),
                DexValue::String(std::rc::Rc::from("9"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(root)) = program.invoke_builtin_method(
        &sqrt,
        Some(&test_invocation(vec![
            square_root_nine,
            math_context.clone(),
        ])),
    ) else {
        panic!("sqrt should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![root]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("3")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                square_root_two.clone(),
                DexValue::String(std::rc::Rc::from("2"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(root)) = program.invoke_builtin_method(
        &sqrt,
        Some(&test_invocation(vec![
            square_root_two,
            math_context.clone(),
        ])),
    ) else {
        panic!("sqrt should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![root]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("1.414213562373095048801688724209698")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                power_base.clone(),
                DexValue::String(std::rc::Rc::from("2"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(power)) = program.invoke_builtin_method(
        &pow,
        Some(&test_invocation(vec![
            power_base,
            DexValue::Int(3),
            math_context,
        ])),
    ) else {
        panic!("pow should return a BigDecimal");
    };
    assert_eq!(
        program.invoke_builtin_method(&to_string, Some(&test_invocation(vec![power]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("8")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:7.5")),
                DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:7.50")),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:-2.25")),
                DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:0")),
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:8")),
                DexValue::Reference(std::rc::Rc::from("Ljava/math/BigDecimal;:7.999")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                int_value_fraction.clone(),
                DexValue::String(std::rc::Rc::from("-123.99"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&int_value, Some(&test_invocation(vec![int_value_fraction]))),
        Some(DexExecutionResult::Int(-123))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![
                int_value_overflow.clone(),
                DexValue::String(std::rc::Rc::from("2147483648"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&int_value, Some(&test_invocation(vec![int_value_overflow]))),
        Some(DexExecutionResult::Int(i32::MIN))
    );
}

#[test]
fn libcore_uuid_object_identity_compare_to_hashmap_and_json_quoting() {
    // cite: libcore UUID.java#fromString, equals, hashCode, compareTo, toString
    // cite: libcore HashMap.java#put, get
    // cite: libcore JSONStringer.java#value
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_builtin_method(&method, Some(&test_invocation(args)))
    };

    let Some(DexExecutionResult::Value(u1)) = invoke(
        "Ljava/util/UUID;",
        "fromString",
        "Ljava/util/UUID;",
        vec!["Ljava/lang/String;"],
        vec![DexValue::String(std::rc::Rc::from(
            "550e8400-e29b-41d4-a716-446655440000",
        ))],
    ) else {
        panic!("UUID.fromString failed");
    };
    let Some(DexExecutionResult::Value(u2)) = invoke(
        "Ljava/util/UUID;",
        "fromString",
        "Ljava/util/UUID;",
        vec!["Ljava/lang/String;"],
        vec![DexValue::String(std::rc::Rc::from(
            "550e8400-e29b-41d4-a716-446655440000",
        ))],
    ) else {
        panic!("UUID.fromString failed");
    };
    let Some(DexExecutionResult::Value(u_hi)) = invoke(
        "Ljava/util/UUID;",
        "fromString",
        "Ljava/util/UUID;",
        vec!["Ljava/lang/String;"],
        vec![DexValue::String(std::rc::Rc::from(
            "550e8400-e29b-41d4-a716-446655440001",
        ))],
    ) else {
        panic!("UUID.fromString failed");
    };

    assert_ne!(u1, u2);
    assert!(matches!(u1, DexValue::Object(_)));
    assert_eq!(
        invoke(
            "Ljava/lang/Object;",
            "equals",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![u1.clone(), u2.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    let h1 = invoke(
        "Ljava/lang/Object;",
        "hashCode",
        "I",
        vec![],
        vec![u1.clone()],
    );
    let h2 = invoke(
        "Ljava/util/UUID;",
        "hashCode",
        "I",
        vec![],
        vec![u2.clone()],
    );
    assert_eq!(h1, h2);
    assert_eq!(
        invoke(
            "Ljava/util/UUID;",
            "compareTo",
            "I",
            vec!["Ljava/util/UUID;"],
            vec![u1.clone(), u_hi.clone()]
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/UUID;",
            "compareTo",
            "I",
            vec!["Ljava/util/UUID;"],
            vec![u1.clone(), u2.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );

    let map = program.allocate_object("Ljava/util/HashMap;".to_owned());
    let _ = invoke(
        "Ljava/util/HashMap;",
        "<init>",
        "V",
        vec![],
        vec![map.clone()],
    );
    let _ = invoke(
        "Ljava/util/HashMap;",
        "put",
        "Ljava/lang/Object;",
        vec!["Ljava/lang/Object;", "Ljava/lang/Object;"],
        vec![
            map.clone(),
            u1.clone(),
            DexValue::String(std::rc::Rc::from("found")),
        ],
    );
    assert_eq!(
        invoke(
            "Ljava/util/HashMap;",
            "get",
            "Ljava/lang/Object;",
            vec!["Ljava/lang/Object;"],
            vec![map, u2]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("found")
        )))
    );

    let json = program.allocate_object("Lorg/json/JSONObject;".to_owned());
    let _ = invoke(
        "Lorg/json/JSONObject;",
        "<init>",
        "V",
        vec![],
        vec![json.clone()],
    );
    let _ = invoke(
        "Lorg/json/JSONObject;",
        "put",
        "Lorg/json/JSONObject;",
        vec!["Ljava/lang/String;", "Ljava/lang/Object;"],
        vec![json.clone(), DexValue::String(std::rc::Rc::from("id")), u1],
    );
    assert_eq!(
        invoke(
            "Lorg/json/JSONObject;",
            "toString",
            "Ljava/lang/String;",
            vec![],
            vec![json]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(r#"{"id":"550e8400-e29b-41d4-a716-446655440000"}"#)
        )))
    );
}

#[test]
fn libcore_stream_lazy_late_binding_close_and_priority_queue_remove() {
    // cite: libcore Arrays.java#stream
    // cite: libcore AbstractPipeline.java#close
    // cite: libcore ReferencePipeline.java#toArray, count
    // cite: libcore PriorityQueue.java#poll, peek
    // cite: libcore AbstractQueue.java#remove
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_builtin_method(&method, Some(&test_invocation(args)))
    };

    let arr = program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        vec![
            DexValue::String(std::rc::Rc::from("old")),
            DexValue::String(std::rc::Rc::from("b")),
        ],
    );
    let Some(DexExecutionResult::Value(stream)) = invoke(
        "Ljava/util/Arrays;",
        "stream",
        "Ljava/util/stream/Stream;",
        vec!["[Ljava/lang/Object;"],
        vec![arr.clone()],
    ) else {
        panic!("Arrays.stream failed");
    };
    let DexValue::Object(ref stream_obj) = stream else {
        panic!("Stream should be a concrete ReferencePipeline$Head object");
    };
    assert_eq!(
        stream_obj.class_descriptor.as_ref(),
        "Ljava/util/stream/ReferencePipeline$Head;"
    );
    program.array_set(&arr, 0, DexValue::String(std::rc::Rc::from("mutated")));
    let Some(DexExecutionResult::Value(out_arr)) = invoke(
        "Ljava/util/stream/Stream;",
        "toArray",
        "[Ljava/lang/Object;",
        vec![],
        vec![stream.clone()],
    ) else {
        panic!("Stream.toArray failed");
    };
    assert_eq!(
        program.array_to_vec(&out_arr),
        Some(vec![
            DexValue::String(std::rc::Rc::from("mutated")),
            DexValue::String(std::rc::Rc::from("b")),
        ])
    );
    assert!(matches!(
        invoke(
            "Ljava/util/stream/Stream;",
            "count",
            "J",
            vec![],
            vec![stream]
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let Some(DexExecutionResult::Value(closed_stream)) = invoke(
        "Ljava/util/Arrays;",
        "stream",
        "Ljava/util/stream/Stream;",
        vec!["[Ljava/lang/Object;"],
        vec![arr],
    ) else {
        panic!("Arrays.stream failed");
    };
    assert_eq!(
        invoke(
            "Ljava/util/stream/BaseStream;",
            "close",
            "V",
            vec![],
            vec![closed_stream.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(matches!(
        invoke(
            "Ljava/util/stream/Stream;",
            "count",
            "J",
            vec![],
            vec![closed_stream]
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let pq = program.allocate_object("Ljava/util/PriorityQueue;".to_owned());
    let _ = invoke(
        "Ljava/util/PriorityQueue;",
        "<init>",
        "V",
        vec![],
        vec![pq.clone()],
    );
    for word in ["charlie", "alpha", "bravo"] {
        assert_eq!(
            invoke(
                "Ljava/util/PriorityQueue;",
                "add",
                "Z",
                vec!["Ljava/lang/Object;"],
                vec![pq.clone(), DexValue::String(std::rc::Rc::from(word))]
            ),
            Some(DexExecutionResult::Int(1))
        );
    }
    assert_eq!(
        invoke(
            "Ljava/util/Queue;",
            "remove",
            "Ljava/lang/Object;",
            vec![],
            vec![pq.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("alpha")
        )))
    );
    assert_eq!(
        invoke(
            "Ljava/util/Queue;",
            "remove",
            "Ljava/lang/Object;",
            vec![],
            vec![pq.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("bravo")
        )))
    );
    assert_eq!(
        invoke(
            "Ljava/util/Queue;",
            "remove",
            "Ljava/lang/Object;",
            vec![],
            vec![pq.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("charlie")
        )))
    );
    assert!(matches!(
        invoke(
            "Ljava/util/Queue;",
            "remove",
            "Ljava/lang/Object;",
            vec![],
            vec![pq]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
}

#[test]
fn libcore_thread_pool_executor_shutdown_honors_abort_and_discard_policy() {
    // cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor, shutdown, reject, DiscardPolicy, AbortPolicy
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_builtin_method(&method, Some(&test_invocation(args)))
    };

    let tpe_abort = program.allocate_object("Ljava/util/concurrent/ThreadPoolExecutor;".to_owned());
    let queue = program.allocate_object("Ljava/util/concurrent/LinkedBlockingQueue;".to_owned());
    let task = program.allocate_object("Ljava/lang/Object;".to_owned());
    let _ = invoke(
        "Ljava/util/concurrent/ThreadPoolExecutor;",
        "shutdown",
        "V",
        vec![],
        vec![tpe_abort.clone()],
    );
    assert!(matches!(
        invoke(
            "Ljava/util/concurrent/ThreadPoolExecutor;",
            "execute",
            "V",
            vec!["Ljava/lang/Runnable;"],
            vec![tpe_abort, task.clone()]
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let tpe_discard =
        program.allocate_object("Ljava/util/concurrent/ThreadPoolExecutor;".to_owned());
    let discard = program
        .allocate_object("Ljava/util/concurrent/ThreadPoolExecutor$DiscardPolicy;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ThreadPoolExecutor;",
            "<init>",
            "V",
            vec![
                "I",
                "I",
                "J",
                "Ljava/util/concurrent/TimeUnit;",
                "Ljava/util/concurrent/BlockingQueue;",
                "Ljava/util/concurrent/RejectedExecutionHandler;",
            ],
            vec![
                tpe_discard.clone(),
                DexValue::Int(1),
                DexValue::Int(1),
                DexValue::Long(0),
                DexValue::Reference(std::rc::Rc::from(
                    "Ljava/util/concurrent/TimeUnit;.MILLISECONDS"
                )),
                queue,
                discard,
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    let _ = invoke(
        "Ljava/util/concurrent/ThreadPoolExecutor;",
        "shutdown",
        "V",
        vec![],
        vec![tpe_discard.clone()],
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ThreadPoolExecutor;",
            "execute",
            "V",
            vec!["Ljava/lang/Runnable;"],
            vec![tpe_discard, task]
        ),
        Some(DexExecutionResult::Void)
    );
}
