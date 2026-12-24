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
        for (class, signature) in [
            ("Ljava/lang/Double;", "toString(D)Ljava/lang/String;"),
            ("Ljava/lang/String;", "valueOf(D)Ljava/lang/String;"),
        ] {
            assert_eq!(
                call_builtin(&program, class, signature, slots.clone()),
                string_outcome(expected),
                "{class}"
            );
        }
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
        for class in ["Ljava/lang/Float;", "Ljava/lang/String;"] {
            let name = if class.contains("Float") {
                "toString"
            } else {
                "valueOf"
            };
            assert_eq!(
                call_builtin(
                    &program,
                    class,
                    &format!("{name}(F)Ljava/lang/String;"),
                    vec![DexValue::Float(f32::from_bits(bits))]
                ),
                string_outcome(expected)
            );
        }
    }
}

// cite: libcore Integer.java#parseInt, compareUnsigned
// cite: libcore Long.java#parseLong, decode, divideUnsigned, toHexString
// cite: libcore NumberFormatException.java#forInputString, forCharSequence
// cite: libcore Short.java#parseShort
// cite: libcore Byte.java#parseByte
#[test]
fn integer_parsing_and_unsigned_functions_follow_libcore() {
    let program = DexProgram::new(Vec::new());
    let int = |value: i32| Some(DexExecutionResult::Int(value));
    let long = |value: i64| Some(DexExecutionResult::Value(DexValue::Long(value)));
    let parse = |class: &str, signature: &str, text: &str, radix: i32| {
        call_builtin(
            &program,
            class,
            signature,
            vec![string_value(text), DexValue::Int(radix)],
        )
    };
    let integer = "Ljava/lang/Integer;";
    let long_class = "Ljava/lang/Long;";
    let parse_int = "parseInt(Ljava/lang/String;I)I";
    let parse_long = "parseLong(Ljava/lang/String;I)J";

    assert_eq!(parse(integer, parse_int, "-80000000", 16), int(i32::MIN));
    assert_eq!(parse(integer, parse_int, "+7", 10), int(7));
    assert_eq!(
        parse(long_class, parse_long, "-9223372036854775808", 10),
        long(i64::MIN)
    );
    for (outcome, expected) in [
        (
            parse(integer, parse_int, "80000000", 16),
            "For input string: \"80000000\" under radix 16",
        ),
        (
            parse(integer, parse_int, "2147483648", 10),
            "For input string: \"2147483648\"",
        ),
        (parse(integer, parse_int, "", 10), "For input string: \"\""),
        (
            parse(long_class, parse_long, "9223372036854775808", 10),
            "For input string: \"9223372036854775808\"",
        ),
        (
            parse(
                "Ljava/lang/Byte;",
                "parseByte(Ljava/lang/String;I)B",
                "128",
                10,
            ),
            "Value out of range. Value:\"128\" Radix:10",
        ),
        (
            parse(
                "Ljava/lang/Short;",
                "parseShort(Ljava/lang/String;I)S",
                "-32769",
                10,
            ),
            "Value out of range. Value:\"-32769\" Radix:10",
        ),
    ] {
        assert_eq!(
            thrown_text(&program, outcome),
            format!("java.lang.NumberFormatException: {expected}")
        );
    }
    assert_eq!(
        call_builtin(
            &program,
            long_class,
            "parseLong(Ljava/lang/CharSequence;III)J",
            vec![
                string_value("ab-42cd"),
                DexValue::Int(2),
                DexValue::Int(5),
                DexValue::Int(10)
            ]
        ),
        long(-42)
    );
    assert_eq!(
        call_builtin(
            &program,
            long_class,
            "decode(Ljava/lang/String;)Ljava/lang/Long;",
            vec![string_value("-0x8000000000000000")]
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Long;:-9223372036854775808")
        )))
    );
    assert_eq!(
        call_builtin(
            &program,
            long_class,
            "divideUnsigned(JJ)J",
            wide_arguments(&[-1, 10])
        ),
        long(1_844_674_407_370_955_161)
    );
    assert_eq!(
        call_builtin(
            &program,
            long_class,
            "toHexString(J)Ljava/lang/String;",
            wide_arguments(&[-2])
        ),
        string_outcome("fffffffffffffffe")
    );
    let pair = |first: i32, second: i32| vec![DexValue::Int(first), DexValue::Int(second)];
    assert_eq!(
        call_builtin(&program, integer, "compareUnsigned(II)I", pair(-1, 1)),
        int(1)
    );
    assert_eq!(
        call_builtin(
            &program,
            "Ljava/lang/Byte;",
            "compareUnsigned(BB)I",
            pair(-1, 1)
        ),
        int(254)
    );
    assert_eq!(
        call_builtin(
            &program,
            integer,
            "numberOfTrailingZeros(I)I",
            vec![DexValue::Int(0)]
        ),
        int(32)
    );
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
fn builtin_integer_constructor_stores_real_object_value() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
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
    let object = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Integer;"),
    });
    let value_field = DexFieldId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "value".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![object.clone(), DexValue::Int(42)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&object, &value_field),
        Some(DexValue::Int(42))
    );
    assert_eq!(
        program.invoke_method(&number_int_value, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Int(42))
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
fn builtin_long_constructor_stores_object_value() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let long_value = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "longValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let boxed = DexValue::Object(DexObjectRef {
        id: 91,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Long;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                boxed.clone(),
                DexValue::Long(77),
                DexValue::Long(77)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&long_value, Some(&test_invocation(vec![boxed]))),
        Some(DexExecutionResult::Value(DexValue::Long(77)))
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
fn builtin_float_constructor_stores_real_object_value() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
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
    let object = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Float;"),
    });
    let value_field = DexFieldId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: "value".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                object.clone(),
                DexValue::Int(1.5_f32.to_bits() as i32)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&object, &value_field),
        Some(DexValue::Float(1.5))
    );
    assert_eq!(
        program.invoke_method(&number_float_value, Some(&test_invocation(vec![object]))),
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

#[test]
fn decodes_java_long_property_values() {
    assert_eq!(decode_java_long("42"), Ok(42));
    assert_eq!(decode_java_long("0x2a"), Ok(42));
    assert_eq!(decode_java_long("#2a"), Ok(42));
    assert_eq!(decode_java_long("052"), Ok(42));
    assert_eq!(decode_java_long("-42"), Ok(-42));
}

#[test]
fn builtin_locale_get_default_returns_bootstrap_locale() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Locale;".to_owned(),
        name: "getDefault".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Locale;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/util/Locale;:default")
        )))
    );
}

