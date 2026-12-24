use super::super::*;
use super::helpers::*;

const STRING_BUILDER: &str = "Ljava/lang/StringBuilder;";

// cite: libcore String.java#compareTo, startsWith, repeat, getBytes, copyValueOf
#[test]
fn string_functions_follow_libcore_bounds_and_utf16_order() {
    let program = DexProgram::new(Vec::new());
    let string = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, "Ljava/lang/String;", signature, arguments)
    };
    let int = |value: i32| Some(DexExecutionResult::Int(value));
    let compare = |left: &str, right: &str| {
        string(
            "compareTo(Ljava/lang/String;)I",
            vec![string_value(left), string_value(right)],
        )
    };
    assert_eq!(compare("\u{ffff}", "\u{10000}"), int(0xffff - 0xd800));
    assert_eq!(compare("abc", "a"), int(2));
    assert_eq!(compare("a", "b"), int(-1));

    let starts_with = |offset: i32| {
        string(
            "startsWith(Ljava/lang/String;I)Z",
            vec![
                string_value("banana"),
                string_value("ana"),
                DexValue::Int(offset),
            ],
        )
    };
    assert_eq!(
        [
            starts_with(1),
            starts_with(3),
            starts_with(4),
            starts_with(-1)
        ],
        [int(1), int(1), int(0), int(0)]
    );

    let repeat = |count: i32| {
        string(
            "repeat(I)Ljava/lang/String;",
            vec![string_value("ab"), DexValue::Int(count)],
        )
    };
    assert_eq!(repeat(3), string_outcome("ababab"));
    assert_eq!(repeat(0), string_outcome(""));
    assert_eq!(
        thrown_text(&program, repeat(-1)),
        "java.lang.IllegalArgumentException: count is negative: -1"
    );
    assert_eq!(
        thrown_text(&program, repeat(i32::MAX)),
        "java.lang.OutOfMemoryError: Repeating 2 bytes String 2147483647 times will produce a String exceeding maximum size."
    );

    let bytes = |values: &[i32]| {
        program.allocate_filled_array(
            "[B".to_owned(),
            values.iter().map(|value| DexValue::Int(*value)).collect(),
        )
    };
    let decode = |charset: &str, values: &[i32]| {
        call_builtin(
            &program,
            "Ljava/lang/StringFactory;",
            "newStringFromBytes([BLjava/nio/charset/Charset;)Ljava/lang/String;",
            vec![
                bytes(values),
                DexValue::Reference(std::rc::Rc::from(format!(
                    "Ljava/nio/charset/Charset;:{charset}"
                ))),
            ],
        )
    };
    assert_eq!(
        decode("ISO-8859-1", &[0x41, -23]),
        string_outcome("A\u{e9}")
    );
    assert_eq!(
        decode("UTF-8", &[0x41, -23, 0x42]),
        string_outcome("A\u{fffd}B")
    );
    assert_eq!(decode("UTF-16BE", &[0, 0x41]), string_outcome("A"));

    let target = bytes(&[0; 3]);
    assert_eq!(
        string(
            "getBytes(II[BI)V",
            vec![
                string_value("a\u{141}\u{e9}"),
                DexValue::Int(1),
                DexValue::Int(3),
                target.clone(),
                DexValue::Int(1)
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.array_to_vec(&target),
        Some(vec![
            DexValue::Int(0),
            DexValue::Int(0x41),
            DexValue::Int(-23)
        ])
    );
}

// cite: libcore AbstractStringBuilder.java#deleteCharAt, insert, replace, setCharAt
// cite: libcore String.java#checkIndex, checkOffset
#[test]
fn string_builder_edits_follow_libcore_bounds() {
    let program = DexProgram::new(Vec::new());
    let builder = program.allocate_object_descriptor("Ljava/lang/StringBuilder;");
    let edit = |signature: &str, mut arguments: Vec<DexValue>| {
        arguments.insert(0, builder.clone());
        call_builtin(&program, "Ljava/lang/StringBuilder;", signature, arguments)
    };
    let text = || edit("toString()Ljava/lang/String;", Vec::new());
    let insert = |offset: i32| {
        let mut arguments = vec![DexValue::Int(offset)];
        arguments.extend(wide_arguments(&[-5]));
        edit("insert(IJ)Ljava/lang/StringBuilder;", arguments)
    };
    let replace = |start: i32, end: i32| {
        edit(
            "replace(IILjava/lang/String;)Ljava/lang/StringBuilder;",
            vec![DexValue::Int(start), DexValue::Int(end), string_value("XY")],
        )
    };
    let delete = |index: i32| {
        edit(
            "deleteCharAt(I)Ljava/lang/StringBuilder;",
            vec![DexValue::Int(index)],
        )
    };

    edit(
        "append(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        vec![string_value("abcdef")],
    );
    delete(0);
    insert(5);
    assert_eq!(text(), string_outcome("bcdef-5"));
    replace(5, 99);
    assert_eq!(text(), string_outcome("bcdefXY"));
    assert_eq!(
        edit(
            "setCharAt(IC)V",
            vec![DexValue::Int(6), DexValue::Int(0x5a)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(text(), string_outcome("bcdefXZ"));
    for (outcome, expected) in [
        (delete(7), "index 7,length 7"),
        (insert(8), "offset 8,length 7"),
        (replace(8, 9), "start 8, end 7, length 7"),
        (replace(-1, 2), "start -1, end 2, length 7"),
    ] {
        assert_eq!(
            thrown_text(&program, outcome),
            format!("java.lang.StringIndexOutOfBoundsException: {expected}")
        );
    }
    assert_eq!(text(), string_outcome("bcdefXZ"));
}

#[test]
fn builtin_char_sequence_to_string_returns_the_underlying_text() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "13.000"
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("13.000")
        )))
    );
}

