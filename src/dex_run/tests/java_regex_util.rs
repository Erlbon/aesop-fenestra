use super::super::*;
use super::helpers::*;

#[test]
fn builtin_regex_pattern_matcher_tracks_find_groups_and_utf16_indices() {
    let program = DexProgram::new(Vec::new());
    let compile = DexMethodId {
        class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
        name: "compile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/regex/Pattern;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let matcher_method = DexMethodId {
        class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
        name: "matcher".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/regex/Matcher;".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let find = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "find".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let find_from = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "find".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let matcher_pattern = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "pattern".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/regex/Pattern;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let group = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "group".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let start = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "start".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let end = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "end".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(pattern)) = program.invoke_method(
        &compile,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            r"\d+".to_owned(),
        ))])),
    ) else {
        panic!("Pattern.compile should return a Pattern object");
    };
    assert_eq!(
        value_class_descriptor(&pattern),
        Some("Ljava/util/regex/Pattern;")
    );

    let Some(DexExecutionResult::Value(matcher)) = program.invoke_method(
        &matcher_method,
        Some(&test_invocation(vec![
            pattern.clone(),
            DexValue::String(std::rc::Rc::from("a\u{1f600}12+34")),
        ])),
    ) else {
        panic!("Pattern.matcher should return a Matcher object");
    };
    assert_eq!(
        value_class_descriptor(&matcher),
        Some("Ljava/util/regex/Matcher;")
    );

    let Some(DexExecutionResult::Value(returned_pattern)) = program.invoke_method(
        &matcher_pattern,
        Some(&test_invocation(vec![matcher.clone()])),
    ) else {
        panic!("Matcher.pattern should return a Pattern object");
    };
    assert_eq!(
        value_class_descriptor(&returned_pattern),
        Some("Ljava/util/regex/Pattern;")
    );
    let Some(DexExecutionResult::Value(returned_pattern_matcher)) = program.invoke_method(
        &matcher_method,
        Some(&test_invocation(vec![
            returned_pattern,
            DexValue::String(std::rc::Rc::from("56")),
        ])),
    ) else {
        panic!("returned Pattern should create a Matcher object");
    };
    assert_eq!(
        program.invoke_method(
            &find,
            Some(&test_invocation(vec![returned_pattern_matcher]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    assert_eq!(
        program.invoke_method(&find, Some(&test_invocation(vec![matcher.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&group, Some(&test_invocation(vec![matcher.clone()]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("12")
        )))
    );
    assert_eq!(
        program.invoke_method(&start, Some(&test_invocation(vec![matcher.clone()]))),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(&end, Some(&test_invocation(vec![matcher.clone()]))),
        Some(DexExecutionResult::Int(5))
    );
    assert_eq!(
        program.invoke_method(&find, Some(&test_invocation(vec![matcher.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&group, Some(&test_invocation(vec![matcher]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("34")
        )))
    );

    let Some(DexExecutionResult::Value(matcher_from)) = program.invoke_method(
        &matcher_method,
        Some(&test_invocation(vec![
            pattern,
            DexValue::String(std::rc::Rc::from("a\u{1f600}12+34")),
        ])),
    ) else {
        panic!("Pattern.matcher should return a Matcher object");
    };
    assert_eq!(
        program.invoke_method(
            &find_from,
            Some(&test_invocation(vec![
                matcher_from.clone(),
                DexValue::Int(6)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&group, Some(&test_invocation(vec![matcher_from.clone()]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("34")
        )))
    );
    assert_eq!(
        program.invoke_method(&start, Some(&test_invocation(vec![matcher_from.clone()]))),
        Some(DexExecutionResult::Int(6))
    );
    assert_eq!(
        program.invoke_method(&end, Some(&test_invocation(vec![matcher_from]))),
        Some(DexExecutionResult::Int(8))
    );
}

// cite: libcore Calendar.java#getInstance, setTimeInMillis, getTimeInMillis, get
// cite: libcore GregorianCalendar.java#computeFields
#[test]
fn builtin_calendar_computes_gregorian_fields_from_millis() {
    let program = DexProgram::new(Vec::new());
    let get_instance = DexMethodId {
        class_descriptor: "Ljava/util/Calendar;".to_owned(),
        name: "getInstance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Calendar;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_time_in_millis = DexMethodId {
        class_descriptor: "Ljava/util/Calendar;".to_owned(),
        name: "setTimeInMillis".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/Calendar;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(cal)) = program.invoke_method(&get_instance, None) else {
        panic!("Calendar.getInstance() should return a Calendar object");
    };
    assert!(matches!(cal, DexValue::Object(_)));

    assert_eq!(
        program.invoke_method(
            &set_time_in_millis,
            Some(&test_invocation(vec![
                cal.clone(),
                DexValue::Long(1_733_832_615_000),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![cal.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(2024))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![cal.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Int(11))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![cal.clone(), DexValue::Int(5)]))
        ),
        Some(DexExecutionResult::Int(10))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![
                cal.clone(),
                DexValue::Int(ANDROID_CALENDAR_HOUR_OF_DAY),
            ]))
        ),
        Some(DexExecutionResult::Int(12))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![cal.clone(), DexValue::Int(12)]))
        ),
        Some(DexExecutionResult::Int(10))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![cal, DexValue::Int(13)]))),
        Some(DexExecutionResult::Int(15))
    );
}

#[test]
fn builtin_kotlin_platform_random_returns_bootstrap_random() {
    let program = DexProgram::new(Vec::new());
    for class_descriptor in ["Lo8/a;", "LB1/a;"] {
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "a".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: "Ljava/util/Random;".to_owned(),
                parameters: Vec::new(),
            },
        };

        assert_eq!(
            program.invoke_method(&method, None),
            Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Ljava/util/Random;.bootstrap")
            )))
        );
    }
}

