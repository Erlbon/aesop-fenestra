use super::super::*;
use super::helpers::*;

// cite: libcore FloatingDecimal.java#getBinaryToASCIIConverter, toJavaFormatString
#[test]
fn double_and_float_text_follows_the_java_exponent_rules() {
    let program = DexProgram::new(Vec::new());
    for (bits, expected) in [
        (0x0_u64, "0.0"),
        (0x8000_0000_0000_0000, "-0.0"),
        (0x3fb9_9999_9999_999a, "0.1"),
        (0x4163_12cf_e000_0000, "9999999.0"),
        (0x4163_12d0_0000_0000, "1.0E7"),
        (0x4202_a05f_2000_0000, "1.0E10"),
        (0x3f50_624d_d2f1_a9fc, "0.001"),
        (0x3f50_61e2_7327_3f09, "9.999E-4"),
        (0x3ee4_f8b5_88e3_68f1, "1.0E-5"),
        (0x44c5_2d02_c7e1_4af6, "1.9999999999999998E23"),
        (0x4340_0000_0000_0000, "9.007199254740992E15"),
        (0x3fd5_5555_5555_5555, "0.3333333333333333"),
        (0xc05e_dd2f_1a9f_be77, "-123.456"),
        (0x1, "4.9E-324"),
        (0x7fef_ffff_ffff_ffff, "1.7976931348623157E308"),
        (0x7ff8_0000_0000_0000, "NaN"),
        (0x7ff0_0000_0000_0000, "Infinity"),
        (0xfff0_0000_0000_0000, "-Infinity"),
    ] {
        let slots = wide_arguments(&[bits as i64]);
        let builder = program.allocate_object_descriptor("Ljava/lang/StringBuilder;");
        let mut append = vec![builder.clone()];
        append.extend(slots.clone());
        assert_eq!(
            call_builtin(
                &program,
                "Ljava/lang/String;",
                "valueOf(D)Ljava/lang/String;",
                slots
            ),
            string_outcome(expected)
        );
        call_builtin(
            &program,
            "Ljava/lang/StringBuilder;",
            "append(D)Ljava/lang/StringBuilder;",
            append,
        );
        assert_eq!(
            call_builtin(
                &program,
                "Ljava/lang/StringBuilder;",
                "toString()Ljava/lang/String;",
                vec![builder]
            ),
            string_outcome(expected)
        );
    }
    for (bits, expected) in [
        (0x8000_0000_u32, "-0.0"),
        (0x3dcc_cccd, "0.1"),
        (0x4b18_967f, "9999999.0"),
        (0x5015_02f9, "1.0E10"),
        (0x3a82_f0e1, "9.99E-4"),
        (0x4b80_0000, "1.6777216E7"),
        (0x3eaa_aaab, "0.33333334"),
        (0x1, "1.4E-45"),
        (0x0080_0000, "1.17549435E-38"),
        (0x7f7f_ffff, "3.4028235E38"),
        (0x7fc0_0000, "NaN"),
        (0xff80_0000, "-Infinity"),
    ] {
        assert_eq!(
            call_builtin(
                &program,
                "Ljava/lang/String;",
                "valueOf(F)Ljava/lang/String;",
                vec![DexValue::Float(f32::from_bits(bits))]
            ),
            string_outcome(expected)
        );
    }
}

// cite: libcore Integer.java#valueOf, decode, compareTo, equals
// cite: libcore Double.java#parseDouble
// cite: libcore Float.java#isFinite
// cite: libcore Boolean.java#compareTo
#[test]
fn numbers_boxed_by_the_engine_and_by_java_are_the_same_kind() {
    let program = DexProgram::new(Vec::new());
    let integer = "Ljava/lang/Integer;";
    let boxed = DexValue::Reference("Ljava/lang/Integer;:16".into());
    let made = program
        .fw()
        .new_java_object(integer, &["I"], &[DexValue::Int(16)], 0)
        .unwrap();
    let one = Some(DexExecutionResult::Int(1));

    let decoded = call_library(
        &program,
        integer,
        "decode(Ljava/lang/String;)Ljava/lang/Integer;",
        vec![string_value("0x10")],
    );
    assert_eq!(decoded, Some(DexExecutionResult::Value(boxed.clone())));
    for (left, right) in [(&boxed, &made), (&made, &boxed)] {
        assert_eq!(
            call(&program, left, "equals", &[OBJECT], "Z", &[right.clone()]),
            DexValue::Int(1)
        );
        assert_eq!(
            call(
                &program,
                left,
                "compareTo",
                &[integer],
                "I",
                &[right.clone()]
            ),
            DexValue::Int(0)
        );
        assert_eq!(text(&program, left), "16");
    }
    assert_eq!(
        call(
            &program,
            &DexValue::Reference("Ljava/lang/Long;:-7".into()),
            "intValue",
            &[],
            "I",
            &[]
        ),
        DexValue::Int(-7)
    );
    assert_eq!(
        call(
            &program,
            &DexValue::Reference("Ljava/lang/Boolean;:true".into()),
            "compareTo",
            &["Ljava/lang/Boolean;"],
            "I",
            &[DexValue::Reference("Ljava/lang/Boolean;:false".into())]
        ),
        DexValue::Int(1)
    );
    assert_eq!(
        call_library(
            &program,
            "Ljava/lang/Float;",
            "isFinite(F)Z",
            vec![DexValue::Float(1.5)]
        ),
        one
    );
    for (class, signature) in [
        ("Ljava/lang/Double;", "parseDouble(Ljava/lang/String;)D"),
        ("Ljava/lang/Integer;", "parseInt(Ljava/lang/String;)I"),
        (
            "Ljava/lang/Long;",
            "valueOf(Ljava/lang/String;)Ljava/lang/Long;",
        ),
    ] {
        assert_eq!(
            thrown_text(
                &program,
                call_library(&program, class, signature, vec![string_value("abc")])
            ),
            "java.lang.NumberFormatException: For input string: \"abc\"",
            "{class}"
        );
    }
}