#[test]
fn builtin_break_iterator_get_line_instance_allocates_line_iterator_for_locale() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/text/BreakIterator;".to_owned(),
        name: "getLineInstance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/text/BreakIterator;".to_owned(),
            parameters: vec!["Ljava/util/Locale;".to_owned()],
        },
    };
    let locale = DexValue::Reference(std::rc::Rc::from("Ljava/util/Locale;:default"));

    let Some(DexExecutionResult::Value(iterator)) =
        program.invoke_method(&method, Some(&test_invocation(vec![locale.clone()])))
    else {
        panic!("BreakIterator.getLineInstance(Locale) should allocate an iterator");
    };

    assert_eq!(
        value_class_descriptor(&iterator),
        Some("Ljava/text/BreakIterator;")
    );
    assert_eq!(
        program.read_stored_instance_field(&iterator, &break_iterator_string_field("kind")),
        Some(DexValue::String(std::rc::Rc::from("line")))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &iterator,
            &break_iterator_object_field("locale", "Ljava/util/Locale;")
        ),
        Some(locale)
    );
}

#[test]
fn builtin_break_iterator_next_walks_stored_boundaries_until_done() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/text/BreakIterator;".to_owned(),
        name: "next".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let break_iterator = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/text/BreakIterator;"),
    });
    let boundaries = program.allocate_filled_array(
        "[I".to_owned(),
        vec![DexValue::Int(0), DexValue::Int(3), DexValue::Int(9)],
    );
    assert!(program.write_stored_instance_field(
        &break_iterator,
        &break_iterator_object_field("boundaries", "[I"),
        boundaries
    ));
    assert!(program.write_stored_instance_field(
        &break_iterator,
        &break_iterator_int_field("boundaryIndex"),
        DexValue::Int(0)
    ));

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![break_iterator.clone()]))
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![break_iterator.clone()]))
        ),
        Some(DexExecutionResult::Int(9))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![break_iterator]))),
        Some(DexExecutionResult::Int(-1))
    );
}

#[test]
fn builtin_string_value_of_char_returns_one_character_string() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LC".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Int('.' as i32)]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(".")
        )))
    );
}

#[test]
fn builtin_string_value_of_int_returns_decimal_string() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(42)]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("42")
        )))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("-1")
        )))
    );
}

#[test]
fn builtin_string_value_of_long_returns_decimal_string() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Long(42), DexValue::Long(42)]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("42")
        )))
    );
}

#[test]
fn builtin_string_value_of_double_returns_decimal_string() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LD".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let bits = 12.5_f64.to_bits() as i64;
    let invocation = test_invocation(vec![DexValue::Long(bits), DexValue::Long(bits)]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("12.5")
        )))
    );
}

#[test]
fn builtin_string_value_of_object_returns_null_string_or_object_text() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let object = DexValue::Object(DexObjectRef {
        id: 31,
        class_descriptor: std::rc::Rc::from("Lcom/example/Thing;"),
    });
    let object_text = format!(
        "com.example.Thing@{:x}",
        stable_hash_i32(&map_identity_key(&object)) as u32
    );

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Null]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("null")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "ready"
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("ready")
        )))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(object_text)
        )))
    );
}

// cite: libcore Enum.java#toString
// cite: libcore Object.java#toString
// cite: libcore String.java#valueOf
// cite: libcore StringBuilder.java#append
// cite: libcore StringBuffer.java#append
#[test]
fn dex_string_builder_and_buffer_append_object_use_the_text_of_the_object() {
    use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
    const BUILDER: &str = "Ljava/lang/StringBuilder;";
    const BUFFER: &str = "Ljava/lang/StringBuffer;";
    const OBJECT: &str = "Ljava/lang/Object;";
    const STRING: &str = "Ljava/lang/String;";
    const ENUM: &str = "Ljava/lang/Enum;";
    const JOIN_BUILDER: &[&str] = &[BUILDER, OBJECT];
    const JOIN_BUFFER: &[&str] = &[BUFFER, OBJECT];
    let join_method = |owner: &'static str, parameters: &'static [&'static str]| TestMethod {
        name: "join",
        return_type: STRING,
        parameters,
        constructor: false,
        registers: 3,
        code: vec![
            Op::InvokeVirtual {
                owner,
                name: "append",
                return_type: owner,
                parameters: &[OBJECT],
                registers: &[1, 2],
            },
            Op::InvokeVirtual {
                owner,
                name: "toString",
                return_type: STRING,
                parameters: &[],
                registers: &[1],
            },
            Op::MoveResultObject(0),
            Op::ReturnObject(0),
        ],
    };
    let joiner = TestClass {
        descriptor: "Ltest/Joiner;",
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![
            join_method(BUILDER, JOIN_BUILDER),
            join_method(BUFFER, JOIN_BUFFER),
        ],
    };
    let colour = TestClass {
        descriptor: "Ltest/Colour;",
        superclass: ENUM,
        static_fields: &[],
        methods: vec![],
    };
    let shade = TestClass {
        descriptor: "Ltest/Shade;",
        superclass: ENUM,
        static_fields: &[],
        methods: vec![TestMethod {
            name: "toString",
            return_type: STRING,
            parameters: &[],
            constructor: false,
            registers: 2,
            code: vec![Op::ConstString(0, "dark grey"), Op::ReturnObject(0)],
        }],
    };
    let program = DexProgram::new(
        [joiner, colour, shade]
            .iter()
            .map(|class| crate::dex::parse_dex_file("joiner.dex", build_dex(class)).expect("dex"))
            .collect(),
    );
    let enum_constant = |descriptor: &str, name: &str| {
        let value = program.allocate_object(descriptor.to_owned());
        assert_eq!(
            program.invoke_builtin_method(
                &test_method(ENUM, "<init>", "V", &[STRING, "I"]),
                Some(&test_invocation(vec![
                    value.clone(),
                    DexValue::String(std::rc::Rc::from(name)),
                    DexValue::Int(0),
                ])),
            ),
            Some(DexExecutionResult::Void)
        );
        value
    };
    let context = DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap"));
    let context_text = format!(
        "android.content.Context@{:x}",
        stable_hash_i32(&map_identity_key(&context)) as u32
    );
    let values = [
        enum_constant("Ltest/Shade;", "DARK"),
        context,
        enum_constant("Ltest/Colour;", "RED"),
        DexValue::Int(0),
    ];
    let expected = ["dark grey", context_text.as_str(), "RED", "null"]
        .map(|text| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(text))));

    for (owner, parameters) in [(BUILDER, JOIN_BUILDER), (BUFFER, JOIN_BUFFER)] {
        let join = program
            .resolve_exact_method(&test_method("Ltest/Joiner;", "join", STRING, parameters))
            .expect("resolve join")
            .expect("join exists");
        let joined = values.clone().map(|value| {
            let buffer = program.allocate_object(owner.to_owned());
            assert_eq!(
                program.invoke_builtin_method(
                    &test_method(owner, "<init>", "V", &[]),
                    Some(&test_invocation(vec![buffer.clone()])),
                ),
                Some(DexExecutionResult::Void)
            );
            let receiver = program.allocate_object("Ltest/Joiner;".to_owned());
            program
                .execute_method(None, &join, Some(&[receiver, buffer, value]), 0)
                .expect("join runs")
        });

        assert_eq!(joined, expected, "{owner}");
    }
}