// cite: libcore Random.java#Random, nextInt, next
#[test]
fn libcore_random_next_int_bound_uses_next_31_seed_sequence() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/Random;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Random;".to_owned(),
        name: "nextInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let random = DexValue::Reference(std::rc::Rc::from("Ljava/util/Random;:seed-zero"));
    let constructor_invocation = test_invocation(vec![random.clone(), DexValue::Long(0)]);
    let invocation = test_invocation(vec![random.clone(), DexValue::Int(65536)]);
    let invalid_bound = test_invocation(vec![random, DexValue::Int(0)]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(47904))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(54489))
    );
    assert_eq!(program.invoke_method(&method, Some(&invalid_bound)), None);
}

// cite: libcore Random.java#Random, nextInt, next
#[test]
fn libcore_random_next_int_no_arg_uses_next_32_seed_sequence() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/Random;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let next_int = DexMethodId {
        class_descriptor: "Ljava/util/Random;".to_owned(),
        name: "nextInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let random = DexValue::Reference(std::rc::Rc::from("Ljava/util/Random;:seed-zero"));
    let constructor_invocation = test_invocation(vec![random.clone(), DexValue::Long(0)]);
    let invocation = test_invocation(vec![random]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&next_int, Some(&invocation)),
        Some(DexExecutionResult::Int(-1155484576))
    );
}

// cite: libcore Pattern.java#quote
#[test]
fn pattern_quote_wraps_literal_and_escapes_embedded_terminator() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
        name: "quote".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "a.b"
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("\\Qa.b\\E")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "a\\Eb"
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("\\Qa\\E\\\\E\\Qb\\E")
        )))
    );
}

// cite: libcore Pattern.java#compile, CASE_INSENSITIVE, UNICODE_CASE, RemoveQEQuoting
#[test]
fn pattern_compile_with_flags_accepts_quoted_navigation_deep_link_pattern() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
        name: "compile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLI".to_owned(),
            return_type: "Ljava/util/regex/Pattern;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };

    let result = program.invoke_method(
        &method,
        Some(&test_invocation(vec![
            DexValue::String(std::rc::Rc::from(
                "^\\Qandroid-app://androidx.navigation/settings\\E($|(\\?(.)*)|(#(.)*))",
            )),
            DexValue::Int(0x42),
        ])),
    );

    assert!(matches!(
        result,
        Some(DexExecutionResult::Value(DexValue::Object(_)))
    ));
}