// cite: libcore Character.java#digit, isJavaIdentifierStart, isJavaIdentifierPart
#[test]
fn character_functions_accept_supplementary_and_non_latin_code_points() {
    let program = DexProgram::new(Vec::new());
    let character = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, "Ljava/lang/Character;", signature, arguments)
    };
    for (code_point, radix, expected) in [
        (0x0667, 10, 7),
        (0x1d7d9, 10, 1),
        (0xff21, 16, 10),
        (0x5a, 36, 35),
        (0x39, 8, -1),
        (0x31, 37, -1),
    ] {
        assert_eq!(
            character(
                "digit(II)I",
                vec![DexValue::Int(code_point), DexValue::Int(radix)]
            ),
            Some(DexExecutionResult::Int(expected)),
            "{code_point:x}"
        );
    }
    for (code_point, start, part) in [(0x24, 1, 1), (0x31, 0, 1), (0x20, 0, 0), (0x1d400, 1, 1)] {
        assert_eq!(
            character("isJavaIdentifierStart(I)Z", vec![DexValue::Int(code_point)]),
            Some(DexExecutionResult::Int(start))
        );
        assert_eq!(
            character("isJavaIdentifierPart(I)Z", vec![DexValue::Int(code_point)]),
            Some(DexExecutionResult::Int(part))
        );
    }
}

#[test]
fn builtin_boolean_value_of_round_trips_boolean_value() {
    let program = DexProgram::new(Vec::new());
    let value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LZ".to_owned(),
            return_type: "Ljava/lang/Boolean;".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let boolean_value = DexMethodId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        name: "booleanValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let value_of_invocation = test_invocation(vec![DexValue::Int(1)]);
    let boolean_value_invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Boolean;:true",
    ))]);
    let true_field = DexFieldId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        type_descriptor: "Ljava/lang/Boolean;".to_owned(),
        name: "TRUE".to_owned(),
    };
    let false_field = DexFieldId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        type_descriptor: "Ljava/lang/Boolean;".to_owned(),
        name: "FALSE".to_owned(),
    };

    assert_eq!(
        program.invoke_method(&value_of, Some(&value_of_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Boolean;:true")
        )))
    );
    assert_eq!(
        program.invoke_method(&boolean_value, Some(&boolean_value_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        bootstrap_static_field(&true_field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Boolean;:true"
        )))
    );
    assert_eq!(
        bootstrap_static_field(&false_field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Boolean;:false"
        )))
    );
}

#[test]
fn builtin_integer_value_of_returns_boxed_integer_reference() {
    let program = DexProgram::new(Vec::new());
    let value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Integer;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let int_value = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "intValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let number_int_value = DexMethodId {
        class_descriptor: "Ljava/lang/Number;".to_owned(),
        name: "intValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let parse_int = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "parseInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let parse_int_with_radix = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "parseInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let to_hex_string = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "toHexString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Int(42)]);
    let int_value_invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Integer;:42",
    ))]);
    let parse_invocation = test_invocation(vec![DexValue::String(std::rc::Rc::from("-42"))]);
    let radix_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("2a")),
        DexValue::Int(16),
    ]);

    assert_eq!(
        program.invoke_method(&value_of, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Integer;:42")
        )))
    );
    assert_eq!(
        program.invoke_method(&int_value, Some(&int_value_invocation)),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        program.invoke_method(&number_int_value, Some(&int_value_invocation)),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        program.invoke_method(&parse_int, Some(&parse_invocation)),
        Some(DexExecutionResult::Int(-42))
    );
    assert_eq!(
        program.invoke_method(&parse_int_with_radix, Some(&radix_invocation)),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        program.invoke_method(
            &to_hex_string,
            Some(&test_invocation(vec![DexValue::Int(26)]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("1a")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &to_hex_string,
            Some(&test_invocation(vec![DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("0")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &to_hex_string,
            Some(&test_invocation(vec![DexValue::Int(-1)]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("ffffffff")
        )))
    );
}

#[test]
fn builtin_character_digit_uses_radix() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "digit".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Int('7' as i32),
                DexValue::Int(10)
            ]))
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Int('f' as i32),
                DexValue::Int(16)
            ]))
        ),
        Some(DexExecutionResult::Int(15))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Int('g' as i32),
                DexValue::Int(16)
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Int('7' as i32),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
}

#[test]
fn builtin_character_value_of_returns_boxed_character_reference() {
    let program = DexProgram::new(Vec::new());
    let value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LC".to_owned(),
            return_type: "Ljava/lang/Character;".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };
    let char_value = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "charValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "C".to_owned(),
            return_type: "C".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &value_of,
            Some(&test_invocation(vec![DexValue::Int('a' as i32)]))
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Character;:97")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &char_value,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Ljava/lang/Character;:97")
            )]))
        ),
        Some(DexExecutionResult::Int('a' as i32))
    );
    assert_eq!(
        program.invoke_method(&value_of, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        None
    );
    assert_eq!(
        program.invoke_method(
            &char_value,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Ljava/lang/Character;:65536")
            )]))
        ),
        None
    );
}