// cite: libcore String.java#format
// cite: libcore Formatter.java#parse, print, leadingSign, printString
#[test]
fn string_format_writes_every_kind_of_argument() {
    let program = DexProgram::new(Vec::new());
    let boxed = |class: &str, value: &str| {
        DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/{class};:{value}")))
    };
    let float = |value: f64| boxed("Double", &format!("{:x}", value.to_bits()));
    let time = DexValue::Long(1_700_000_000_000);
    let date = construct(&program, "Ljava/util/Date;", &["J"], &[time]);
    let parameters = ["Ljava/util/Locale;", STRING, "[Ljava/lang/Object;"];
    let format = |locale: &str, format: &str, values: Vec<DexValue>| {
        let locale = DexValue::Reference(std::rc::Rc::from(format!("Ljava/util/Locale;:{locale}")));
        let values = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), values);
        let arguments = [locale, string_value(format), values];
        match call_static(&program, STRING, "format", &parameters, STRING, &arguments) {
            DexValue::String(text) => text.to_string(),
            other => panic!("format returned {other}"),
        }
    };
    for (pattern, value, expected) in [
        ("\\u%04x%%%n", boxed("Integer", "10"), "\\u000a%\n"),
        ("[%-10s]", string_value("left"), "[left      ]"),
        ("[%10S]", string_value("right"), "[     RIGHT]"),
        ("%.2s", string_value("cut"), "cu"),
        ("%,d", boxed("Long", "-1234567"), "-1,234,567"),
        ("%+05d", boxed("Integer", "42"), "+0042"),
        ("%(d", boxed("Integer", "-42"), "(42)"),
        ("%02x", boxed("Byte", "-126"), "82"),
        ("%x", boxed("Short", "-2"), "fffe"),
        ("%x", boxed("Integer", "-126"), "ffffff82"),
        ("%X", boxed("Long", "-1"), "FFFFFFFFFFFFFFFF"),
        ("%o", boxed("Integer", "8"), "10"),
        ("%c", boxed("Character", "65"), "A"),
        ("%b", boxed("Boolean", "true"), "true"),
        ("%b", DexValue::Null, "false"),
        ("%s", DexValue::Null, "null"),
        ("%.2f", float(2.675), "2.68"),
        ("%,.1f", float(12345.678), "12,345.7"),
        ("%08.3f", float(-3.5), "-003.500"),
        ("%f", float(f64::NAN), "NaN"),
        ("%.3e", float(12345.678), "1.235e+04"),
        ("%g", float(0.0001), "0.000100000"),
        ("%a", float(1.0), "0x1.0p0"),
        ("%tY", date, "2023"),
    ] {
        assert_eq!(format("en-US", pattern, vec![value]), expected, "{pattern}");
    }
    let both = vec![string_value("first"), string_value("second")];
    assert_eq!(format("en-US", "%2$s %1$s %<s", both), "second first first");
    assert_eq!(
        format("nb-NO", "%,.2f", vec![float(1234.5)]),
        "1\u{a0}234,50"
    );

    let missing = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), Vec::new());
    let outcome = call_builtin(
        &program,
        STRING,
        "format(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
        vec![string_value("%d"), missing],
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/util/MissingFormatArgumentException;"
    );
}

