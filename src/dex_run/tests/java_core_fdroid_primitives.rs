use super::super::*;
use super::helpers::*;

fn string_value(text: &str) -> DexValue {
    DexValue::String(std::rc::Rc::from(text))
}

fn invoke_int(program: &DexProgram, method: &DexMethodId, arguments: Vec<DexValue>) -> Option<i32> {
    match program.invoke_builtin_method(method, Some(&test_invocation(arguments))) {
        Some(DexExecutionResult::Int(value)) => Some(value),
        _ => None,
    }
}

fn invoke_value(
    program: &DexProgram,
    method: &DexMethodId,
    arguments: Vec<DexValue>,
) -> Option<DexValue> {
    match program.invoke_builtin_method(method, Some(&test_invocation(arguments))) {
        Some(DexExecutionResult::Value(value)) => Some(value),
        _ => None,
    }
}

#[test]
fn libcore_character_is_letter_or_digit_follows_unicode_general_categories() {
    // cite: libcore Character.java#isLetterOrDigit
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/lang/Character;", "isLetterOrDigit", "Z", &["C"]);
    let expected = [
        ('a' as i32, 1),
        ('Z' as i32, 1),
        ('5' as i32, 1),
        (0x00e9, 1),
        (0x0663, 1),
        (0x4e2d, 1),
        ('_' as i32, 0),
        (' ' as i32, 0),
        ('.' as i32, 0),
        ('-' as i32, 0),
        (0x20ac, 0),
        (0xd800, 0),
        (0xdfff, 0),
        (-1, 0),
    ];
    for (code_unit, result) in expected {
        assert_eq!(
            invoke_int(&program, &method, vec![DexValue::Int(code_unit)]),
            Some(result),
            "isLetterOrDigit({code_unit:#x})"
        );
    }
}

#[test]
fn libcore_character_is_digit_accepts_decimal_digits_of_every_script() {
    // cite: libcore Character.java#isDigit
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/lang/Character;", "isDigit", "Z", &["C"]);
    for (code_unit, result) in [
        ('7' as i32, 1),
        (0x0663, 1),
        (0xff17, 1),
        ('a' as i32, 0),
        (0x00bd, 0),
        (0xd800, 0),
    ] {
        assert_eq!(
            invoke_int(&program, &method, vec![DexValue::Int(code_unit)]),
            Some(result),
            "isDigit({code_unit:#x})"
        );
    }
}

#[test]
fn libcore_character_to_lower_case_uses_the_simple_case_mapping() {
    // cite: libcore Character.java#toLowerCase
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/lang/Character;", "toLowerCase", "C", &["C"]);
    let expected = [
        ('A' as i32, 'a' as i32),
        ('z' as i32, 'z' as i32),
        ('5' as i32, '5' as i32),
        (0x00c9, 0x00e9),
        (0x03a3, 0x03c3),
        (0x0416, 0x0436),
        (0x0130, 'i' as i32),
        (0x00df, 0x00df),
        (0xd800, 0xd800),
    ];
    for (code_unit, lower) in expected {
        assert_eq!(
            invoke_int(&program, &method, vec![DexValue::Int(code_unit)]),
            Some(lower),
            "toLowerCase({code_unit:#x})"
        );
    }
}

#[test]
fn libcore_character_upper_case_uses_the_simple_case_mapping() {
    // cite: libcore Character.java#toUpperCase, isUpperCase
    let program = DexProgram::new(Vec::new());
    let to_upper = test_method("Ljava/lang/Character;", "toUpperCase", "C", &["C"]);
    let is_upper = test_method("Ljava/lang/Character;", "isUpperCase", "Z", &["C"]);
    let expected = [
        ('a' as i32, 'A' as i32, 0),
        ('Z' as i32, 'Z' as i32, 1),
        ('5' as i32, '5' as i32, 0),
        (0x00e9, 0x00c9, 0),
        (0x00c9, 0x00c9, 1),
        (0x00df, 0x00df, 0),
        (0xd800, 0xd800, 0),
    ];
    for (code_unit, upper, is_upper_case) in expected {
        assert_eq!(
            invoke_int(&program, &to_upper, vec![DexValue::Int(code_unit)]),
            Some(upper),
            "toUpperCase({code_unit:#x})"
        );
        assert_eq!(
            invoke_int(&program, &is_upper, vec![DexValue::Int(code_unit)]),
            Some(is_upper_case),
            "isUpperCase({code_unit:#x})"
        );
    }
}