#[test]
fn builtin_character_code_point_at_reads_char_sequence_utf16_units() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "codePointAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned(), "I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("a\u{1f600}b")),
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Int('a' as i32))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("a\u{1f600}b")),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Int(0x1f600))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("a\u{1f600}b")),
                DexValue::Int(2),
            ]))
        ),
        Some(DexExecutionResult::Int(0xde00))
    );
    assert_eq!(
        thrown_class(program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("a\u{1f600}b")),
                DexValue::Int(4),
            ]))
        )),
        "Ljava/lang/StringIndexOutOfBoundsException;"
    );
    assert_eq!(
        thrown_class(program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Null, DexValue::Int(0)]))
        )),
        "Ljava/lang/NullPointerException;"
    );
}

#[test]
fn builtin_character_char_count_matches_java_supplementary_rule() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "charCount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0xffff)]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(0x10000)]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_character_is_digit_checks_decimal_chars() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "isDigit".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int('7' as i32)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int('.' as i32)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_character_is_whitespace_checks_space_chars() {
    let program = DexProgram::new(Vec::new());
    let whitespace = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "isWhitespace".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZC".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };
    let space_char = DexMethodId {
        class_descriptor: "Ljava/lang/Character;".to_owned(),
        name: "isSpaceChar".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZC".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &whitespace,
            Some(&test_invocation(vec![DexValue::Int(' ' as i32)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &whitespace,
            Some(&test_invocation(vec![DexValue::Int('a' as i32)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&whitespace, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &space_char,
            Some(&test_invocation(vec![DexValue::Int(0x2029)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &space_char,
            Some(&test_invocation(vec![DexValue::Int('\n' as i32)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_long_value_of_returns_boxed_long_reference() {
    let program = DexProgram::new(Vec::new());
    let value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/lang/Long;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Long(42), DexValue::Long(42)]);

    assert_eq!(
        program.invoke_method(&value_of, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Long;:42")
        )))
    );
}

#[test]
fn builtin_long_to_string_formats_radix_values() {
    let program = DexProgram::new(Vec::new());
    let decimal = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let radix = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJI".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["J".to_owned(), "I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &decimal,
            Some(&test_invocation(vec![
                DexValue::Long(-42),
                DexValue::Long(-42)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("-42")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &radix,
            Some(&test_invocation(vec![
                DexValue::Long(35),
                DexValue::Long(35),
                DexValue::Int(36)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("z")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &radix,
            Some(&test_invocation(vec![
                DexValue::Long(10),
                DexValue::Long(10),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("10")
        )))
    );
}

#[test]
fn builtin_float_value_of_returns_boxed_float_reference() {
    let program = DexProgram::new(Vec::new());
    let value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LF".to_owned(),
            return_type: "Ljava/lang/Float;".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let float_value = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "floatValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let number_float_value = DexMethodId {
        class_descriptor: "Ljava/lang/Number;".to_owned(),
        name: "floatValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let float_invocation = test_invocation(vec![DexValue::Float(1.5)]);
    let bits_invocation = test_invocation(vec![DexValue::Int(1.5_f32.to_bits() as i32)]);
    let boxed_value = DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Float;:{:08x}",
        1.5_f32.to_bits()
    )));
    let unbox_invocation = test_invocation(vec![boxed_value]);

    assert_eq!(
        program.invoke_method(&value_of, Some(&float_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!("Ljava/lang/Float;:{:08x}", 1.5_f32.to_bits()))
        )))
    );
    assert_eq!(
        program.invoke_method(&value_of, Some(&bits_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!("Ljava/lang/Float;:{:08x}", 1.5_f32.to_bits()))
        )))
    );
    assert_eq!(
        program.invoke_method(&float_value, Some(&unbox_invocation)),
        Some(DexExecutionResult::Value(DexValue::Float(1.5)))
    );
    assert_eq!(
        program.invoke_method(&number_float_value, Some(&unbox_invocation)),
        Some(DexExecutionResult::Value(DexValue::Float(1.5)))
    );
}

#[test]
fn builtin_long_get_long_returns_default_for_missing_property() {
    let program = DexProgram::new(Vec::new());
    let get_long = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "getLong".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLJ".to_owned(),
            return_type: "Ljava/lang/Long;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "J".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("aesopfenestra.missing.long")),
        DexValue::Long(1000),
        DexValue::Long(1000),
    ]);

    assert_eq!(
        program.invoke_method(&get_long, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Long;:1000")
        )))
    );
}

#[test]
fn builtin_long_long_value_unboxes_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "longValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Long;:1000",
    ))]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(1000)))
    );
}

// cite: art interpreter_common.h#FindMethodToCall
// cite: libcore SecureRandom.java#SecureRandom
#[test]
fn a_call_through_random_runs_the_secure_random_receiver() {
    let program = DexProgram::new(Vec::new());
    let next_int = DexMethodId {
        class_descriptor: "Ljava/util/Random;".to_owned(),
        name: "nextInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let draw = || {
        let random = program
            .fw()
            .allocate_object("Ljava/security/SecureRandom;".to_owned());
        program.invoke_method(&next_int, Some(&test_invocation(vec![random])))
    };
    let draws = [draw(), draw(), draw()];
    assert!(draws.iter().any(|drawn| *drawn != draws[0]));
}