#[test]
fn builtin_string_constructor_reads_char_array_range() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["[C".to_owned(), "I".to_owned(), "I".to_owned()],
        },
    };
    let full_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["[C".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let length = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let char_at = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "charAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "CI".to_owned(),
            return_type: "C".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let equals = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let array = program.allocate_filled_array(
        "[C".to_owned(),
        "a\u{1f600}bc"
            .encode_utf16()
            .map(|unit| DexValue::Int(i32::from(unit)))
            .collect(),
    );
    let string = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/lang/String;"),
    });
    let full_string = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Ljava/lang/String;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                string.clone(),
                array.clone(),
                DexValue::Int(1),
                DexValue::Int(3)
            ]))
        ),
        Some(DexExecutionResult::Value(string_value("\u{1f600}b")))
    );
    assert_eq!(
        program.invoke_method(
            &full_constructor,
            Some(&test_invocation(vec![full_string.clone(), array.clone()]))
        ),
        Some(DexExecutionResult::Value(string_value("a\u{1f600}bc")))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![string.clone()]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("\u{1f600}b")
        )))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![full_string]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("a\u{1f600}bc")
        )))
    );
    assert_eq!(
        program.invoke_method(&length, Some(&test_invocation(vec![string.clone()]))),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &char_at,
            Some(&test_invocation(vec![string.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(0xd83d))
    );
    assert_eq!(
        program.invoke_method(
            &equals,
            Some(&test_invocation(vec![
                string,
                DexValue::String(std::rc::Rc::from("\u{1f600}b"))
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_string_equality_methods_compare_string_values() {
    let program = DexProgram::new(Vec::new());
    let equals = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let equals_ignore_case = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "equalsIgnoreCase".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let starts_with = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "startsWith".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let ends_with = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "endsWith".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let equals_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("Settings")),
        DexValue::String(std::rc::Rc::from("Settings")),
    ]);
    let equals_ignore_case_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("Settings")),
        DexValue::String(std::rc::Rc::from("settings")),
    ]);
    let starts_with_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("7.000")),
        DexValue::String(std::rc::Rc::from("7.")),
    ]);
    let ends_with_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("7+")),
        DexValue::String(std::rc::Rc::from("+")),
    ]);

    assert_eq!(
        program.invoke_method(&equals, Some(&equals_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&equals_ignore_case, Some(&equals_ignore_case_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&starts_with, Some(&starts_with_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&ends_with, Some(&ends_with_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_string_length_returns_utf16_code_unit_count() {
    let program = DexProgram::new(Vec::new());
    let length = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_empty = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "isEmpty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![DexValue::String(std::rc::Rc::from("country"))]);
    let empty_invocation =
        test_invocation(vec![DexValue::String(std::rc::Rc::from(String::new()))]);

    assert_eq!(
        program.invoke_method(&length, Some(&invocation)),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(&is_empty, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_empty, Some(&empty_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_string_hash_code_uses_java_utf16_algorithm() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "Aa"
            ))]))
        ),
        Some(DexExecutionResult::Int(2112))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "BB"
            ))]))
        ),
        Some(DexExecutionResult::Int(2112))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "√9"
            ))]))
        ),
        Some(DexExecutionResult::Int(270687))
    );
}

#[test]
fn builtin_text_utils_is_empty_handles_char_sequences() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/text/TextUtils;".to_owned(),
        name: "isEmpty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Null]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                String::new()
            ))]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "title"
            ))]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Ljava/lang/StringBuilder;:title")
            )]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_text_utils_equals_handles_nulls_strings_and_references() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/text/TextUtils;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/CharSequence;".to_owned(),
                "Ljava/lang/CharSequence;".to_owned(),
            ],
        },
    };
    let builder = DexValue::Reference(std::rc::Rc::from("Ljava/lang/StringBuilder;:title"));

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Null, DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Null,
                DexValue::String(std::rc::Rc::from("title"))
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("title")),
                DexValue::String(std::rc::Rc::from("title"))
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![builder.clone(), builder]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_string_substring_uses_utf16_code_unit_index() {
    let program = DexProgram::new(Vec::new());
    let substring_from = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "substring".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let substring_range = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "substring".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LII".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let from_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::Int(5),
    ]);
    let range_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::Int(5),
        DexValue::Int(8),
    ]);

    assert_eq!(
        program.invoke_method(&substring_from, Some(&from_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(".def")
        )))
    );
    assert_eq!(
        program.invoke_method(&substring_range, Some(&range_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(".de")
        )))
    );
}

#[test]
fn builtin_string_sub_sequence_uses_utf16_code_unit_range() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "subSequence".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LII".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::Int(5),
        DexValue::Int(8),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(".de")
        )))
    );
}

#[test]
fn builtin_string_char_at_uses_utf16_code_unit_index() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "charAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "CI".to_owned(),
            return_type: "C".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc")),
        DexValue::Int(1),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(0xd83d))
    );
}

#[test]
fn builtin_string_index_of_uses_utf16_code_unit_indices() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "indexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let default_from_method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "indexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::String(std::rc::Rc::from(".")),
        DexValue::Int(0),
    ]);
    let default_from_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::String(std::rc::Rc::from(".")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(5))
    );
    assert_eq!(
        program.invoke_method(&default_from_method, Some(&default_from_invocation)),
        Some(DexExecutionResult::Int(5))
    );
}

#[test]
fn builtin_string_compare_to_ignore_case_ignores_case_and_falls_back_to_length() {
    // cite: libcore String.java#compareToIgnoreCase, compare
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "compareToIgnoreCase".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("Report.pdf")),
                DexValue::String(std::rc::Rc::from("REPORT.PDF")),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("Apple")),
                DexValue::String(std::rc::Rc::from("banana")),
            ]))
        ),
        Some(DexExecutionResult::Int(i32::from(b'a') - i32::from(b'b')))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("FILE")),
                DexValue::String(std::rc::Rc::from("file.txt")),
            ]))
        ),
        Some(DexExecutionResult::Int(-4))
    );
}

#[test]
fn builtin_string_last_index_of_string_uses_utf16_code_unit_indices() {
    // cite: libcore String.java#lastIndexOf
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "lastIndexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let default_from_method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "lastIndexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def.ghi")),
        DexValue::String(std::rc::Rc::from(".")),
        DexValue::Int(8),
    ]);
    let default_from_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def.ghi")),
        DexValue::String(std::rc::Rc::from(".")),
    ]);
    let not_found_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("abc")),
        DexValue::String(std::rc::Rc::from("z")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(5))
    );
    assert_eq!(
        program.invoke_method(&default_from_method, Some(&default_from_invocation)),
        Some(DexExecutionResult::Int(9))
    );
    assert_eq!(
        program.invoke_method(&default_from_method, Some(&not_found_invocation)),
        Some(DexExecutionResult::Int(-1))
    );
}

#[test]
fn builtin_string_index_of_code_point_uses_utf16_code_unit_indices() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "indexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let default_from_method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "indexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let dot_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::Int(i32::from(b'.')),
        DexValue::Int(0),
    ]);
    let emoji_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::Int(0x1f600),
        DexValue::Int(0),
    ]);
    let default_from_dot_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def")),
        DexValue::Int(i32::from(b'.')),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&dot_invocation)),
        Some(DexExecutionResult::Int(5))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&emoji_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&default_from_method, Some(&default_from_dot_invocation)),
        Some(DexExecutionResult::Int(5))
    );
}