// cite: libcore Pattern.java#RemoveQEQuoting
#[test]
fn translate_java_regex_quoting_escapes_quoted_sections_only() {
    assert_eq!(translate_java_regex_quoting("a.b"), "a.b");
    assert_eq!(translate_java_regex_quoting("\\Qa.b\\Ec."), "a\\.bc.");
    assert_eq!(translate_java_regex_quoting("\\Qx(y\\E"), "x\\(y");
    assert_eq!(translate_java_regex_quoting("\\\\Q"), "\\\\Q");
}

#[test]
fn builtin_matcher_matches_forces_lazy_optional_group_to_span_whole_input() {
    // cite: libcore Matcher.java#matches
    let program = DexProgram::new(Vec::new());
    let compile = DexMethodId {
        class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
        name: "compile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/regex/Pattern;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let matcher_method = DexMethodId {
        class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
        name: "matcher".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/regex/Matcher;".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let matches = DexMethodId {
        class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
        name: "matches".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(pattern)) = program.invoke_method(
        &compile,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "(.+?)?",
        ))])),
    ) else {
        panic!("Pattern.compile did not return a pattern");
    };
    let Some(DexExecutionResult::Value(matcher)) = program.invoke_method(
        &matcher_method,
        Some(&test_invocation(vec![
            pattern,
            DexValue::String(std::rc::Rc::from("-657931")),
        ])),
    ) else {
        panic!("Pattern.matcher did not return a matcher");
    };

    assert_eq!(
        program.invoke_method(&matches, Some(&test_invocation(vec![matcher]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn matcher_region_looking_at_with_default_and_kotlin_match_at_bounds() {
    // cite: libcore Matcher.java#region, lookingAt, useAnchoringBounds, useTransparentBounds
    let program = DexProgram::new(Vec::new());
    let call = |class: &str, name: &str, ret: &str, params: &[&str], args: Vec<DexValue>| {
        program
            .invoke_method(
                &test_method(class, name, ret, params),
                Some(&test_invocation(args)),
            )
            .expect("handled")
    };
    let value = |result: DexExecutionResult| match result {
        DexExecutionResult::Value(value) => value,
        other => panic!("expected value, got {other:?}"),
    };
    let pattern = value(call(
        "Ljava/util/regex/Pattern;",
        "compile",
        "Ljava/util/regex/Pattern;",
        &["Ljava/lang/String;"],
        vec![DexValue::String(std::rc::Rc::from("a+"))],
    ));
    let matcher = value(call(
        "Ljava/util/regex/Pattern;",
        "matcher",
        "Ljava/util/regex/Matcher;",
        &["Ljava/lang/CharSequence;"],
        vec![pattern, DexValue::String(std::rc::Rc::from("xxaab"))],
    ));
    let region = |from: i32, to: i32| {
        call(
            "Ljava/util/regex/Matcher;",
            "region",
            "Ljava/util/regex/Matcher;",
            &["I", "I"],
            vec![matcher.clone(), DexValue::Int(from), DexValue::Int(to)],
        )
    };
    let looking_at = || {
        call(
            "Ljava/util/regex/Matcher;",
            "lookingAt",
            "Z",
            &[],
            vec![matcher.clone()],
        )
    };
    region(2, 5);
    assert_eq!(looking_at(), DexExecutionResult::Int(1));
    let end = call(
        "Ljava/util/regex/Matcher;",
        "end",
        "I",
        &[],
        vec![matcher.clone()],
    );
    assert_eq!(end, DexExecutionResult::Int(4));
    region(1, 5);
    assert_eq!(looking_at(), DexExecutionResult::Int(0));
    for (name, enabled) in [("useAnchoringBounds", 0), ("useTransparentBounds", 1)] {
        call(
            "Ljava/util/regex/Matcher;",
            name,
            "Ljava/util/regex/Matcher;",
            &["Z"],
            vec![matcher.clone(), DexValue::Int(enabled)],
        );
    }
    region(2, 5);
    assert_eq!(looking_at(), DexExecutionResult::Int(1));
    region(1, 5);
    assert_eq!(looking_at(), DexExecutionResult::Int(0));
}

// cite: libcore Pattern.java#compile, Matcher.java#replaceAll
#[test]
fn pattern_supports_lookbehind_and_backreferences() {
    let program = DexProgram::new(Vec::new());
    let replace_with = |pattern: &str, input: &str, replacement: &str| {
        let compile = DexMethodId {
            class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
            name: "compile".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LL".to_owned(),
                return_type: "Ljava/util/regex/Pattern;".to_owned(),
                parameters: vec!["Ljava/lang/String;".to_owned()],
            },
        };
        let matcher = DexMethodId {
            class_descriptor: "Ljava/util/regex/Pattern;".to_owned(),
            name: "matcher".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LL".to_owned(),
                return_type: "Ljava/util/regex/Matcher;".to_owned(),
                parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
            },
        };
        let replace_all = DexMethodId {
            class_descriptor: "Ljava/util/regex/Matcher;".to_owned(),
            name: "replaceAll".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LL".to_owned(),
                return_type: "Ljava/lang/String;".to_owned(),
                parameters: vec!["Ljava/lang/String;".to_owned()],
            },
        };
        let Some(DexExecutionResult::Value(pattern)) = program.invoke_method(
            &compile,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                pattern,
            ))])),
        ) else {
            panic!("Pattern.compile should accept {pattern}");
        };
        let Some(DexExecutionResult::Value(matcher)) = program.invoke_method(
            &matcher,
            Some(&test_invocation(vec![
                pattern,
                DexValue::String(std::rc::Rc::from(input)),
            ])),
        ) else {
            panic!("Pattern.matcher should return a Matcher");
        };
        program.invoke_method(
            &replace_all,
            Some(&test_invocation(vec![
                matcher,
                DexValue::String(std::rc::Rc::from(replacement)),
            ])),
        )
    };

    assert_eq!(
        replace_with("(?<!</p>|ul>|</li>)\n", "a\n<ul>\n</p>\nb", "<br>\n"),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("a<br>\n<ul>\n</p>\nb")
        )))
    );
    assert_eq!(
        replace_with("(\\w)\\1", "aabcc", "$1"),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("abc")
        )))
    );
}