const LOCALE: &str = "Ljava/util/Locale;";

fn answer(program: &DexProgram, receiver: &DexValue, name: &str, arguments: &[DexValue]) -> String {
    let parameters = vec![LOCALE; arguments.len()];
    match call(program, receiver, name, &parameters, STRING, arguments) {
        DexValue::String(text) => text.to_string(),
        other => panic!("{name} returned {other}"),
    }
}

// cite: libcore Locale.java#getDefault, initDefault, toLanguageTag
#[test]
fn the_default_locale_is_the_one_the_user_chose_in_the_system() {
    let program = DexProgram::new(Vec::new());
    let default = call_static(&program, LOCALE, "getDefault", &[], LOCALE, &[]);
    let system = crate::icu::default_locale_tag().unwrap_or_else(|| "en-US".to_owned());
    let expected = locale_value(&program, &system);
    assert_eq!(
        answer(&program, &default, "toLanguageTag", &[]),
        answer(&program, &expected, "toLanguageTag", &[])
    );
}

// cite: libcore Locale.java#setDefault, getDisplayLanguage, getDisplayCountry
#[test]
fn an_app_can_choose_its_own_default_language() {
    let program = DexProgram::new(Vec::new());
    set_default_locale(&program, "fr-FR");
    let default = call_static(&program, LOCALE, "getDefault", &[], LOCALE, &[]);
    assert_eq!(answer(&program, &default, "toString", &[]), "fr_FR");
    let american = locale_value(&program, "en-US");
    assert_eq!(
        answer(&program, &american, "getDisplayLanguage", &[]),
        "anglais"
    );
    assert_eq!(
        answer(&program, &american, "getDisplayCountry", &[]),
        "\u{c9}tats-Unis"
    );
}

// cite: libcore Locale.java#getDisplayLanguage, getDisplayCountry
#[test]
fn names_of_languages_and_countries_come_in_the_asked_language() {
    let program = DexProgram::new(Vec::new());
    for (tag, asked, expected_language, expected_country) in [
        ("de-DE", "nb-NO", "tysk", "Tyskland"),
        ("en-US", "de-DE", "Englisch", "Vereinigte Staaten"),
        ("nb-NO", "en-US", "Norwegian Bokm\u{e5}l", "Norway"),
    ] {
        let locale = locale_value(&program, tag);
        let asked = [locale_value(&program, asked)];
        assert_eq!(
            answer(&program, &locale, "getDisplayLanguage", &asked),
            expected_language
        );
        assert_eq!(
            answer(&program, &locale, "getDisplayCountry", &asked),
            expected_country
        );
    }
    let unknown = construct(&program, LOCALE, &[STRING], &[string_value("xx")]);
    let english = [locale_value(&program, "en")];
    assert_eq!(
        answer(&program, &unknown, "getDisplayLanguage", &english),
        "xx"
    );
}

// cite: libcore Locale.java#setDefault, getDefault
// cite: libcore Formatter.java#format
#[test]
fn numbers_are_written_in_the_language_the_app_chose() {
    let program = DexProgram::new(Vec::new());
    let write = |tag: &str| {
        set_default_locale(&program, tag);
        let number =
            DexValue::Reference(format!("Ljava/lang/Double;:{:x}", 1234.5f64.to_bits()).into());
        let values = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), vec![number]);
        let parameters = [STRING, "[Ljava/lang/Object;"];
        let arguments = [string_value("%,.2f"), values];
        match call_static(&program, STRING, "format", &parameters, STRING, &arguments) {
            DexValue::String(text) => text.to_string(),
            other => panic!("format returned {other}"),
        }
    };
    assert_eq!(write("en-US"), "1,234.50");
    assert_eq!(write("de-DE"), "1.234,50");
}

// cite: libcore Locale.java#Builder, setUnicodeLocaleKeyword, build
#[test]
fn a_locale_builder_makes_locales_with_extensions() {
    const BUILDER: &str = "Ljava/util/Locale$Builder;";
    let program = DexProgram::new(Vec::new());
    let builder = construct(&program, BUILDER, &[], &[]);
    let set = |name: &str, values: Vec<&str>| {
        let parameters = vec![STRING; values.len()];
        let values: Vec<_> = values.into_iter().map(string_value).collect();
        call(&program, &builder, name, &parameters, BUILDER, &values);
    };
    set("setLanguage", vec!["th"]);
    set("setRegion", vec!["TH"]);
    set("setUnicodeLocaleKeyword", vec!["ca", "buddhist"]);
    let locale = call(&program, &builder, "build", &[], LOCALE, &[]);
    assert_eq!(
        answer(&program, &locale, "toLanguageTag", &[]),
        "th-TH-u-ca-buddhist"
    );
}