#[test]
fn libcore_string_value_of_boolean_is_true_or_false() {
    // cite: libcore String.java#valueOf
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/lang/String;",
        "valueOf",
        "Ljava/lang/String;",
        &["Z"],
    );
    assert_eq!(
        invoke_value(&program, &method, vec![DexValue::Int(1)]),
        Some(string_value("true"))
    );
    assert_eq!(
        invoke_value(&program, &method, vec![DexValue::Int(0)]),
        Some(string_value("false"))
    );
}

#[test]
fn libcore_string_region_matches_follows_the_javadoc_bounds() {
    // cite: libcore String.java#regionMatches
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/lang/String;",
        "regionMatches",
        "Z",
        &["I", "Ljava/lang/String;", "I", "I"],
    );
    let cases = [
        ("Hello World", 6, "World", 0, 5, 1),
        ("Hello World", 6, "World", 0, 6, 0),
        ("Hello World", 6, "Worlds", 1, 5, 0),
        ("Hello World", 0, "hello", 0, 5, 0),
        ("Hello World", -1, "World", 0, 5, 0),
        ("Hello World", 6, "World", -1, 5, 0),
        ("Hello World", 11, "World", 0, 0, 1),
        ("Hello World", 12, "World", 0, 0, 0),
        ("Hello World", 3, "World", 2, -4, 1),
    ];
    for (text, text_offset, other, other_offset, length, result) in cases {
        assert_eq!(
            invoke_int(
                &program,
                &method,
                vec![
                    string_value(text),
                    DexValue::Int(text_offset),
                    string_value(other),
                    DexValue::Int(other_offset),
                    DexValue::Int(length),
                ]
            ),
            Some(result),
            "{text:?}.regionMatches({text_offset}, {other:?}, {other_offset}, {length})"
        );
    }
}