#[test]
fn builtin_string_last_index_of_uses_utf16_code_unit_indices() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "lastIndexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let dot_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def.ghi")),
        DexValue::Int(i32::from(b'.')),
        DexValue::Int(13),
    ]);
    let emoji_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc.def.ghi")),
        DexValue::Int(0x1f600),
        DexValue::Int(13),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&dot_invocation)),
        Some(DexExecutionResult::Int(9))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&emoji_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_string_last_index_of_char_defaults_from_index_to_the_end_of_string() {
    // cite: libcore String.java#lastIndexOf
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "lastIndexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a.bc.def.ghi")),
        DexValue::Int(i32::from(b'.')),
    ]);
    let missing_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("abc")),
        DexValue::Int(i32::from(b'.')),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(8))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&missing_invocation)),
        Some(DexExecutionResult::Int(-1))
    );
}

#[test]
fn builtin_string_contains_matches_a_char_sequence_substring() {
    // cite: libcore String.java#contains
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "contains".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("notes.txt")),
                DexValue::String(std::rc::Rc::from("es.t")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("notes.txt")),
                DexValue::String(std::rc::Rc::from("missing")),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_string_split_comma_returns_stored_string_array() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "split".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLI".to_owned(),
            return_type: "[Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("en-US,fr-FR")),
        DexValue::String(std::rc::Rc::from(",")),
        DexValue::Int(-1),
    ]);

    let Some(DexExecutionResult::Value(array)) = program.invoke_method(&method, Some(&invocation))
    else {
        panic!("split should return an array");
    };

    assert_eq!(program.fw().array_length(&array), Some(2));
    assert_eq!(
        program.fw().read_array_value(&array, 0),
        Some(DexValue::String(std::rc::Rc::from("en-US")))
    );
    assert_eq!(
        program.fw().read_array_value(&array, 1),
        Some(DexValue::String(std::rc::Rc::from("fr-FR")))
    );
}

#[test]
fn builtin_string_split_single_argument_removes_trailing_empty_parts_per_libcore_fast_split() {
    // cite: libcore Pattern.java#fastSplit
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "split".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "[Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a,b,,,")),
        DexValue::String(std::rc::Rc::from(",")),
    ]);

    let Some(DexExecutionResult::Value(array)) = program.invoke_method(&method, Some(&invocation))
    else {
        panic!("split should return an array");
    };

    assert_eq!(program.fw().array_length(&array), Some(2));
    assert_eq!(
        program.fw().read_array_value(&array, 0),
        Some(DexValue::String(std::rc::Rc::from("a")))
    );
    assert_eq!(
        program.fw().read_array_value(&array, 1),
        Some(DexValue::String(std::rc::Rc::from("b")))
    );

    let separators_only = test_invocation(vec![
        DexValue::String(std::rc::Rc::from(",,,")),
        DexValue::String(std::rc::Rc::from(",")),
    ]);
    let Some(DexExecutionResult::Value(empty_array)) =
        program.invoke_method(&method, Some(&separators_only))
    else {
        panic!("split should return an array");
    };
    assert_eq!(program.fw().array_length(&empty_array), Some(0));

    let no_match = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("abc")),
        DexValue::String(std::rc::Rc::from(",")),
    ]);
    let Some(DexExecutionResult::Value(whole_array)) =
        program.invoke_method(&method, Some(&no_match))
    else {
        panic!("split should return an array");
    };
    assert_eq!(program.fw().array_length(&whole_array), Some(1));
    assert_eq!(
        program.fw().read_array_value(&whole_array, 0),
        Some(DexValue::String(std::rc::Rc::from("abc")))
    );
}

#[test]
fn builtin_string_replace_chars_replaces_utf16_units() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "replace".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LCC".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["C".to_owned(), "C".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("7×8")),
        DexValue::Int('×' as i32),
        DexValue::Int('*' as i32),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("7*8")
        )))
    );
}

#[test]
fn builtin_string_concat_returns_combined_string() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "concat".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("left")),
        DexValue::String(std::rc::Rc::from("right")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("leftright")
        )))
    );
}

#[test]
fn builtin_string_to_lower_case_locale_returns_lowercase_text() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "toLowerCase".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/util/Locale;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("MeditationTimer")),
                DexValue::Reference(std::rc::Rc::from("Ljava/util/Locale;:US")),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("meditationtimer")
        )))
    );
}

#[test]
fn builtin_string_to_upper_case_locale_returns_uppercase_text() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "toUpperCase".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/util/Locale;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("MeditationTimer")),
                DexValue::Reference(std::rc::Rc::from("Ljava/util/Locale;:US")),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("MEDITATIONTIMER")
        )))
    );
}

#[test]
fn builtin_string_to_lower_case_no_arg_returns_lowercase_text() {
    // cite: libcore String.java#toLowerCase
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "toLowerCase".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "Report.PDF"
            ))])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("report.pdf")
        )))
    );
}

#[test]
fn builtin_string_to_upper_case_no_arg_returns_uppercase_text() {
    // cite: libcore String.java#toUpperCase
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "toUpperCase".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "report.pdf"
            ))])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("REPORT.PDF")
        )))
    );
}