#[test]
fn locales_answer_like_the_reference_library() {
    let program = DexProgram::new(Vec::new());
    let made = |language: &str, country: &str, variant: &str| {
        let parts = [language, country, variant].map(string_value);
        construct(&program, LOCALE, &[STRING; 3], &parts)
    };
    for (locale, text, tag, script) in [
        (locale_value(&program, "en-US"), "en_US", "en-US", ""),
        (
            made("JA", "jp", "JP"),
            "ja_JP_JP_#u-ca-japanese",
            "ja-JP-u-ca-japanese-x-lvariant-JP",
            "",
        ),
        (made("no", "NO", "NY"), "no_NO_NY", "nn-NO", ""),
        (
            locale_value(&program, "zh-Hant-TW"),
            "zh_TW_#Hant",
            "zh-Hant-TW",
            "Hant",
        ),
        (made("", "", ""), "", "und", ""),
    ] {
        assert_eq!(answer(&program, &locale, "toString", &[]), text);
        assert_eq!(answer(&program, &locale, "toLanguageTag", &[]), tag);
        assert_eq!(answer(&program, &locale, "getScript", &[]), script);
    }
}
fn number_format(program: &DexProgram, factory: &str, locale: &str) -> DexValue {
    call_static(
        program,
        "Ljava/text/NumberFormat;",
        factory,
        &["Ljava/util/Locale;"],
        "Ljava/text/NumberFormat;",
        &[locale_value(program, locale)],
    )
}

fn decimal_format(program: &DexProgram, pattern: &str) -> DexValue {
    let symbols_class = "Ljava/text/DecimalFormatSymbols;";
    let locale = "Ljava/util/Locale;";
    let symbols = construct(
        program,
        symbols_class,
        &[locale],
        &[locale_value(program, "en-US")],
    );
    let arguments = [string_value(pattern), symbols];
    let format = "Ljava/text/DecimalFormat;";
    construct(program, format, &[STRING, symbols_class], &arguments)
}

fn formatted(program: &DexProgram, format: &DexValue, number: f64) -> String {
    let number = [DexValue::Long(number.to_bits() as i64)];
    match call(program, format, "format", &["D"], STRING, &number) {
        DexValue::String(text) => text.to_string(),
        other => panic!("format returned {other}"),
    }
}