fn new_matcher(program: &DexProgram, pattern: &str, input: DexValue) -> DexValue {
    let value = |outcome: Option<DexExecutionResult>| match outcome {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("no value: {other:?}"),
    };
    let pattern = value(call_builtin(
        program,
        "Ljava/util/regex/Pattern;",
        "compile(Ljava/lang/String;)Ljava/util/regex/Pattern;",
        vec![string_value(pattern)],
    ));
    value(call_builtin(
        program,
        "Ljava/util/regex/Pattern;",
        "matcher(Ljava/lang/CharSequence;)Ljava/util/regex/Matcher;",
        vec![pattern, input],
    ))
}

fn matcher_int(program: &DexProgram, matcher: &DexValue, signature: &str) -> i32 {
    match call_builtin(
        program,
        "Ljava/util/regex/Matcher;",
        signature,
        vec![matcher.clone()],
    ) {
        Some(DexExecutionResult::Int(value)) => value,
        other => panic!("{signature} returned {other:?}"),
    }
}

fn describe_match(program: &DexProgram, matcher: &DexValue, search: &str) -> String {
    let ask = |signature: &str| matcher_int(program, matcher, signature);
    let found = ask(search) != 0;
    let mut text = if found {
        format!("{}-{}", ask("start()I"), ask("end()I"))
    } else {
        "no".to_owned()
    };
    if ask("hitEnd()Z") != 0 {
        text.push('H');
    }
    if found && ask("requireEnd()Z") != 0 {
        text.push('R');
    }
    text
}