#[test]
fn builtin_char_sequence_sub_sequence_uses_utf16_code_unit_indices() {
    let program = DexProgram::new(Vec::new());
    let sub_sequence = DexMethodId {
        class_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "subSequence".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LII".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let length = DexMethodId {
        class_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let char_at = DexMethodId {
        class_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "charAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "CI".to_owned(),
            return_type: "C".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let sub_sequence_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc")),
        DexValue::Int(3),
        DexValue::Int(5),
    ]);
    let length_invocation =
        test_invocation(vec![DexValue::String(std::rc::Rc::from("a\u{1f600}bc"))]);
    let char_at_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("a\u{1f600}bc")),
        DexValue::Int(1),
    ]);

    assert_eq!(
        program.invoke_method(&sub_sequence, Some(&sub_sequence_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("bc")
        )))
    );
    assert_eq!(
        program.invoke_method(&length, Some(&length_invocation)),
        Some(DexExecutionResult::Int(5))
    );
    assert_eq!(
        program.invoke_method(&char_at, Some(&char_at_invocation)),
        Some(DexExecutionResult::Int(0xd83d))
    );
}

#[test]
fn builtin_string_builder_append_code_point_appends_valid_unicode_scalar() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let append_code_point = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "appendCodePoint".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let builder = DexValue::Object(DexObjectRef {
        id: 22,
        class_descriptor: std::rc::Rc::from("Ljava/lang/StringBuilder;"),
    });

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![builder.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &append_code_point,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::Int('A' as i32)
            ]))
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &append_code_point,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::Int(0x1f600)
            ]))
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &append_code_point,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::Int(0xd800)
            ]))
        ),
        None
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![builder]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("A\u{1f600}")
        )))
    );
}

#[test]
fn builtin_string_builder_methods_return_basic_values() {
    let program = DexProgram::new(Vec::new());
    let default_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let string_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let char_sequence_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let capacity_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let append = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let append_object = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let append_char_sequence_as_appendable = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Appendable;".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let append_char_sequence = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let append_char_sequence_range = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLII".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec![
                "Ljava/lang/CharSequence;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let append_char = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LC".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };
    let append_boolean = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LZ".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let append_float = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LF".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let insert_char = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "insert".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIC".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["I".to_owned(), "C".to_owned()],
        },
    };
    let reverse = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "reverse".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let object_to_string = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let builder = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/lang/StringBuilder;"),
    });
    let object_argument = DexValue::Object(DexObjectRef {
        id: 23,
        class_descriptor: std::rc::Rc::from("Lcom/example/Thing;"),
    });
    let object_argument_text = format!(
        "com.example.Thing@{:x}",
        stable_hash_i32(&map_identity_key(&object_argument)) as u32
    );
    let default_constructor_invocation = test_invocation(vec![builder.clone()]);
    let string_constructor_invocation = test_invocation(vec![
        builder.clone(),
        DexValue::String(std::rc::Rc::from("seed")),
    ]);
    let capacity_constructor_invocation = test_invocation(vec![builder.clone(), DexValue::Int(32)]);
    let append_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), DexValue::String(std::rc::Rc::from("-x"))],
    };
    let append_object_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), object_argument],
    };
    let append_char_sequence_as_appendable_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), DexValue::String(std::rc::Rc::from("cs"))],
    };
    let append_char_sequence_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), DexValue::String(std::rc::Rc::from("sb"))],
    };
    let append_char_sequence_range_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1, 2, 3],
        arguments: smallvec::smallvec![
            builder.clone(),
            DexValue::String(std::rc::Rc::from("a\u{1f600}bc")),
            DexValue::Int(1),
            DexValue::Int(3),
        ],
    };
    let append_char_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), DexValue::Int('_' as i32)],
    };
    let append_boolean_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), DexValue::Int(1)],
    };
    let append_float_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1],
        arguments: smallvec::smallvec![builder.clone(), DexValue::Float(1.5)],
    };
    let insert_char_invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0, 1, 2],
        arguments: smallvec::smallvec![
            builder.clone(),
            DexValue::Int(3),
            DexValue::Int('!' as i32)
        ],
    };
    let to_string_invocation = test_invocation(vec![builder.clone()]);

    assert_eq!(
        program.invoke_method(&default_constructor, Some(&default_constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(String::new())
        )))
    );
    assert_eq!(
        program.invoke_method(
            &capacity_constructor,
            Some(&capacity_constructor_invocation)
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(String::new())
        )))
    );
    assert_eq!(
        program.invoke_method(&string_constructor, Some(&string_constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &char_sequence_constructor,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::String(std::rc::Rc::from("char-seed"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("char-seed")
        )))
    );
    assert_eq!(
        program.invoke_method(&string_constructor, Some(&string_constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&append, Some(&append_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&append_object, Some(&append_object_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &append_char_sequence_as_appendable,
            Some(&append_char_sequence_as_appendable_invocation)
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &append_char_sequence,
            Some(&append_char_sequence_invocation)
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &append_char_sequence_range,
            Some(&append_char_sequence_range_invocation)
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&append_char, Some(&append_char_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&append_boolean, Some(&append_boolean_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&append_float, Some(&append_float_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&insert_char, Some(&insert_char_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(format!(
                "see!d-x{object_argument_text}cssb\u{1f600}_true1.5"
            ))
        )))
    );
    let reversed_text: String = format!("see!d-x{object_argument_text}cssb\u{1f600}_true1.5")
        .chars()
        .rev()
        .collect();
    assert_eq!(
        program.invoke_method(&reverse, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(reversed_text.clone())
        )))
    );
    assert_eq!(
        program.invoke_method(&object_to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(reversed_text)
        )))
    );
}

#[test]
fn builtin_string_builder_append_char_as_appendable_returns_builder() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let append_char_as_appendable = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LC".to_owned(),
            return_type: "Ljava/lang/Appendable;".to_owned(),
            parameters: vec!["C".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let builder = DexValue::Object(DexObjectRef {
        id: 71,
        class_descriptor: std::rc::Rc::from("Ljava/lang/StringBuilder;"),
    });

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![builder.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &append_char_as_appendable,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::Int('x' as i32)
            ]))
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![builder]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("x")
        )))
    );
}