// cite: libcore NumberFormat.java#getNumberInstance, getCurrencyInstance, getPercentInstance, getIntegerInstance, format
// cite: libcore DecimalFormat.java#format, applyPattern, setRoundingMode, setMaximumFractionDigits, setCurrency, equals, clone
#[test]
fn numbers_are_written_the_way_of_the_locale_and_the_pattern() {
    let program = DexProgram::new(Vec::new());
    for (factory, locale, expected) in [
        ("getNumberInstance", "en-US", "-1,234.568"),
        ("getNumberInstance", "nb-NO", "\u{2212}1\u{a0}234,568"),
        ("getNumberInstance", "de-DE", "-1.234,568"),
        ("getIntegerInstance", "en-US", "-1,235"),
        ("getCurrencyInstance", "en-US", "-$1,234.57"),
        ("getPercentInstance", "en-US", "-123,457%"),
    ] {
        let format = number_format(&program, factory, locale);
        assert_eq!(formatted(&program, &format, -1234.5678), expected);
    }
    for (pattern, number, expected) in [
        ("0.00", 0.125, "0.12"),
        ("#.##", 2.0, "2"),
        ("#,##0.00;(#,##0.00)", -1234.5, "(1,234.50)"),
        ("0.###E0", 12345.0, "1.234E4"),
        ("00.0 'kg'", 7.25, "07.2 kg"),
        ("0", f64::NAN, "NaN"),
        ("0", f64::NEG_INFINITY, "-\u{221e}"),
        ("0.0", -0.0, "-0.0"),
    ] {
        let format = decimal_format(&program, pattern);
        assert_eq!(formatted(&program, &format, number), expected, "{pattern}");
    }

    let format = decimal_format(&program, "0.0");
    let copy = call(&program, &format, "clone", &[], "Ljava/lang/Object;", &[]);
    let is_equal = |other: &DexValue| {
        let other = std::slice::from_ref(other);
        call(
            &program,
            &format,
            "equals",
            &["Ljava/lang/Object;"],
            "Z",
            other,
        )
    };
    assert_eq!(is_equal(&copy), DexValue::Int(1));
    let digits = [DexValue::Int(3)];
    call(
        &program,
        &copy,
        "setMaximumFractionDigits",
        &["I"],
        "V",
        &digits,
    );
    let rounding = "Ljava/math/RoundingMode;";
    let up = program
        .fw()
        .java_static_field(rounding, "UP", rounding, 0)
        .unwrap();
    call(&program, &copy, "setRoundingMode", &[rounding], "V", &[up]);
    assert_eq!(is_equal(&copy), DexValue::Int(0));
    assert_eq!(formatted(&program, &copy, 1.00001), "1.001");
    assert_eq!(formatted(&program, &format, 1.00001), "1.0");

    let code = [string_value("NOK")];
    let currency = "Ljava/util/Currency;";
    let krone = call_static(
        &program,
        currency,
        "getInstance",
        &[STRING],
        currency,
        &code,
    );
    let format = number_format(&program, "getCurrencyInstance", "en-US");
    call(&program, &format, "setCurrency", &[currency], "V", &[krone]);
    assert_eq!(formatted(&program, &format, 12.5), "NOK12.50");

    let malformed = call_library(
        &program,
        "Ljava/text/DecimalFormat;",
        "applyPattern(Ljava/lang/String;)V",
        vec![format, string_value("0.0.0")],
    );
    assert_eq!(
        thrown_class(malformed),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: libcore NumberFormat.java#parse
// cite: libcore DecimalFormat.java#parse, format, formatToCharacterIterator
// cite: libcore FieldPosition.java#getBeginIndex, getEndIndex
#[test]
fn numbers_are_read_back_and_their_parts_are_found() {
    let program = DexProgram::new(Vec::new());
    let parse = |format: &DexValue, source: &str| {
        let source = [string_value(source)];
        let parsed = program
            .fw()
            .try_java_method(format, "parse", &[STRING], "Ljava/lang/Number;", &source, 0)
            .unwrap();
        parsed.map(|number| {
            let class = value_class_descriptor(&number).unwrap().to_owned();
            (class, text(&program, &number))
        })
    };
    let read = |class: &str, text: &str| (format!("Ljava/lang/{class};"), text.to_owned());
    let norwegian = number_format(&program, "getNumberInstance", "nb-NO");
    let parsed = parse(&norwegian, "1\u{a0}234,5 kr").unwrap();
    assert_eq!(parsed, read("Double", "1234.5"));
    let american = decimal_format(&program, "#,##0.###");
    for (source, class, expected) in [
        ("1,234", "Long", "1234"),
        ("-0", "Double", "-0.0"),
        ("0.5x", "Double", "0.5"),
    ] {
        assert_eq!(parse(&american, source).unwrap(), read(class, expected));
    }
    assert_eq!(
        thrown_class(parse(&american, "abc").err()),
        "Ljava/text/ParseException;"
    );
    call(
        &program,
        &american,
        "setParseBigDecimal",
        &["Z"],
        "V",
        &[DexValue::Int(1)],
    );
    let digits = "12345678901234567890.123456789";
    let parsed = parse(&american, digits).unwrap();
    assert_eq!(parsed, (BIG_DECIMAL.to_owned(), digits.to_owned()));

    let buffer = construct(
        &program,
        "Ljava/lang/StringBuffer;",
        &[STRING],
        &strings(&["= "]),
    );
    let field_position = "Ljava/text/FieldPosition;";
    let position = construct(&program, field_position, &["I"], &[DexValue::Int(1)]);
    let mut arguments = vec![number(&program, BIG_DECIMAL, "1234.25"), buffer.clone()];
    arguments.push(position.clone());
    let parameters = [
        "Ljava/lang/Object;",
        "Ljava/lang/StringBuffer;",
        field_position,
    ];
    let buffer_class = "Ljava/lang/StringBuffer;";
    call(
        &program,
        &american,
        "format",
        &parameters,
        buffer_class,
        &arguments,
    );
    assert_eq!(text(&program, &buffer), "= 1,234.25");
    let bounds =
        ["getBeginIndex", "getEndIndex"].map(|name| call(&program, &position, name, &[], "I", &[]));
    assert_eq!(bounds, [DexValue::Int(8), DexValue::Int(10)]);

    let iterator_class = "Ljava/text/AttributedCharacterIterator;";
    let iterator = call(
        &program,
        &american,
        "formatToCharacterIterator",
        &["Ljava/lang/Object;"],
        iterator_class,
        &arguments[..1],
    );
    let keys = call(
        &program,
        &iterator,
        "getAllAttributeKeys",
        &[],
        "Ljava/util/Set;",
        &[],
    );
    let mut names: Vec<String> = contents(&program, &keys)
        .iter()
        .map(|key| text(&program, key))
        .collect();
    names.sort();
    let field = |name: &str| format!("java.text.NumberFormat$Field({name})");
    assert_eq!(
        names,
        [
            "decimal separator",
            "fraction",
            "grouping separator",
            "integer"
        ]
        .map(field)
    );
}

#[test]
fn static_fields_read_by_the_library_exist_with_their_types() {
    let registry = crate::framework::FrameworkRegistry::global();
    for class in ["Boolean", "Character", "Void"] {
        assert_eq!(
            registry.static_field_type(&format!("Ljava/lang/{class};"), "TYPE"),
            Some("Ljava/lang/Class;"),
            "{class}.TYPE"
        );
    }
    for (class, names) in [
        ("Ljava/lang/Boolean;", &["TRUE", "FALSE"][..]),
        ("Ljava/nio/ByteOrder;", &["BIG_ENDIAN", "LITTLE_ENDIAN"][..]),
        ("Lsun/misc/Unsafe;", &["theUnsafe"][..]),
        ("Ljdk/internal/misc/Unsafe;", &["theUnsafe"][..]),
    ] {
        for name in names {
            assert_eq!(
                registry.static_field_type(class, name),
                Some(class),
                "{class}.{name}"
            );
        }
    }
    for (class, name, field_type) in [
        ("Ljava/lang/System;", "out", "Ljava/io/PrintStream;"),
        ("Ljava/lang/System;", "err", "Ljava/io/PrintStream;"),
        (
            "Ljava/nio/charset/StandardCharsets;",
            "ISO_8859_1",
            "Ljava/nio/charset/Charset;",
        ),
        (
            "Ljava/nio/charset/StandardCharsets;",
            "UTF_8",
            "Ljava/nio/charset/Charset;",
        ),
    ] {
        assert_eq!(
            registry.static_field_type(class, name),
            Some(field_type),
            "{class}.{name}"
        );
    }
    for (class, count) in [("Ljava/lang/Thread$State;", 6)] {
        assert_eq!(registry.enum_constants(class).map(<[_]>::len), Some(count));
    }
}

// cite: libcore SimpleDateFormat.java#subFormat, subParse, subParseZoneString
// cite: libcore DateFormat.java#getDateTimeInstance, setTimeZone, format, parse
#[test]
fn dates_are_written_and_read_in_their_time_zone_and_language() {
    const FORMAT: &str = "Ljava/text/SimpleDateFormat;";
    const DATE: &str = "Ljava/util/Date;";
    const ZONE: &str = "Ljava/util/TimeZone;";
    const LOCALE: &str = "Ljava/util/Locale;";
    let program = DexProgram::new(Vec::new());
    let summer = 1_751_373_296_789;
    let winter = 1_735_734_896_789;
    let in_zone = |format: &DexValue, zone: &str| {
        let zone = [string_value(zone)];
        let zone = call_static(&program, ZONE, "getTimeZone", &[STRING], ZONE, &zone);
        call(&program, format, "setTimeZone", &[ZONE], "V", &[zone]);
    };
    let format = |pattern: &str, locale: &str, zone: &str| {
        let arguments = [string_value(pattern), locale_value(&program, locale)];
        let format = construct(&program, FORMAT, &[STRING, LOCALE], &arguments);
        in_zone(&format, zone);
        format
    };
    let written = |format: &DexValue, millis: i64| {
        let date = [construct(&program, DATE, &["J"], &[DexValue::Long(millis)])];
        match call(&program, format, "format", &[DATE], STRING, &date) {
            DexValue::String(text) => text.to_string(),
            other => panic!("format returned {other}"),
        }
    };
    for (pattern, locale, zone, millis, expected) in [
        (
            "yyyy-MM-dd'T'HH:mm:ss.SSSZ",
            "en-US",
            "UTC",
            summer,
            "2025-07-01T12:34:56.789+0000",
        ),
        (
            "yyyy-MM-dd HH:mm XXX",
            "en-US",
            "Europe/Oslo",
            summer,
            "2025-07-01 14:34 +02:00",
        ),
        (
            "yyyy-MM-dd HH:mm XXX",
            "en-US",
            "Europe/Oslo",
            winter,
            "2025-01-01 13:34 +01:00",
        ),
        (
            "h:mm a z",
            "en-US",
            "America/New_York",
            summer,
            "8:34 AM EDT",
        ),
        (
            "h:mm a z",
            "en-US",
            "America/New_York",
            winter,
            "7:34 AM EST",
        ),
        ("HH:mm z", "en-US", "Europe/Oslo", summer, "14:34 GMT+02:00"),
        (
            "EEEE d. MMMM yyyy HH:mm z",
            "nb-NO",
            "Europe/Oslo",
            summer,
            "tirsdag 1. juli 2025 14:34 CEST",
        ),
        (
            "EEE, MMM d, ''yy zzzz",
            "en-US",
            "Asia/Tokyo",
            summer,
            "Tue, Jul 1, '25 Japan Standard Time",
        ),
        ("D w k", "nb-NO", "UTC", winter, "1 1 12"),
    ] {
        let format = format(pattern, locale, zone);
        assert_eq!(written(&format, millis), expected, "{pattern}");
    }

    let read = |format: &DexValue, text: &str| {
        let text = [string_value(text)];
        program
            .fw()
            .try_java_method(format, "parse", &[STRING], DATE, &text, 0)
            .unwrap()
            .map(|date| call(&program, &date, "getTime", &[], "J", &[]))
    };
    for (pattern, locale, zone, text) in [
        (
            "yyyy-MM-dd HH:mm:ss",
            "en-US",
            "Europe/Oslo",
            "2025-07-01 14:34:56",
        ),
        (
            "yyyy-MM-dd'T'HH:mm:ssX",
            "en-US",
            "UTC",
            "2025-07-01T09:34:56-03",
        ),
        (
            "EEE, d MMM yyyy HH:mm:ss z",
            "en-US",
            "UTC",
            "Tue, 1 Jul 2025 12:34:56 GMT",
        ),
        (
            "EEE, d MMM yyyy HH:mm:ss z",
            "en-US",
            "UTC",
            "Tue, 1 Jul 2025 05:34:56 PDT",
        ),
        (
            "d. MMMM yyyy HH:mm:ss z",
            "nb-NO",
            "Europe/Oslo",
            "1. juli 2025 14:34:56 CEST",
        ),
        (
            "d. MMMM yyyy HH:mm:ss zzzz",
            "nb-NO",
            "UTC",
            "1. juli 2025 14:34:56 sentraleuropeisk sommertid",
        ),
    ] {
        let format = format(pattern, locale, zone);
        assert_eq!(
            read(&format, text),
            Ok(DexValue::Long(summer - 789)),
            "{text}"
        );
    }
    set_default_zone(&program, "Asia/Tokyo");
    let own = construct(&program, FORMAT, &[STRING], &[string_value("H:mm")]);
    let android = call_static(
        &program,
        "Landroid/text/format/DateFormat;",
        "format",
        &["Ljava/lang/CharSequence;", "J"],
        "Ljava/lang/CharSequence;",
        &[string_value("H:mm"), DexValue::Long(summer)],
    );
    assert_eq!(written(&own, summer), "21:34");
    assert_eq!(android, string_value("21:34"));

    let day = format("yyyy-MM-dd", "en-US", "UTC");
    assert_eq!(
        thrown_class(read(&day, "yesterday").err()),
        "Ljava/text/ParseException;"
    );

    const DATE_FORMAT: &str = "Ljava/text/DateFormat;";
    for (locale, expected) in [
        ("en-US", "Jul 1, 2025 2:34 PM"),
        ("nb-NO", "1. jul. 2025 14:34"),
        ("de-DE", "01.07.2025 14:34"),
    ] {
        let (medium, short) = (DexValue::Int(2), DexValue::Int(3));
        let format = call_static(
            &program,
            DATE_FORMAT,
            "getDateTimeInstance",
            &["I", "I", LOCALE],
            DATE_FORMAT,
            &[medium, short, locale_value(&program, locale)],
        );
        in_zone(&format, "Europe/Oslo");
        assert_eq!(written(&format, summer), expected);
    }
}

// cite: libcore MessageFormat.java#format
#[test]
fn messages_take_numbers_choices_and_texts() {
    let program = DexProgram::new(Vec::new());
    set_default_locale(&program, "en-US");
    let boxed = |value: i32| DexValue::Reference(format!("Ljava/lang/Integer;:{value}").into());
    let message = |count: i32| {
        let pattern = "{1} has {0,choice,0#no files|1#one file|1<{0,number,integer} files}''s";
        let arguments = vec![boxed(count), string_value("Disk")];
        let arguments = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), arguments);
        call_static(
            &program,
            "Ljava/text/MessageFormat;",
            "format",
            &[STRING, "[Ljava/lang/Object;"],
            STRING,
            &[string_value(pattern), arguments],
        )
    };
    assert_eq!(message(0), string_value("Disk has no files's"));
    assert_eq!(message(1), string_value("Disk has one file's"));
    assert_eq!(message(1234), string_value("Disk has 1,234 files's"));
}

