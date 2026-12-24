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
fn a_key_without_a_character_is_a_control_character_so_text_fields_do_not_type_it() {
    // cite: libcore Character.java#isISOControl
    // cite: frameworks-base KeyEvent.java#getUnicodeChar
    use crate::framework::android::view::key_event::{
        key_code_unicode_char, KEYCODE_A, KEYCODE_MOVE_END, KEYCODE_SHIFT_LEFT, META_SHIFT_ON,
    };
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/lang/Character;", "isISOControl", "Z", &["I"]);
    for (code_point, result) in [
        (key_code_unicode_char(KEYCODE_SHIFT_LEFT, META_SHIFT_ON), 1),
        (key_code_unicode_char(KEYCODE_MOVE_END, 0), 1),
        (key_code_unicode_char(KEYCODE_A, META_SHIFT_ON), 0),
        (0x9f, 1),
        (0xa0, 0),
    ] {
        assert_eq!(
            invoke_int(&program, &method, vec![DexValue::Int(code_point)]),
            Some(result),
            "isISOControl({code_point:#x})"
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

// cite: libcore String.java#startsWith
#[test]
fn libcore_string_starts_with_counts_the_offset_in_utf16_units() {
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/lang/String;",
        "startsWith",
        "Z",
        &["Ljava/lang/String;", "I"],
    );
    for (text, prefix, offset, expected) in [
        ("video.mov", ".mov", 5, 1),
        ("video.mov", ".mov", 4, 0),
        ("\u{1f600}ab", "ab", 2, 1),
        ("abc", "", 3, 1),
        ("abc", "", 4, 0),
        ("abc", "a", -1, 0),
    ] {
        let arguments = vec![
            string_value(text),
            string_value(prefix),
            DexValue::Int(offset),
        ];
        assert_eq!(
            invoke_int(&program, &method, arguments),
            Some(expected),
            "{text:?}.startsWith({prefix:?}, {offset})"
        );
    }
}

// cite: libcore Arrays.java#sort, binarySearch, copyOf
#[test]
fn libcore_arrays_sort_and_search_longs_and_copy_bytes() {
    let program = DexProgram::new(Vec::new());
    let times = program.allocate_filled_array(
        "[J".to_owned(),
        vec![
            DexValue::Long(i64::MAX),
            DexValue::Long(-5),
            DexValue::Long(0),
        ],
    );
    let sort = test_method("Ljava/util/Arrays;", "sort", "V", &["[J"]);
    assert_eq!(
        program.invoke_builtin_method(&sort, Some(&test_invocation(vec![times.clone()]))),
        Some(DexExecutionResult::Void)
    );
    let search = test_method("Ljava/util/Arrays;", "binarySearch", "I", &["[J", "J"]);
    for (key, expected) in [(i64::MAX, 2), (1, -3), (-6, -1)] {
        let arguments = vec![times.clone(), DexValue::Long(key), DexValue::Long(key)];
        assert_eq!(invoke_int(&program, &search, arguments), Some(expected));
    }

    let bytes = program.allocate_filled_array("[B".to_owned(), vec![DexValue::Int(-1)]);
    let copy = test_method("Ljava/util/Arrays;", "copyOf", "[B", &["[B", "I"]);
    let grown = invoke_value(&program, &copy, vec![bytes, DexValue::Int(2)]).expect("copy");
    assert_eq!(value_class_descriptor(&grown), Some("[B"));
    assert_eq!(
        program.array_to_vec(&grown),
        Some(vec![DexValue::Int(-1), DexValue::Int(0)])
    );
}

// cite: libcore Locale.java#getISOLanguages, getISO3Language
#[test]
fn libcore_every_iso_language_has_its_own_three_letter_code() {
    let program = DexProgram::new(Vec::new());
    let locale = "Ljava/util/Locale;";
    let string = "Ljava/lang/String;";
    let list = test_method(locale, "getISOLanguages", "[Ljava/lang/String;", &[]);
    let languages = invoke_value(&program, &list, Vec::new()).expect("languages");
    let mut codes = std::collections::HashMap::new();
    for language in program.array_to_vec(&languages).expect("array") {
        let instance = program.allocate_object(locale.to_owned());
        program.invoke_builtin_method(
            &test_method(locale, "<init>", "V", &[string]),
            Some(&test_invocation(vec![instance.clone(), language.clone()])),
        );
        let code = invoke_value(
            &program,
            &test_method(locale, "getISO3Language", string, &[]),
            vec![instance],
        );
        let Some(DexValue::String(code)) = code else {
            panic!("{language:?} has no three-letter code");
        };
        assert_eq!(codes.insert(code.to_string(), language), None);
    }
    assert_eq!(codes.get("heb"), Some(&string_value("he")));
    assert_eq!(codes.get("eng"), Some(&string_value("en")));
}

// cite: frameworks-base LongSparseArray.java#put, get, keyAt, valueAt, removeAt, size
#[test]
fn long_sparse_array_keeps_its_entries_in_key_order() {
    let program = DexProgram::new(Vec::new());
    let class = "Landroid/util/LongSparseArray;";
    let object = "Ljava/lang/Object;";
    let array = program.allocate_object(class.to_owned());
    let call = |name: &str, returns: &str, parameters: &[&str], arguments: &[DexValue]| {
        let mut all = vec![array.clone()];
        all.extend_from_slice(arguments);
        program
            .invoke_builtin_method(
                &test_method(class, name, returns, parameters),
                Some(&test_invocation(all)),
            )
            .expect(name)
    };
    let far = i64::from(i32::MAX) + 7;
    for (key, text) in [(far, "far"), (-1, "old"), (3, "near"), (-1, "first")] {
        let arguments = [DexValue::Long(key), DexValue::Long(key), string_value(text)];
        call("put", "V", &["J", object], &arguments);
    }
    assert_eq!(call("size", "I", &[], &[]), DexExecutionResult::Int(3));
    call("removeAt", "V", &["I"], &[DexValue::Int(1)]);
    assert_eq!(
        call("keyAt", "J", &["I"], &[DexValue::Int(1)]),
        DexExecutionResult::Value(DexValue::Long(far))
    );
    assert_eq!(
        call("valueAt", object, &["I"], &[DexValue::Int(0)]),
        DexExecutionResult::Value(string_value("first"))
    );
    assert_eq!(
        call(
            "get",
            object,
            &["J"],
            &[DexValue::Long(3), DexValue::Long(3)]
        ),
        DexExecutionResult::Value(DexValue::Null)
    );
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
fn log_stack_trace_text_names_the_causes_and_hides_unknown_hosts() {
    // cite: frameworks-base Log.java#getStackTraceString
    let program = DexProgram::new(Vec::new());
    let stack_text = test_method(
        "Landroid/util/Log;",
        "getStackTraceString",
        "Ljava/lang/String;",
        &["Ljava/lang/Throwable;"],
    );
    let init = test_method(
        "Ljava/lang/RuntimeException;",
        "<init>",
        "V",
        &["Ljava/lang/String;", "Ljava/lang/Throwable;"],
    );
    let caused_by = |cause: &str| {
        let exception = program.allocate_object("Ljava/lang/RuntimeException;".to_owned());
        let cause = program.allocate_object(cause.to_owned());
        assert_eq!(
            program.invoke_builtin_method(
                &init,
                Some(&test_invocation(vec![
                    exception.clone(),
                    string_value("boom"),
                    cause
                ]))
            ),
            Some(DexExecutionResult::Void)
        );
        exception
    };

    assert_eq!(
        invoke_value(
            &program,
            &stack_text,
            vec![caused_by("Ljava/lang/IllegalStateException;")]
        ),
        Some(string_value(
            "java.lang.RuntimeException: boom\nCaused by: java.lang.IllegalStateException\n"
        ))
    );
    assert_eq!(
        invoke_value(
            &program,
            &stack_text,
            vec![caused_by("Ljava/net/UnknownHostException;")]
        ),
        Some(string_value(""))
    );
    assert_eq!(
        invoke_value(&program, &stack_text, vec![DexValue::Null]),
        Some(string_value(""))
    );
}

#[test]
fn display_manager_has_only_the_default_display() {
    // cite: frameworks-base DisplayManager.java#getDisplay
    // cite: frameworks-base Display.java#getMode, getSupportedModes
    let program = DexProgram::new(Vec::new());
    let context = program.allocate_object("Landroid/app/Application;".to_owned());
    let get_service = test_method(
        "Landroid/content/Context;",
        "getSystemService",
        "Ljava/lang/Object;",
        &["Ljava/lang/String;"],
    );
    let get_display = test_method(
        "Landroid/hardware/display/DisplayManager;",
        "getDisplay",
        "Landroid/view/Display;",
        &["I"],
    );
    let display_class = "Landroid/view/Display;";
    let mode_class = "Landroid/view/Display$Mode;";

    let manager = invoke_value(
        &program,
        &get_service,
        vec![context, string_value("display")],
    )
    .expect("display service");
    let display = invoke_value(
        &program,
        &get_display,
        vec![manager.clone(), DexValue::Int(0)],
    )
    .expect("default display");
    assert_eq!(
        invoke_value(&program, &get_display, vec![manager, DexValue::Int(1)]),
        Some(DexValue::Null)
    );

    let mode = invoke_value(
        &program,
        &test_method(display_class, "getMode", mode_class, &[]),
        vec![display.clone()],
    )
    .expect("mode");
    assert_eq!(
        invoke_int(
            &program,
            &test_method(mode_class, "getPhysicalWidth", "I", &[]),
            vec![mode]
        ),
        invoke_int(
            &program,
            &test_method(display_class, "getWidth", "I", &[]),
            vec![display]
        )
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

#[test]
fn frameworks_base_formatter_file_size_uses_si_units_and_aosp_rounding() {
    // cite: frameworks-base Formatter.java#formatFileSize, formatShortFileSize, roundBytes
    let program = DexProgram::new(Vec::new());
    let context = program.allocate_object("Landroid/content/Context;".to_owned());
    let params = &["Landroid/content/Context;", "J"];
    let format = test_method(
        "Landroid/text/format/Formatter;",
        "formatFileSize",
        "Ljava/lang/String;",
        params,
    );
    let format_short = test_method(
        "Landroid/text/format/Formatter;",
        "formatShortFileSize",
        "Ljava/lang/String;",
        params,
    );
    let call = |method: &DexMethodId, context: &DexValue, size: i64| {
        invoke_value(
            &program,
            method,
            vec![context.clone(), DexValue::Long(size), DexValue::Long(size)],
        )
    };
    let cases = [
        (0, "0 B"),
        (900, "900 B"),
        (901, "0.90 kB"),
        (1_500, "1.50 kB"),
        (25_000_000, "25.00 MB"),
        (114_513_511, "115 MB"),
    ];
    for (size, expected) in cases {
        assert_eq!(
            call(&format, &context, size),
            Some(string_value(expected)),
            "formatFileSize({size})"
        );
    }
    assert_eq!(
        call(&format_short, &context, 1_500),
        Some(string_value("1.5 kB"))
    );
    assert_eq!(
        call(&format, &DexValue::Null, 1_500),
        Some(string_value(""))
    );
}

#[test]
fn frameworks_base_uri_from_parts_and_append_path_encode_unreserved_only() {
    // cite: frameworks-base Uri.java#fromParts, appendPath, encode
    let program = DexProgram::new(Vec::new());
    let from_parts = test_method(
        "Landroid/net/Uri;",
        "fromParts",
        "Landroid/net/Uri;",
        &[
            "Ljava/lang/String;",
            "Ljava/lang/String;",
            "Ljava/lang/String;",
        ],
    );
    let to_string = test_method("Landroid/net/Uri;", "toString", "Ljava/lang/String;", &[]);
    let text_of = |uri: DexValue| invoke_value(&program, &to_string, vec![uri]);

    let package = invoke_value(
        &program,
        &from_parts,
        vec![
            string_value("package"),
            string_value("com.example.app"),
            DexValue::Null,
        ],
    )
    .expect("fromParts");
    assert_eq!(
        text_of(package),
        Some(string_value("package:com.example.app"))
    );
    let escaped = invoke_value(
        &program,
        &from_parts,
        vec![
            string_value("mailto"),
            string_value("a b#c"),
            string_value("f g"),
        ],
    )
    .expect("fromParts");
    assert_eq!(
        text_of(escaped),
        Some(string_value("mailto:a%20b%23c#f%20g"))
    );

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
    let append_path = test_method(
        "Landroid/net/Uri$Builder;",
        "appendPath",
        "Landroid/net/Uri$Builder;",
        &["Ljava/lang/String;"],
    );
    let build = test_method(
        "Landroid/net/Uri$Builder;",
        "build",
        "Landroid/net/Uri;",
        &[],
    );
    let base = invoke_value(
        &program,
        &parse,
        vec![string_value("https://f-droid.org/repo")],
    )
    .expect("parse");
    let builder = invoke_value(&program, &build_upon, vec![base]).expect("buildUpon");
    let builder = invoke_value(&program, &append_path, vec![builder, string_value("a b/c")])
        .expect("appendPath");
    let built = invoke_value(&program, &build, vec![builder]).expect("build");
    assert_eq!(
        text_of(built),
        Some(string_value("https://f-droid.org/repo/a%20b%2Fc"))
    );
}

#[test]
fn frameworks_base_intent_create_chooser_wraps_the_target_with_permission_flags() {
    // cite: frameworks-base Intent.java#createChooser, ACTION_CHOOSER, EXTRA_INTENT, EXTRA_TITLE
    let program = DexProgram::new(Vec::new());
    let target = program.allocate_object("Landroid/content/Intent;".to_owned());
    let set_flags = test_method(
        "Landroid/content/Intent;",
        "setFlags",
        "Landroid/content/Intent;",
        &["I"],
    );
    invoke_value(
        &program,
        &set_flags,
        vec![target.clone(), DexValue::Int(0x1000_0001)],
    )
    .expect("setFlags");
    let create_chooser = test_method(
        "Landroid/content/Intent;",
        "createChooser",
        "Landroid/content/Intent;",
        &["Landroid/content/Intent;", "Ljava/lang/CharSequence;"],
    );
    let chooser = invoke_value(
        &program,
        &create_chooser,
        vec![target.clone(), string_value("Share with")],
    )
    .expect("createChooser");

    let call = |name: &str, return_type: &str, parameters: &[&str], arguments: Vec<DexValue>| {
        let method = test_method("Landroid/content/Intent;", name, return_type, parameters);
        invoke_value(&program, &method, arguments).expect(name)
    };
    assert_eq!(
        call(
            "getAction",
            "Ljava/lang/String;",
            &[],
            vec![chooser.clone()]
        ),
        string_value("android.intent.action.CHOOSER")
    );
    let get_flags = test_method("Landroid/content/Intent;", "getFlags", "I", &[]);
    assert_eq!(
        invoke_int(&program, &get_flags, vec![chooser.clone()]),
        Some(1)
    );
    assert_eq!(
        call(
            "getParcelableExtra",
            "Ljava/lang/Object;",
            &["Ljava/lang/String;", "Ljava/lang/Class;"],
            vec![
                chooser.clone(),
                string_value("android.intent.extra.INTENT"),
                DexValue::Reference(std::rc::Rc::from(
                    "Ljava/lang/Class;:Landroid/content/Intent;"
                )),
            ]
        ),
        target
    );
    assert_eq!(
        call(
            "getStringExtra",
            "Ljava/lang/String;",
            &["Ljava/lang/String;"],
            vec![chooser, string_value("android.intent.extra.TITLE")]
        ),
        string_value("Share with")
    );
}

#[test]
fn frameworks_base_intent_set_type_clears_the_data() {
    // cite: frameworks-base Intent.java#setType, setData, getData, getType
    let program = DexProgram::new(Vec::new());
    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let parse = test_method(
        "Landroid/net/Uri;",
        "parse",
        "Landroid/net/Uri;",
        &["Ljava/lang/String;"],
    );
    let set_data = test_method(
        "Landroid/content/Intent;",
        "setData",
        "Landroid/content/Intent;",
        &["Landroid/net/Uri;"],
    );
    let set_type = test_method(
        "Landroid/content/Intent;",
        "setType",
        "Landroid/content/Intent;",
        &["Ljava/lang/String;"],
    );
    let get_data = test_method(
        "Landroid/content/Intent;",
        "getData",
        "Landroid/net/Uri;",
        &[],
    );
    let get_type = test_method(
        "Landroid/content/Intent;",
        "getType",
        "Ljava/lang/String;",
        &[],
    );

    let uri =
        invoke_value(&program, &parse, vec![string_value("package:com.example")]).expect("parse");
    invoke_value(&program, &set_data, vec![intent.clone(), uri]).expect("setData");
    assert_ne!(
        invoke_value(&program, &get_data, vec![intent.clone()]),
        Some(DexValue::Null)
    );
    let returned = invoke_value(
        &program,
        &set_type,
        vec![intent.clone(), string_value("text/plain")],
    );
    assert_eq!(returned, Some(intent.clone()));
    assert_eq!(
        invoke_value(&program, &get_data, vec![intent.clone()]),
        Some(DexValue::Null)
    );
    assert_eq!(
        invoke_value(&program, &get_type, vec![intent]),
        Some(string_value("text/plain"))
    );
}

#[test]
fn frameworks_base_date_utils_relative_time_span_in_utc() {
    // cite: frameworks-base RelativeDateTimeFormatter.java#getRelativeTimeSpanString
    // cite: cldr dateFields.json#en day-short, hour-short, minute-short, second-short, week-short
    // cite: frameworks-base DateUtils.java#getRelativeTimeSpanString
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Landroid/text/format/DateUtils;",
        "getRelativeTimeSpanString",
        "Ljava/lang/CharSequence;",
        &["J", "J", "J", "I"],
    );
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const SHOW_DATE_ABBREV: i32 = 0x10 | 0x10000;
    let now = 1_766_000_000_000_i64;
    let call = |time: i64, min_resolution: i64, flags: i32| {
        invoke_value(
            &program,
            &method,
            vec![
                DexValue::Long(time),
                DexValue::Long(time),
                DexValue::Long(now),
                DexValue::Long(now),
                DexValue::Long(min_resolution),
                DexValue::Long(min_resolution),
                DexValue::Int(flags),
            ],
        )
    };
    let cases = [
        (now - 5_000, 0, "5 seconds ago"),
        (now - MINUTE, 0, "1 minute ago"),
        (now + 42 * MINUTE, 0, "In 42 minutes"),
        (now - 3 * HOUR, 0, "3 hours ago"),
        (now - 3 * DAY, DAY, "3 days ago"),
        (now - DAY, DAY, "Yesterday"),
        (now + DAY, DAY, "Tomorrow"),
        (now, DAY, "Today"),
        (now - 2 * 7 * DAY, 7 * DAY, "2 weeks ago"),
    ];
    for (time, min_resolution, expected) in cases {
        assert_eq!(
            call(time, min_resolution, SHOW_DATE_ABBREV),
            Some(string_value(expected)),
            "time {} min {}",
            now - time,
            min_resolution
        );
    }
    let same_year = now - 30 * DAY;
    assert_eq!(
        call(same_year, DAY, SHOW_DATE_ABBREV),
        Some(string_value("Nov 17"))
    );
    let other_year = now - 400 * DAY;
    assert_eq!(
        call(other_year, DAY, SHOW_DATE_ABBREV),
        Some(string_value("Nov 12, 2024"))
    );
    const ABBREV_RELATIVE: i32 = 0x40000;
    let short_cases = [
        (now - 5_000, 0, "5 sec. ago"),
        (now + 42 * MINUTE, 0, "In 42 min."),
        (now - 3 * HOUR, 0, "3 hr. ago"),
        (now - 3 * DAY, DAY, "3 days ago"),
        (now - 2 * 7 * DAY, 7 * DAY, "2 wk. ago"),
    ];
    for (time, min_resolution, expected) in short_cases {
        assert_eq!(
            call(time, min_resolution, ABBREV_RELATIVE),
            Some(string_value(expected))
        );
    }
    assert_eq!(call(other_year, DAY, 0x1 | 0x10), None);
}

#[test]
fn libcore_idn_to_ascii_passes_ascii_hosts_and_leaves_unicode_missing() {
    // cite: libcore IDN.java#toASCII
    let program = DexProgram::new(Vec::new());
    let to_ascii = test_method(
        "Ljava/net/IDN;",
        "toASCII",
        "Ljava/lang/String;",
        &["Ljava/lang/String;"],
    );

    assert_eq!(
        invoke_value(&program, &to_ascii, vec![string_value("duckduckgo.com")]),
        Some(string_value("duckduckgo.com"))
    );
    assert_eq!(
        invoke_value(&program, &to_ascii, vec![string_value("bücher.example")]),
        None
    );
}

#[test]
fn libcore_optional_of_nullable_wraps_and_reads_back_a_value() {
    // cite: libcore Optional.java#ofNullable, isPresent, get, orElse
    let program = DexProgram::new(Vec::new());
    let optional = "Ljava/util/Optional;";
    let object = "Ljava/lang/Object;";
    let of_nullable = test_method(optional, "ofNullable", optional, &[object]);
    let is_present = test_method(optional, "isPresent", "Z", &[]);
    let get = test_method(optional, "get", object, &[]);
    let or_else = test_method(optional, "orElse", object, &[object]);

    let present = invoke_value(&program, &of_nullable, vec![string_value("on")]).expect("optional");
    assert_eq!(
        invoke_int(&program, &is_present, vec![present.clone()]),
        Some(1)
    );
    assert_eq!(
        invoke_value(&program, &get, vec![present.clone()]),
        Some(string_value("on"))
    );
    assert_eq!(
        invoke_value(&program, &or_else, vec![present, string_value("off")]),
        Some(string_value("on"))
    );

    let absent = invoke_value(&program, &of_nullable, vec![DexValue::Null]).expect("optional");
    assert_eq!(
        invoke_int(&program, &is_present, vec![absent.clone()]),
        Some(0)
    );
    assert_eq!(
        invoke_value(
            &program,
            &or_else,
            vec![absent.clone(), string_value("off")]
        ),
        Some(string_value("off"))
    );
    assert!(matches!(
        program.invoke_builtin_method(&get, Some(&test_invocation(vec![absent]))),
        Some(DexExecutionResult::Throw(_))
    ));
}