#[test]
fn builtin_string_builder_length_returns_utf16_code_units() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let length = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let builder = DexValue::Object(DexObjectRef {
        id: 72,
        class_descriptor: std::rc::Rc::from("Ljava/lang/StringBuilder;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::String(std::rc::Rc::from("x\u{1f600}"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&length, Some(&test_invocation(vec![builder]))),
        Some(DexExecutionResult::Int(3))
    );
}

#[test]
fn builtin_object_to_string_formats_boxed_wrapper_values() {
    // cite: libcore Integer.java#toString
    // cite: libcore Long.java#toString
    let program = DexProgram::new(Vec::new());
    let object_to_string = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Integer;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    let Some(DexExecutionResult::Value(boxed)) =
        program.invoke_method(&value_of, Some(&test_invocation(vec![DexValue::Int(1)])))
    else {
        panic!("Integer.valueOf did not return a boxed reference");
    };

    assert_eq!(
        program.invoke_method(&object_to_string, Some(&test_invocation(vec![boxed]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("1")
        )))
    );
}

#[test]
fn builtin_string_builder_append_long_formats_decimal_value() {
    // cite: libcore AbstractStringBuilder.java#append
    let program = DexProgram::new(Vec::new());
    let builder = DexValue::Object(DexObjectRef {
        id: 901,
        class_descriptor: std::rc::Rc::from("Ljava/lang/StringBuilder;"),
    });
    let append_long = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "append".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/lang/StringBuilder;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/lang/StringBuilder;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &append_long,
            Some(&test_invocation(vec![
                builder.clone(),
                DexValue::Long(-42),
                DexValue::Long(-42),
            ]))
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![builder]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("-42")
        )))
    );
}

#[test]
fn builtin_string_trim_and_format_float_precision_match_libcore() {
    // cite: libcore String.java#trim, format
    // cite: libcore Formatter.java#format
    let program = DexProgram::new(Vec::new());
    let trim = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "trim".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    assert_eq!(
        program.invoke_method(
            &trim,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                " \t aesopfenestra \n "
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("aesopfenestra")
        )))
    );

    let format = DexMethodId {
        class_descriptor: "Ljava/lang/String;".to_owned(),
        name: "format".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "[Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let float_value_of = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "valueOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LF".to_owned(),
            return_type: "Ljava/lang/Float;".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(boxed_float)) = program.invoke_method(
        &float_value_of,
        Some(&test_invocation(vec![DexValue::Float(12.345)])),
    ) else {
        panic!("Float.valueOf should box a float");
    };
    let args = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), vec![boxed_float]);
    assert_eq!(
        program.invoke_method(
            &format,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("fps=%.1f")),
                args,
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("fps=12.3")
        )))
    );
}