// cite: libcore Collator.java#getInstance, setStrength
// cite: libcore RuleBasedCollator.java#compare, getCollationKey
#[test]
fn collators_sort_each_language_by_its_own_rules() {
    if !crate::icu::is_available() {
        return;
    }
    const COLLATOR: &str = "Ljava/text/Collator;";
    const KEY: &str = "Ljava/text/CollationKey;";
    let program = DexProgram::new(Vec::new());
    let collator = |tag: &str| {
        let locale = [locale_value(&program, tag)];
        call_static(
            &program,
            COLLATOR,
            "getInstance",
            &[LOCALE],
            COLLATOR,
            &locale,
        )
    };
    let order = |collator: &DexValue, first: &str, second: &str| {
        let words = [string_value(first), string_value(second)];
        match call(
            &program,
            collator,
            "compare",
            &[STRING, STRING],
            "I",
            &words,
        ) {
            DexValue::Int(order) => order.signum(),
            other => panic!("compare returned {other}"),
        }
    };
    let norwegian = collator("nb-NO");
    assert_eq!(order(&norwegian, "z", "\u{e5}"), -1);
    assert_eq!(order(&norwegian, "\u{f8}", "\u{e5}"), -1);
    assert_eq!(order(&norwegian, "\u{e5}", "\u{f8}"), 1);

    let english = collator("en-US");
    assert_eq!(order(&english, "a", "A"), -1);
    assert_eq!(order(&english, "\u{e9}", "e"), 1);
    call(
        &program,
        &english,
        "setStrength",
        &["I"],
        "V",
        &[DexValue::Int(0)],
    );
    assert_eq!(order(&english, "a", "A"), 0);
    assert_eq!(order(&english, "\u{e9}", "e"), 0);

    let tertiary = collator("en-US");
    let words = ["b", "a", "B", "\u{e9}", "e", "z"];
    for first in words {
        for second in words {
            let keys = [first, second].map(|word| {
                call(
                    &program,
                    &tertiary,
                    "getCollationKey",
                    &[STRING],
                    KEY,
                    &[string_value(word)],
                )
            });
            let compared = call(&program, &keys[0], "compareTo", &[KEY], "I", &keys[1..]);
            assert_eq!(
                compared,
                DexValue::Int(order(&tertiary, first, second)),
                "{first} {second}"
            );
        }
    }

    const ITERATOR: &str = "Ljava/text/CollationElementIterator;";
    let iterator = call(
        &program,
        &tertiary,
        "getCollationElementIterator",
        &[STRING],
        ITERATOR,
        &[string_value("abc")],
    );
    let primaries = [0; 3].map(|_| {
        let DexValue::Int(element) = call(&program, &iterator, "next", &[], "I", &[]) else {
            panic!("next did not answer an int");
        };
        match call_static(
            &program,
            ITERATOR,
            "primaryOrder",
            &["I"],
            "I",
            &[DexValue::Int(element)],
        ) {
            DexValue::Int(primary) => primary,
            other => panic!("primaryOrder returned {other}"),
        }
    });
    assert!(primaries[0] < primaries[1] && primaries[1] < primaries[2]);
    assert_eq!(
        call(&program, &iterator, "next", &[], "I", &[]),
        DexValue::Int(-1)
    );

    let bad_rules = program.fw().try_new_java_object(
        "Ljava/text/RuleBasedCollator;",
        &[STRING],
        &[string_value("[nonsense]")],
        0,
    );
    let Err(thrown) = bad_rules.expect("no engine error") else {
        panic!("bad rules were accepted");
    };
    assert!(thrown_text(&program, Some(thrown)).starts_with("java.text.ParseException"));
}