// cite: libcore Matcher.java#find, lookingAt, hitEnd, requireEnd
#[test]
fn matcher_searches_report_hit_end_and_require_end_like_the_reference_library() {
    let program = DexProgram::new(Vec::new());
    for (pattern, input, finds, looking_at) in [
        ("[0-9]+", "12", "0-2H noH", "0-2H"),
        ("[0-9]+", "12 ", "0-2 noH", "0-2"),
        ("abc", "abc", "0-3 noH", "0-3"),
        ("abc", "ab", "noH", "noH"),
        ("abc|x", "ab", "noH", "noH"),
        ("a+?", "aa", "0-1 1-2 noH", "0-1"),
        ("a|ab", "a", "0-1 noH", "0-1"),
        ("a$", "a", "0-1HR noH", "0-1HR"),
        ("a$", "ab", "noH", "no"),
        ("a\\b", "a", "0-1HR noH", "0-1HR"),
        ("a\\b", "a b", "0-1 noH", "0-1"),
        ("a\\B", "a", "noH", "noH"),
        (".*b", "aab", "0-3H noH", "0-3H"),
        ("a*", "baa", "0-0 1-3H 3-3H noH", "0-0"),
        ("(a)(b)?", "a", "0-1H noH", "0-1H"),
        ("abc[d]?", "abc", "0-3H noH", "0-3H"),
        ("[^a]", "aab", "2-3 noH", "no"),
        ("(?m)^b$", "a\nb\nc", "2-3 noH", "no"),
        ("a(b$)?", "ab", "0-2HR noH", "0-2HR"),
        ("aa", "aaaa", "0-2 2-4 noH", "0-2"),
    ] {
        let matcher = new_matcher(&program, pattern, string_value(input));
        let mut searches = Vec::new();
        loop {
            let search = describe_match(&program, &matcher, "find()Z");
            let finished = search.starts_with("no");
            searches.push(search);
            if finished {
                break;
            }
        }
        assert_eq!(searches.join(" "), finds, "{pattern} in {input}");
        let matcher = new_matcher(&program, pattern, string_value(input));
        assert_eq!(
            describe_match(&program, &matcher, "lookingAt()Z"),
            looking_at,
            "{pattern} at {input}"
        );
    }
}