#[test]
fn builtin_standard_charsets_and_charset_for_name_resolve_utf8() {
    // cite: libcore StandardCharsets.java#UTF_8
    // cite: libcore Charset.java#forName, name, isSupported
    let program = DexProgram::new(Vec::new());
    let utf8_field = DexFieldId {
        class_descriptor: "Ljava/nio/charset/StandardCharsets;".to_owned(),
        type_descriptor: "Ljava/nio/charset/Charset;".to_owned(),
        name: "UTF_8".to_owned(),
    };
    let utf8 = program
        .bootstrap_static_field(&utf8_field)
        .expect("StandardCharsets.UTF_8 should resolve");

    let name_method = DexMethodId {
        class_descriptor: "Ljava/nio/charset/Charset;".to_owned(),
        name: "name".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    assert_eq!(
        program.invoke_method(&name_method, Some(&test_invocation(vec![utf8]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("UTF-8")
        )))
    );

    let is_supported = DexMethodId {
        class_descriptor: "Ljava/nio/charset/Charset;".to_owned(),
        name: "isSupported".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    assert_eq!(
        program.invoke_method(
            &is_supported,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "UTF-8"
            ))]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

fn string_builder(program: &DexProgram, text: &str) -> DexValue {
    construct(program, STRING_BUILDER, &[STRING], &[string_value(text)])
}

// cite: libcore AbstractStringBuilder.java#insert, delete, indexOf, lastIndexOf, codePointAt
// cite: libcore String.java#strip, isBlank, lines, codePointBefore, replaceFirst, join
#[test]
fn builders_and_strings_edit_and_search_text() {
    let program = DexProgram::new(Vec::new());
    let builder = string_builder(&program, "one two one");
    let edit = |name: &str, types: &[&str], arguments: &[DexValue]| {
        call(&program, &builder, name, types, STRING_BUILDER, arguments);
        text(&program, &builder)
    };
    let number = DexValue::Int;
    let characters = program.allocate_filled_array("[C".to_owned(), vec![number(0x78); 2]);
    assert_eq!(
        edit("delete", &["I", "I"], &[number(8), number(99)]),
        "one two "
    );
    assert_eq!(
        edit("insert", &["I", STRING], &[number(4), DexValue::Null]),
        "one nulltwo "
    );
    assert_eq!(
        edit("insert", &["I", "Z"], &[number(0), number(1)]),
        "trueone nulltwo "
    );
    let pi = DexValue::Long(3.5_f64.to_bits() as i64);
    assert_eq!(
        edit("insert", &["I", "D"], &[number(0), pi]),
        "3.5trueone nulltwo "
    );
    assert_eq!(
        edit("append", &["[C"], &[characters]),
        "3.5trueone nulltwo xx"
    );
    let find = |name: &str, needle: &str| {
        call(
            &program,
            &builder,
            name,
            &[STRING],
            "I",
            &[string_value(needle)],
        )
    };
    assert_eq!(find("indexOf", "x"), number(19));
    assert_eq!(find("lastIndexOf", "x"), number(20));
    assert_eq!(find("indexOf", "y"), number(-1));
    let delete = test_method(STRING_BUILDER, "delete", STRING_BUILDER, &["I", "I"]);
    let past_the_end = test_invocation(vec![builder.clone(), number(30), number(31)]);
    assert_eq!(
        thrown_class(program.invoke_method(&delete, Some(&past_the_end))),
        "Ljava/lang/StringIndexOutOfBoundsException;"
    );

    let smile = string_value("a\u{1f600}\u{2003}");
    let point =
        |name: &str, index: i32| call(&program, &smile, name, &["I"], "I", &[number(index)]);
    assert_eq!(point("codePointBefore", 3), number(0x1f600));
    assert_eq!(
        call(&program, &smile, "strip", &[], STRING, &[]),
        string_value("a\u{1f600}")
    );
    let points = call(
        &program,
        &smile,
        "codePoints",
        &[],
        "Ljava/util/stream/IntStream;",
        &[],
    );
    assert_eq!(
        call(&program, &points, "count", &[], "J", &[]),
        DexValue::Long(3)
    );
    let lines = string_value("a\r\nb\n");
    let lines = call(
        &program,
        &lines,
        "lines",
        &[],
        "Ljava/util/stream/Stream;",
        &[],
    );
    assert_eq!(
        call(&program, &lines, "count", &[], "J", &[]),
        DexValue::Long(2)
    );
    let blank = string_value(" \t");
    assert_eq!(call(&program, &blank, "isBlank", &[], "Z", &[]), number(1));
    let names = [string_value("Ada Byron"), DexValue::Null];
    let names =
        program.allocate_filled_array("[Ljava/lang/CharSequence;".to_owned(), names.to_vec());
    let types = ["Ljava/lang/CharSequence;", "[Ljava/lang/CharSequence;"];
    let joined = call_static(
        &program,
        STRING,
        "join",
        &types,
        STRING,
        &[string_value(", "), names],
    );
    assert_eq!(joined, string_value("Ada Byron, null"));
    let swap = [string_value("(\\w+) (\\w+)"), string_value("$2 \\$ $1")];
    assert_eq!(
        call(
            &program,
            &joined,
            "replaceFirst",
            &[STRING, STRING],
            STRING,
            &swap
        ),
        string_value("Byron $ Ada, null")
    );
}

// cite: libcore Matcher.java#appendReplacement, appendTail, quoteReplacement
#[test]
fn a_matcher_rewrites_text_match_by_match() {
    const PATTERN: &str = "Ljava/util/regex/Pattern;";
    const MATCHER: &str = "Ljava/util/regex/Matcher;";
    let program = DexProgram::new(Vec::new());
    let expression = [string_value("(?<digit>[0-9])0?")];
    let pattern = call_static(
        &program,
        PATTERN,
        "compile",
        &[STRING],
        PATTERN,
        &expression,
    );
    let input = [string_value("å1 b20 c")];
    let types = ["Ljava/lang/CharSequence;"];
    let matcher = call(&program, &pattern, "matcher", &types, MATCHER, &input);
    let builder = string_builder(&program, "");
    let append = test_method(
        MATCHER,
        "appendReplacement",
        MATCHER,
        &[STRING_BUILDER, STRING],
    );
    let append = |replacement: &str| {
        let arguments = vec![matcher.clone(), builder.clone(), string_value(replacement)];
        program.invoke_method(&append, Some(&test_invocation(arguments)))
    };
    call(&program, &matcher, "find", &[], "Z", &[]);
    assert_eq!(
        append("<$10>"),
        Some(DexExecutionResult::Value(matcher.clone()))
    );
    call(&program, &matcher, "find", &[], "Z", &[]);
    assert_eq!(
        append("[${digit}]"),
        Some(DexExecutionResult::Value(matcher.clone()))
    );
    let types = [STRING_BUILDER];
    let tail = std::slice::from_ref(&builder);
    call(
        &program,
        &matcher,
        "appendTail",
        &types,
        STRING_BUILDER,
        tail,
    );
    assert_eq!(text(&program, &builder), "å<10> b[2] c");
    call(&program, &matcher, "reset", &[], MATCHER, &[]);
    call(&program, &matcher, "find", &[], "Z", &[]);
    assert_eq!(
        thrown_class(append("$x")),
        "Ljava/lang/IllegalArgumentException;"
    );
    let quoted = [string_value("$1\\")];
    assert_eq!(
        call_static(
            &program,
            MATCHER,
            "quoteReplacement",
            &[STRING],
            STRING,
            &quoted
        ),
        string_value("\\$1\\\\")
    );
}

// cite: libcore Character.java#getType, getNumericValue, getDirectionality, isWhitespace, isSurrogatePair, forDigit
#[test]
fn characters_know_their_type_value_and_direction() {
    let program = DexProgram::new(Vec::new());
    let about = |name: &str, result: &str, point: i32| {
        let point = [DexValue::Int(point)];
        match call_static(
            &program,
            "Ljava/lang/Character;",
            name,
            &["I"],
            result,
            &point,
        ) {
            DexValue::Int(answer) => answer,
            other => panic!("{name} answered {other}"),
        }
    };
    assert_eq!(about("isWhitespace", "Z", 0x1c), 1);
    assert_eq!(about("isWhitespace", "Z", 0xa0), 0);
    assert_eq!(about("isWhitespace", "Z", 0x85), 0);
    assert_eq!(about("toUpperCase", "I", 0x10428), 0x10400);
    assert_eq!(about("getNumericValue", "I", 'z' as i32), 35);
    if crate::icu::is_available() {
        assert_eq!(about("getType", "I", 'A' as i32), 1);
        assert_eq!(about("getType", "I", 0xe000), 18);
        assert_eq!(about("getType", "I", 0xd800), 19);
        assert_eq!(about("getNumericValue", "I", 0x216b), 12);
        assert_eq!(about("getNumericValue", "I", 0xbd), -2);
        assert_eq!(about("getDirectionality", "B", 0x5d0), 1);
        assert_eq!(about("getDirectionality", "B", 0x627), 2);
        assert_eq!(about("toTitleCase", "I", 0x1c6), 0x1c5);
    }
}
