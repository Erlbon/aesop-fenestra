use super::super::*;
use super::helpers::*;

const ROUNDING_MODE: &str = "Ljava/math/RoundingMode;";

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
    let Some(DexExecutionResult::Value(first)) = program.invoke_method(&random_uuid, None) else {
        panic!("UUID.randomUUID should return a UUID value");
    };
    let Some(DexExecutionResult::Value(second)) = program.invoke_method(&random_uuid, None) else {
        panic!("UUID.randomUUID should return a UUID value");
    };
    assert_ne!(first, second);

    let Some(DexExecutionResult::Value(DexValue::String(text))) =
        program.invoke_method(&to_string, Some(&test_invocation(vec![first.clone()])))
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

    let Some(DexExecutionResult::Value(parsed)) = program.invoke_method(
        &from_string,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "550E8400-e29b-41d4-a716-446655440000",
        ))])),
    ) else {
        panic!("UUID.fromString should parse valid UUID");
    };
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![parsed]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("550e8400-e29b-41d4-a716-446655440000")
        )))
    );

    let Some(DexExecutionResult::Throw(invalid_ex)) = program.invoke_method(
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

fn text_of(program: &DexProgram, value: &DexValue) -> String {
    match program
        .fw()
        .call_java_method(value, "toString", &[], STRING, &[], 0)
        .unwrap()
    {
        DexValue::String(text) => text.to_string(),
        other => panic!("toString returned {other}"),
    }
}

// cite: libcore BigDecimal.java#add, subtract, multiply, divide, setScale, compareTo, sqrt, pow
#[test]
fn libcore_big_decimal_arithmetic_follows_the_java_specification() {
    let program = DexProgram::new(Vec::new());
    let vm = program.fw();
    for (left, name, right, expected) in [
        ("7.50", "add", "-2.25", "5.25"),
        ("7.50", "subtract", "-2.25", "9.75"),
        ("7.50", "multiply", "-2.25", "-16.8750"),
        ("7.50", "divide", "-2.5", "-3.0"),
        ("1E+3", "add", "0.001", "1000.001"),
    ] {
        let result = vm
            .call_java_method(
                &number(&program, BIG_DECIMAL, left),
                name,
                &[BIG_DECIMAL],
                BIG_DECIMAL,
                &[number(&program, BIG_DECIMAL, right)],
                0,
            )
            .unwrap();
        assert_eq!(
            text_of(&program, &result),
            expected,
            "{left} {name} {right}"
        );
    }

    // cite: libcore BigDecimal.java#divide, divideAndRound, commonNeedIncrement
    let half_down = vm
        .java_static_field(ROUNDING_MODE, "HALF_DOWN", ROUNDING_MODE, 0)
        .unwrap();
    for (dividend, divisor, scale, expected) in [
        ("1", "3", 10, "0.3333333333"),
        ("-2", "3", 2, "-0.67"),
        ("1", "8", 2, "0.12"),
        ("1.23456", "0.5", 3, "2.469"),
    ] {
        let quotient = vm
            .call_java_method(
                &number(&program, BIG_DECIMAL, dividend),
                "divide",
                &[BIG_DECIMAL, "I", ROUNDING_MODE],
                BIG_DECIMAL,
                &[
                    number(&program, BIG_DECIMAL, divisor),
                    DexValue::Int(scale),
                    half_down.clone(),
                ],
                0,
            )
            .unwrap();
        assert_eq!(
            text_of(&program, &quotient),
            expected,
            "{dividend} / {divisor}"
        );
    }
    for (value, expected) in [("5.20", "-5.20"), ("-5", "5"), ("0", "0")] {
        let negated = vm
            .call_java_method(
                &number(&program, BIG_DECIMAL, value),
                "negate",
                &[],
                BIG_DECIMAL,
                &[],
                0,
            )
            .unwrap();
        assert_eq!(text_of(&program, &negated), expected);
    }

    let one = vm
        .java_static_field(BIG_DECIMAL, "ONE", BIG_DECIMAL, 0)
        .unwrap();
    let seven = number(&program, BIG_DECIMAL, "7");
    let endless = vm.call_java_method(
        &one,
        "divide",
        &[BIG_DECIMAL],
        BIG_DECIMAL,
        std::slice::from_ref(&seven),
        0,
    );
    assert!(endless
        .unwrap_err()
        .to_string()
        .contains("Ljava/lang/ArithmeticException;"));
    let context = vm
        .java_static_field(
            "Ljava/math/MathContext;",
            "DECIMAL64",
            "Ljava/math/MathContext;",
            0,
        )
        .unwrap();
    let rounded = vm
        .call_java_method(
            &one,
            "divide",
            &[BIG_DECIMAL, "Ljava/math/MathContext;"],
            BIG_DECIMAL,
            &[seven, context.clone()],
            0,
        )
        .unwrap();
    assert_eq!(text_of(&program, &rounded), "0.1428571428571429");
    let root = vm
        .call_java_method(
            &number(&program, BIG_DECIMAL, "2"),
            "sqrt",
            &["Ljava/math/MathContext;"],
            BIG_DECIMAL,
            &[context],
            0,
        )
        .unwrap();
    assert_eq!(text_of(&program, &root), "1.414213562373095");
    assert_eq!(
        vm.call_java_method(
            &number(&program, BIG_DECIMAL, "7.5"),
            "compareTo",
            &[BIG_DECIMAL],
            "I",
            &[number(&program, BIG_DECIMAL, "7.50")],
            0,
        )
        .unwrap(),
        DexValue::Int(0)
    );
}

// cite: libcore BigInteger.java#multiply, divideAndRemainder, modPow
// cite: libcore NativeBN.java#BN_mul, BN_div, BN_mod_exp
#[test]
fn libcore_big_integer_large_numbers_satisfy_the_division_and_fermat_identities() {
    let program = DexProgram::new(Vec::new());
    let vm = program.fw();
    let call = |receiver: &DexValue, name: &str, arguments: &[DexValue]| {
        let parameters = vec![BIG_INTEGER; arguments.len()];
        vm.call_java_method(receiver, name, &parameters, BIG_INTEGER, arguments, 0)
            .unwrap()
    };
    let large = number(&program, BIG_INTEGER, &"9876543210".repeat(120));
    let small = number(&program, BIG_INTEGER, &"1234567891".repeat(55));
    let quotient = call(&large, "divide", std::slice::from_ref(&small));
    let remainder = call(&large, "mod", std::slice::from_ref(&small));
    let back = call(
        &call(&quotient, "multiply", std::slice::from_ref(&small)),
        "add",
        std::slice::from_ref(&remainder),
    );
    assert_eq!(text_of(&program, &back), "9876543210".repeat(120));
    assert_eq!(
        text_of(
            &program,
            &call(&large, "multiply", std::slice::from_ref(&large))
        )
        .len(),
        2400
    );

    let mersenne_prime_521 = {
        let two = number(&program, BIG_INTEGER, "2");
        let power = vm
            .call_java_method(&two, "pow", &["I"], BIG_INTEGER, &[DexValue::Int(521)], 0)
            .unwrap();
        call(&power, "subtract", &[number(&program, BIG_INTEGER, "1")])
    };
    let exponent = call(
        &mersenne_prime_521,
        "subtract",
        &[number(&program, BIG_INTEGER, "1")],
    );
    let fermat = call(
        &number(&program, BIG_INTEGER, "3"),
        "modPow",
        &[exponent, mersenne_prime_521],
    );
    assert_eq!(text_of(&program, &fermat), "1");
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
        program.invoke_method(&method, Some(&test_invocation(args)))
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
        program.invoke_method(&method, Some(&test_invocation(args)))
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
        program.invoke_method(&method, Some(&test_invocation(args)))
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

// cite: libcore ZonedDateTime.java#ofInstant, ofLocal
// cite: libcore IcuZoneRulesProvider.java#generateZoneRules
#[test]
fn libcore_zoned_times_follow_oslo_summer_time_before_and_after_the_transition_table_ends() {
    let program = DexProgram::new(Vec::new());
    let vm = program.fw();
    const INSTANT: &str = "Ljava/time/Instant;";
    const LOCAL: &str = "Ljava/time/LocalDateTime;";
    const ZONED: &str = "Ljava/time/ZonedDateTime;";
    const ZONE: &str = "Ljava/time/ZoneId;";
    let oslo = DexValue::String(std::rc::Rc::from("Europe/Oslo"));
    let oslo = vm
        .call_java_static(ZONE, "of", &[STRING], ZONE, &[oslo], 0)
        .unwrap();
    for (second, expected) in [
        (1_750_000_000, "2025-06-15T17:06:40+02:00[Europe/Oslo]"),
        (1_770_000_000, "2026-02-02T03:40+01:00[Europe/Oslo]"),
        (2_540_000_000, "2050-06-28T05:33:20+02:00[Europe/Oslo]"),
        (-1_600_000_000, "1919-04-20T12:33:20+01:00[Europe/Oslo]"),
    ] {
        let second = DexValue::Long(second);
        let arguments = [second.clone(), second];
        let instant = vm
            .call_java_static(INSTANT, "ofEpochSecond", &["J"], INSTANT, &arguments, 0)
            .unwrap();
        let arguments = [instant, oslo.clone()];
        let zoned = vm
            .call_java_static(ZONED, "ofInstant", &[INSTANT, ZONE], ZONED, &arguments, 0)
            .unwrap();
        assert_eq!(text_of(&program, &zoned), expected);
    }

    let in_the_gap = DexValue::String(std::rc::Rc::from("2026-03-29T02:30:00"));
    let sequence = "Ljava/lang/CharSequence;";
    let local = vm
        .call_java_static(LOCAL, "parse", &[sequence], LOCAL, &[in_the_gap], 0)
        .unwrap();
    let zoned = vm
        .call_java_static(ZONED, "of", &[LOCAL, ZONE], ZONED, &[local, oslo], 0)
        .unwrap();
    assert_eq!(
        text_of(&program, &zoned),
        "2026-03-29T03:30+02:00[Europe/Oslo]"
    );
}

// cite: libcore DateTimeFormatter.java#ofPattern, format, ofLocalizedDate
#[test]
fn libcore_date_formatter_writes_norwegian_names_and_rejects_impossible_dates() {
    let program = DexProgram::new(Vec::new());
    let vm = program.fw();
    const DATE: &str = "Ljava/time/LocalDate;";
    const FORMATTER: &str = "Ljava/time/format/DateTimeFormatter;";
    const LOCALE: &str = "Ljava/util/Locale;";
    let text = |value: &str| DexValue::String(std::rc::Rc::from(value));
    let parse = |value: &str| {
        vm.call_java_static(
            DATE,
            "parse",
            &["Ljava/lang/CharSequence;"],
            DATE,
            &[text(value)],
            0,
        )
    };
    let norwegian = DexValue::Reference(std::rc::Rc::from("Ljava/util/Locale;:nb-NO"));
    let formatter = vm
        .call_java_static(
            FORMATTER,
            "ofPattern",
            &[STRING, LOCALE],
            FORMATTER,
            &[text("EEEE d. MMMM yyyy"), norwegian],
            0,
        )
        .unwrap();
    let formatted = vm
        .call_java_method(
            &formatter,
            "format",
            &["Ljava/time/temporal/TemporalAccessor;"],
            STRING,
            &[parse("2026-12-23").unwrap()],
            0,
        )
        .unwrap();
    assert_eq!(formatted, text("onsdag 23. desember 2026"));
    assert!(parse("2026-02-30")
        .unwrap_err()
        .to_string()
        .contains("DateTimeParseException"));
}