#[test]
fn builtin_locale_for_language_tag_returns_tagged_locale() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Locale;".to_owned(),
        name: "forLanguageTag".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/Locale;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::String(std::rc::Rc::from("en-US"))]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/util/Locale;:en-US")
        )))
    );
}

#[test]
fn builtin_locale_get_country_returns_bootstrap_country() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Locale;".to_owned(),
        name: "getCountry".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:default",
    ))]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("US")
        )))
    );
}

#[test]
fn builtin_locale_get_display_language_returns_bootstrap_language() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Locale;".to_owned(),
        name: "getDisplayLanguage".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Locale;:default",
    ))]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("English")
        )))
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

// cite: libcore Locale.java#getInstance, getVariant, hasExtensions, getUnicodeLocaleType, hashCode, toString, equals
// cite: libcore BaseLocale.java#getInstance, hashCode
#[test]
fn locales_answer_like_the_reference_library() {
    let program = DexProgram::new(Vec::new());
    let locale_call = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, "Ljava/util/Locale;", signature, arguments)
    };
    let created = |outcome: Option<DexExecutionResult>| match outcome {
        Some(DexExecutionResult::Value(locale)) => locale,
        other => panic!("no locale: {other:?}"),
    };
    let tagged = |tag: &str| {
        created(locale_call(
            "forLanguageTag(Ljava/lang/String;)Ljava/util/Locale;",
            vec![string_value(tag)],
        ))
    };
    let instance = |language: &str, country: &str, variant: &str| {
        created(locale_call(
            "getInstance(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/util/Locale;",
            [language, country, variant].map(string_value).to_vec(),
        ))
    };
    let string_type = "Ljava/lang/String;";
    for (locale, text, language, variant, extensions, hash, calendar) in [
        (tagged("en-US"), "en_US", "en", "", 0, 96_636_889, None),
        (
            instance("JA", "jp", "JP"),
            "ja_JP_JP_#u-ca-japanese",
            "ja",
            "JP",
            1,
            1_703_425_729,
            Some("japanese"),
        ),
        (
            instance("no", "NO", "NY"),
            "no_NO_NY",
            "no",
            "NY",
            0,
            104_974_025,
            None,
        ),
        (
            tagged("zh-Hant-TW"),
            "zh_TW_#Hant",
            "zh",
            "",
            0,
            -2_024_847_154,
            None,
        ),
        (
            tagged("de-DE-POSIX"),
            "de_DE_POSIX",
            "de",
            "POSIX",
            0,
            171_745_761,
            None,
        ),
        (
            tagged("ar-EG-u-ca-islamic-nu-latn"),
            "ar_EG_#u-ca-islamic-nu-latn",
            "ar",
            "",
            1,
            -707_591_916,
            Some("islamic"),
        ),
        (instance("", "", ""), "", "", "", 0, 0, None),
        (instance("", "US", ""), "_US", "", "", 0, 84_258, None),
    ] {
        let ask = |signature: &str| locale_call(signature, vec![locale.clone()]);
        assert_eq!(
            ask(&format!("toString(){string_type}")),
            string_outcome(text)
        );
        assert_eq!(
            ask(&format!("getLanguage(){string_type}")),
            string_outcome(language)
        );
        assert_eq!(
            ask(&format!("getVariant(){string_type}")),
            string_outcome(variant)
        );
        assert_eq!(
            ask("hasExtensions()Z"),
            Some(DexExecutionResult::Int(extensions))
        );
        assert_eq!(
            ask("hashCode()I"),
            Some(DexExecutionResult::Int(hash)),
            "{text}"
        );
        let calendar_type = locale_call(
            &format!("getUnicodeLocaleType({string_type}){string_type}"),
            vec![locale.clone(), string_value("ca")],
        );
        assert_eq!(
            calendar_type,
            Some(DexExecutionResult::Value(
                calendar.map_or(DexValue::Null, string_value)
            ))
        );
    }
    let ill_formed = locale_call(
        &format!("getUnicodeLocaleType({string_type}){string_type}"),
        vec![tagged("en"), string_value("calendar")],
    );
    assert_eq!(
        thrown_text(&program, ill_formed),
        "java.lang.IllegalArgumentException: Ill-formed Unicode locale key: calendar"
    );
    let default = created(locale_call(
        "getDefault(Ljava/util/Locale$Category;)Ljava/util/Locale;",
        vec![DexValue::Reference(std::rc::Rc::from(
            "Ljava/util/Locale$Category;:FORMAT",
        ))],
    ));
    assert_eq!(
        locale_call(
            "equals(Ljava/lang/Object;)Z",
            vec![default, instance("en", "US", "")]
        ),
        Some(DexExecutionResult::Int(1))
    );
}