// cite: libcore Matcher.java#region, usePattern, reset, toMatchResult, useTransparentBounds, useAnchoringBounds
// cite: libcore Pattern.java#pattern
// cite: libcore Scanner.java#getCompleteTokenInBuffer, WHITESPACE_PATTERN
#[test]
fn matcher_reads_tokens_from_a_buffer_the_way_scanner_does() {
    let program = DexProgram::new(Vec::new());
    let value = |outcome: Option<DexExecutionResult>| match outcome {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("no value: {other:?}"),
    };
    let units = "ab 123 456"
        .encode_utf16()
        .map(|unit| DexValue::Int(i32::from(unit)));
    let array = program.allocate_filled_array("[C".to_owned(), units.collect());
    let buffer = value(call_builtin(
        &program,
        "Ljava/nio/CharBuffer;",
        "wrap([C)Ljava/nio/CharBuffer;",
        vec![array],
    ));
    let matcher = new_matcher(&program, "\\p{javaWhitespace}+", buffer);
    let ask = |signature: &str, arguments: Vec<DexValue>| {
        let mut all = vec![matcher.clone()];
        all.extend(arguments);
        call_builtin(&program, "Ljava/util/regex/Matcher;", signature, all)
    };
    for (signature, enabled) in [
        ("useTransparentBounds(Z)Ljava/util/regex/Matcher;", 1),
        ("useAnchoringBounds(Z)Ljava/util/regex/Matcher;", 0),
    ] {
        ask(signature, vec![DexValue::Int(enabled)]);
    }
    let region = |from: i32, to: i32| {
        ask(
            "region(II)Ljava/util/regex/Matcher;",
            vec![DexValue::Int(from), DexValue::Int(to)],
        )
    };
    region(2, 10);
    assert_eq!(describe_match(&program, &matcher, "lookingAt()Z"), "2-3");
    let digits = value(call_builtin(
        &program,
        "Ljava/util/regex/Pattern;",
        "compile(Ljava/lang/String;)Ljava/util/regex/Pattern;",
        vec![string_value("([\\p{javaDigit}&&[^0]])([0-9]++)?")],
    ));
    assert_eq!(
        call_builtin(
            &program,
            "Ljava/util/regex/Pattern;",
            "pattern()Ljava/lang/String;",
            vec![digits.clone()]
        ),
        string_outcome("([\\p{javaDigit}&&[^0]])([0-9]++)?")
    );
    ask(
        "usePattern(Ljava/util/regex/Pattern;)Ljava/util/regex/Matcher;",
        vec![digits.clone()],
    );
    assert_eq!(
        ask("pattern()Ljava/util/regex/Pattern;", Vec::new()),
        Some(DexExecutionResult::Value(digits))
    );
    region(3, 6);
    assert_eq!(
        ask("matches()Z", Vec::new()),
        Some(DexExecutionResult::Int(1))
    );
    let result = value(ask(
        "toMatchResult()Ljava/util/regex/MatchResult;",
        Vec::new(),
    ));
    region(3, 5);
    assert_eq!(
        ask("matches()Z", Vec::new()),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        ask("group()Ljava/lang/String;", Vec::new()),
        string_outcome("12")
    );
    let group = "group(I)Ljava/lang/String;";
    assert_eq!(
        call_builtin(
            &program,
            "Ljava/util/regex/MatchResult;",
            group,
            vec![result, DexValue::Int(2)]
        ),
        string_outcome("23")
    );
    region(2, 5);
    assert_eq!(
        ask("matches()Z", Vec::new()),
        Some(DexExecutionResult::Int(0))
    );
    let unmatched = ask(group, vec![DexValue::Int(0)]);
    assert_eq!(
        thrown_text(&program, unmatched),
        "java.lang.IllegalStateException: No successful match so far"
    );
    ask(
        "reset(Ljava/lang/CharSequence;)Ljava/util/regex/Matcher;",
        vec![string_value("x7")],
    );
    assert_eq!(ask("find()Z", Vec::new()), Some(DexExecutionResult::Int(1)));
    assert_eq!(
        ask("start()I", Vec::new()),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        ask(group, vec![DexValue::Int(2)]),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let beyond = ask(group, vec![DexValue::Int(3)]);
    assert_eq!(
        thrown_text(&program, beyond),
        "java.lang.IndexOutOfBoundsException: No group 3"
    );
}

// cite: libcore Matcher.java#replaceAll, reset, groupCount, regionEnd, group(String), start(String)
#[test]
fn matcher_replace_all_resets_first_and_leaves_the_matcher_exhausted() {
    let program = DexProgram::new(Vec::new());
    let matcher = new_matcher(&program, "(?<digit>\\d)", string_value("a1b2"));
    let ask = |signature: &str, arguments: Vec<DexValue>| {
        let mut all = vec![matcher.clone()];
        all.extend(arguments);
        call_builtin(&program, "Ljava/util/regex/Matcher;", signature, all)
    };
    assert_eq!(
        ask("groupCount()I", Vec::new()),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(ask("find()Z", Vec::new()), Some(DexExecutionResult::Int(1)));
    assert_eq!(
        ask(
            "group(Ljava/lang/String;)Ljava/lang/String;",
            vec![string_value("digit")]
        ),
        Some(DexExecutionResult::Value(string_value("1")))
    );
    assert_eq!(
        ask("start(Ljava/lang/String;)I", vec![string_value("digit")]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        ask(
            "replaceAll(Ljava/lang/String;)Ljava/lang/String;",
            vec![string_value("#")]
        ),
        Some(DexExecutionResult::Value(string_value("a#b#")))
    );
    assert_eq!(ask("find()Z", Vec::new()), Some(DexExecutionResult::Int(0)));
    ask("reset()Ljava/util/regex/Matcher;", Vec::new());
    assert_eq!(ask("find()Z", Vec::new()), Some(DexExecutionResult::Int(1)));
    assert_eq!(
        ask("regionEnd()I", Vec::new()),
        Some(DexExecutionResult::Int(4))
    );
}