#[test]
fn libcore_arrays_copy_of_char_truncates_and_pads_with_nul() {
    // cite: libcore Arrays.java#copyOf
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/util/Arrays;", "copyOf", "[C", &["[C", "I"]);
    let source = program.allocate_filled_array(
        "[C".to_owned(),
        vec![DexValue::Int('a' as i32), DexValue::Int('b' as i32)],
    );

    let grown = invoke_value(&program, &method, vec![source.clone(), DexValue::Int(4)])
        .expect("copyOf([C,I) should return an array");
    assert_eq!(value_class_descriptor(&grown), Some("[C"));
    assert_eq!(
        program.array_to_vec(&grown),
        Some(vec![
            DexValue::Int('a' as i32),
            DexValue::Int('b' as i32),
            DexValue::Int(0),
            DexValue::Int(0)
        ])
    );

    let shrunk = invoke_value(&program, &method, vec![source, DexValue::Int(1)])
        .expect("copyOf([C,I) should return an array");
    assert_eq!(
        program.array_to_vec(&shrunk),
        Some(vec![DexValue::Int('a' as i32)])
    );
}

#[test]
fn libcore_arrays_copy_of_with_class_takes_the_requested_array_type() {
    // cite: libcore Arrays.java#copyOf
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/util/Arrays;",
        "copyOf",
        "[Ljava/lang/Object;",
        &["[Ljava/lang/Object;", "I", "Ljava/lang/Class;"],
    );
    let source = program.allocate_filled_array(
        "[Ljava/lang/Object;".to_owned(),
        vec![string_value("one"), string_value("two")],
    );
    let string_array_class =
        DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:[Ljava/lang/String;"));

    let copy = invoke_value(
        &program,
        &method,
        vec![source, DexValue::Int(3), string_array_class],
    )
    .expect("copyOf(T[],int,Class) should return an array");
    assert_eq!(value_class_descriptor(&copy), Some("[Ljava/lang/String;"));
    assert_eq!(
        program.array_to_vec(&copy),
        Some(vec![
            string_value("one"),
            string_value("two"),
            DexValue::Null
        ])
    );
}

#[test]
fn libcore_enum_map_stores_entries_by_enum_key() {
    // cite: libcore EnumMap.java#put, get, size
    let program = DexProgram::new(Vec::new());
    let map = program.allocate_object("Ljava/util/EnumMap;".to_owned());
    let red = program.allocate_object("Lcom/example/Color;".to_owned());
    let green = program.allocate_object("Lcom/example/Color;".to_owned());
    let init = test_method("Ljava/util/EnumMap;", "<init>", "V", &["Ljava/lang/Class;"]);
    let put = test_method(
        "Ljava/util/EnumMap;",
        "put",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;", "Ljava/lang/Object;"],
    );
    let get = test_method(
        "Ljava/util/EnumMap;",
        "get",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;"],
    );
    let size = test_method("Ljava/util/EnumMap;", "size", "I", &[]);

    assert_eq!(
        program.invoke_builtin_method(
            &init,
            Some(&test_invocation(vec![
                map.clone(),
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Lcom/example/Color;")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke_value(
            &program,
            &put,
            vec![map.clone(), red.clone(), string_value("first")]
        ),
        Some(DexValue::Null)
    );
    invoke_value(
        &program,
        &put,
        vec![map.clone(), green.clone(), string_value("second")],
    );
    assert_eq!(
        invoke_value(&program, &get, vec![map.clone(), red.clone()]),
        Some(string_value("first"))
    );
    assert_eq!(
        invoke_value(
            &program,
            &put,
            vec![map.clone(), red.clone(), string_value("again")]
        ),
        Some(string_value("first"))
    );
    assert_eq!(
        invoke_value(&program, &get, vec![map.clone(), green]),
        Some(string_value("second"))
    );
    assert_eq!(invoke_int(&program, &size, vec![map]), Some(2));
}

#[test]
fn libcore_soft_reference_returns_its_referent() {
    // cite: libcore SoftReference.java#SoftReference, get
    let program = DexProgram::new(Vec::new());
    let reference = program.allocate_object("Ljava/lang/ref/SoftReference;".to_owned());
    let referent = program.allocate_object("Lcom/example/Referent;".to_owned());
    let init = test_method(
        "Ljava/lang/ref/SoftReference;",
        "<init>",
        "V",
        &["Ljava/lang/Object;"],
    );
    let get = test_method(
        "Ljava/lang/ref/SoftReference;",
        "get",
        "Ljava/lang/Object;",
        &[],
    );

    assert_eq!(
        program.invoke_builtin_method(
            &init,
            Some(&test_invocation(vec![reference.clone(), referent.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke_value(&program, &get, vec![reference]),
        Some(referent)
    );
}

#[test]
fn libcore_throwable_get_cause_and_localized_message_read_the_stored_state() {
    // cite: libcore Throwable.java#getCause, getLocalizedMessage
    let program = DexProgram::new(Vec::new());
    let exception = program.allocate_object("Ljava/lang/RuntimeException;".to_owned());
    let cause = program.allocate_object("Ljava/lang/IllegalStateException;".to_owned());
    let init = test_method(
        "Ljava/lang/RuntimeException;",
        "<init>",
        "V",
        &["Ljava/lang/String;", "Ljava/lang/Throwable;"],
    );
    let get_cause = test_method(
        "Ljava/lang/Throwable;",
        "getCause",
        "Ljava/lang/Throwable;",
        &[],
    );
    let get_localized_message = test_method(
        "Ljava/lang/Throwable;",
        "getLocalizedMessage",
        "Ljava/lang/String;",
        &[],
    );
    let bare = program.allocate_object("Ljava/lang/RuntimeException;".to_owned());

    assert_eq!(
        program.invoke_builtin_method(
            &init,
            Some(&test_invocation(vec![
                exception.clone(),
                string_value("boom"),
                cause.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke_value(&program, &get_cause, vec![exception.clone()]),
        Some(cause)
    );
    assert_eq!(
        invoke_value(&program, &get_localized_message, vec![exception]),
        Some(string_value("boom"))
    );
    assert_eq!(
        invoke_value(&program, &get_cause, vec![bare.clone()]),
        Some(DexValue::Null)
    );
    assert_eq!(
        invoke_value(&program, &get_localized_message, vec![bare]),
        Some(DexValue::Null)
    );
}

#[test]
fn libcore_collections_shuffle_permutes_the_list_in_place() {
    // cite: libcore Collections.java#shuffle
    let program = DexProgram::new(Vec::new());
    let shuffle = test_method(
        "Ljava/util/Collections;",
        "shuffle",
        "V",
        &["Ljava/util/List;"],
    );
    let original: Vec<DexValue> = (0..8).map(DexValue::Int).collect();
    let mut changed_order = false;

    for _ in 0..20 {
        let list = program.allocate_object("Ljava/util/ArrayList;".to_owned());
        program
            .runtime
            .framework
            .collections
            .borrow_mut()
            .list_entries
            .insert(map_identity_key(&list), original.clone());

        assert_eq!(
            program.invoke_builtin_method(&shuffle, Some(&test_invocation(vec![list.clone()]))),
            Some(DexExecutionResult::Void)
        );
        let mut shuffled = program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&list))
            .cloned()
            .expect("list should still exist");
        changed_order |= shuffled != original;
        let mut numbers: Vec<i32> = shuffled
            .drain(..)
            .map(|value| match value {
                DexValue::Int(number) => number,
                other => panic!("unexpected element {other:?}"),
            })
            .collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (0..8).collect::<Vec<i32>>());
    }

    assert!(changed_order, "20 shuffles of 8 elements never reordered");
}

#[test]
fn frameworks_base_uri_build_upon_append_encoded_path_build() {
    // cite: frameworks-base Uri.java#buildUpon, appendEncodedPath, build
    let program = DexProgram::new(Vec::new());
    let parse = test_method(
        "Landroid/net/Uri;",
        "parse",
        "Landroid/net/Uri;",
        &["Ljava/lang/String;"],
    );
    let build_upon = test_method(
        "Landroid/net/Uri;",
        "buildUpon",
        "Landroid/net/Uri$Builder;",
        &[],
    );
    let append_encoded_path = test_method(
        "Landroid/net/Uri$Builder;",
        "appendEncodedPath",
        "Landroid/net/Uri$Builder;",
        &["Ljava/lang/String;"],
    );
    let build = test_method(
        "Landroid/net/Uri$Builder;",
        "build",
        "Landroid/net/Uri;",
        &[],
    );
    let to_string = test_method("Landroid/net/Uri;", "toString", "Ljava/lang/String;", &[]);

    let cases = [
        (
            "https://f-droid.org/repo",
            "index-v2.jar",
            "https://f-droid.org/repo/index-v2.jar",
        ),
        (
            "https://f-droid.org/repo/",
            "index-v2.jar",
            "https://f-droid.org/repo/index-v2.jar",
        ),
        ("https://f-droid.org", "repo", "https://f-droid.org/repo"),
        (
            "https://f-droid.org/repo?a=b#frag",
            "icons/x.png",
            "https://f-droid.org/repo/icons/x.png?a=b#frag",
        ),
    ];
    for (start, segment, expected) in cases {
        let uri = invoke_value(&program, &parse, vec![string_value(start)])
            .expect("Uri.parse should return a Uri");
        let builder = invoke_value(&program, &build_upon, vec![uri]).expect("buildUpon");
        let builder = invoke_value(
            &program,
            &append_encoded_path,
            vec![builder, string_value(segment)],
        )
        .expect("appendEncodedPath");
        let built = invoke_value(&program, &build, vec![builder]).expect("build");
        assert_eq!(
            invoke_value(&program, &to_string, vec![built]),
            Some(string_value(expected)),
            "{start} + {segment}"
        );
    }
}

#[test]
fn libcore_string_region_matches_ignore_case_compares_case_folded_units() {
    // cite: libcore String.java#regionMatches
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/lang/String;",
        "regionMatches",
        "Z",
        &["Z", "I", "Ljava/lang/String;", "I", "I"],
    );
    let run = |ignore_case: i32, this_offset: i32, other: &str, other_offset: i32, length: i32| {
        invoke_int(
            &program,
            &method,
            vec![
                string_value("Hello World"),
                DexValue::Int(ignore_case),
                DexValue::Int(this_offset),
                string_value(other),
                DexValue::Int(other_offset),
                DexValue::Int(length),
            ],
        )
    };
    assert_eq!(run(1, 6, "WORLD", 0, 5), Some(1));
    assert_eq!(run(0, 6, "WORLD", 0, 5), Some(0));
    assert_eq!(run(1, 6, "WORLDS", 0, 6), Some(0));
    assert_eq!(run(1, 0, "hello", 0, 0), Some(1));
}

#[test]
fn libcore_byte_value_of_boxes_the_signed_byte() {
    // cite: libcore Byte.java#valueOf, byteValue
    let program = DexProgram::new(Vec::new());
    let value_of = test_method("Ljava/lang/Byte;", "valueOf", "Ljava/lang/Byte;", &["B"]);
    let boxed = invoke_value(&program, &value_of, vec![DexValue::Int(0xfe)]).expect("boxed byte");
    let byte_value = test_method("Ljava/lang/Byte;", "byteValue", "B", &[]);
    assert_eq!(invoke_int(&program, &byte_value, vec![boxed]), Some(-2));
}

#[test]
fn libcore_normalizer_applies_the_unicode_normalization_forms() {
    // cite: libcore Normalizer.java#normalize, isNormalized
    let program = DexProgram::new(Vec::new());
    let form = |name: &str| {
        DexValue::Reference(std::rc::Rc::from(format!(
            "Ljava/text/Normalizer$Form;.{name}"
        )))
    };
    let method = test_method(
        "Ljava/text/Normalizer;",
        "normalize",
        "Ljava/lang/String;",
        &["Ljava/lang/CharSequence;", "Ljava/text/Normalizer$Form;"],
    );
    let normalize = |text: &str, name: &str| {
        invoke_value(&program, &method, vec![string_value(text), form(name)])
    };
    let combining_acute = char::from_u32(0x301).expect("combining acute accent");
    let decomposed = format!("cafe{combining_acute}");
    assert_eq!(
        normalize("f-droid.org", "NFC"),
        Some(string_value("f-droid.org"))
    );
    assert_eq!(normalize("café", "NFD"), Some(string_value(&decomposed)));
    assert_eq!(normalize(&decomposed, "NFC"), Some(string_value("café")));
    assert_eq!(normalize("ﬁ", "NFC"), Some(string_value("ﬁ")));
    assert_eq!(normalize("ﬁ", "NFKC"), Some(string_value("fi")));
    assert_eq!(normalize("x", "BOGUS"), None);

    let is_normalized = test_method(
        "Ljava/text/Normalizer;",
        "isNormalized",
        "Z",
        &["Ljava/lang/CharSequence;", "Ljava/text/Normalizer$Form;"],
    );
    assert_eq!(
        invoke_int(
            &program,
            &is_normalized,
            vec![string_value("café"), form("NFC")]
        ),
        Some(1)
    );
    assert_eq!(
        invoke_int(
            &program,
            &is_normalized,
            vec![string_value("café"), form("NFD")]
        ),
        Some(0)
    );
}

#[test]
fn libcore_string_code_point_at_combines_surrogate_pairs() {
    // cite: libcore String.java#codePointAt
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/lang/String;", "codePointAt", "I", &["I"]);
    let at = |text: &str, index: i32| {
        invoke_int(
            &program,
            &method,
            vec![string_value(text), DexValue::Int(index)],
        )
    };
    assert_eq!(at("A€", 1), Some(0x20ac));
    assert_eq!(at("😀x", 0), Some(0x1f600));
    assert_eq!(at("😀x", 2), Some('x' as i32));
}