fn locale_value(tag: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!("Ljava/util/Locale;:{tag}")))
}

fn number_format(program: &DexProgram, factory: &str, locale: &str) -> DexValue {
    call_static(
        program,
        "Ljava/text/NumberFormat;",
        factory,
        &["Ljava/util/Locale;"],
        "Ljava/text/NumberFormat;",
        &[locale_value(locale)],
    )
}

fn decimal_format(program: &DexProgram, pattern: &str) -> DexValue {
    let symbols_class = "Ljava/text/DecimalFormatSymbols;";
    let locale = "Ljava/util/Locale;";
    let symbols = construct(program, symbols_class, &[locale], &[locale_value("en-US")]);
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
    let boxes = [
        "Boolean",
        "Byte",
        "Character",
        "Double",
        "Float",
        "Integer",
        "Long",
        "Short",
        "Void",
    ];
    for class in boxes {
        assert_eq!(
            registry.static_field_type(&format!("Ljava/lang/{class};"), "TYPE"),
            Some("Ljava/lang/Class;"),
            "{class}.TYPE"
        );
    }
    for (class, names) in [
        ("Ljava/lang/Boolean;", &["TRUE", "FALSE"][..]),
        ("Ljava/util/Locale;", &["ROOT", "US"][..]),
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
    for (class, count) in [
        ("Ljava/lang/Thread$State;", 6),
        ("Ljava/util/Locale$Category;", 2),
    ] {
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
        let arguments = [string_value(pattern), locale_value(locale)];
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
            &[medium, short, locale_value(locale)],
        );
        in_zone(&format, "Europe/Oslo");
        assert_eq!(written(&format, summer), expected);
    }
}

// cite: libcore MessageFormat.java#format
#[test]
fn messages_take_numbers_choices_and_texts() {
    let program = DexProgram::new(Vec::new());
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
