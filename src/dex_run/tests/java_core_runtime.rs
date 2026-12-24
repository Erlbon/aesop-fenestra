use super::super::*;
use super::helpers::*;

// cite: libcore Math.java#addExact, subtractExact, multiplyExact, toIntExact, floorDiv, floorMod
// cite: libcore StrictMath.java#log, sqrt
#[test]
fn exact_and_floor_math_follow_libcore_at_the_edges() {
    let program = DexProgram::new(Vec::new());
    let math = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, "Ljava/lang/Math;", signature, arguments)
    };
    let ints = |values: &[i32]| -> Vec<DexValue> {
        values.iter().map(|value| DexValue::Int(*value)).collect()
    };
    let int = |value: i32| Some(DexExecutionResult::Int(value));
    let long = |value: i64| Some(DexExecutionResult::Value(DexValue::Long(value)));
    let long_by_int = |first: i64, second: i32| {
        let mut arguments = wide_arguments(&[first]);
        arguments.push(DexValue::Int(second));
        arguments
    };

    assert_eq!(
        math("addExact(II)I", ints(&[i32::MAX, -1])),
        int(i32::MAX - 1)
    );
    assert_eq!(
        math("subtractExact(JJ)J", wide_arguments(&[-1, i64::MAX])),
        long(i64::MIN)
    );
    assert_eq!(math("floorMod(II)I", ints(&[-7, 3])), int(2));
    assert_eq!(math("floorMod(II)I", ints(&[7, -3])), int(-2));
    assert_eq!(math("floorMod(JI)I", long_by_int(-7, 3)), int(2));
    assert_eq!(math("floorDiv(JI)J", long_by_int(-7, 3)), long(-3));
    assert_eq!(
        math("floorDiv(JJ)J", wide_arguments(&[i64::MIN, -1])),
        long(i64::MIN)
    );
    for (outcome, expected) in [
        (
            math("addExact(II)I", ints(&[i32::MAX, 1])),
            "integer overflow",
        ),
        (
            math("addExact(JJ)J", wide_arguments(&[i64::MIN, -1])),
            "long overflow",
        ),
        (
            math("subtractExact(II)I", ints(&[i32::MIN, 1])),
            "integer overflow",
        ),
        (
            math("multiplyExact(II)I", ints(&[i32::MIN, -1])),
            "integer overflow",
        ),
        (
            math("multiplyExact(JI)J", long_by_int(i64::MIN, -1)),
            "long overflow",
        ),
        (
            math("multiplyExact(JJ)J", wide_arguments(&[1 << 32, 1 << 31])),
            "long overflow",
        ),
        (
            math("toIntExact(J)I", wide_arguments(&[1 << 31])),
            "integer overflow",
        ),
        (math("floorMod(II)I", ints(&[1, 0])), "divide by zero"),
    ] {
        assert_eq!(
            thrown_text(&program, outcome),
            format!("java.lang.ArithmeticException: {expected}")
        );
    }
    for (bits, expected) in [
        (0x3fe0_0000_0000_0000_u64, 0xbfe6_2e42_fefa_39ef_u64),
        (0x4024_0000_0000_0000, 0x4002_6bb1_bbb5_5516),
        (0x7e8, 0xc087_069e_3078_e52d),
        (0x3fef_ffff_fff2_4190, 0xbddb_7ce0_0005_e728),
    ] {
        assert_eq!(
            call_builtin(
                &program,
                "Ljava/lang/StrictMath;",
                "log(D)D",
                wide_arguments(&[bits as i64])
            ),
            long(expected as i64)
        );
    }
}

// cite: libcore Throwable.java#toString, printStackTrace, getCause
// cite: libcore AssertionError.java#AssertionError
// cite: libcore ExceptionInInitializerError.java#ExceptionInInitializerError, getException
// cite: libcore InvocationTargetException.java#InvocationTargetException, getTargetException
// cite: libcore ArrayIndexOutOfBoundsException.java#ArrayIndexOutOfBoundsException
#[test]
fn throwable_text_and_causes_follow_libcore_constructors() {
    let program = DexProgram::new(Vec::new());
    let build = |class: &str, parameters: &str, arguments: Vec<DexValue>| {
        let exception = program.allocate_object_descriptor(class);
        let mut all = vec![exception.clone()];
        all.extend(arguments);
        assert_eq!(
            call_builtin(&program, class, &format!("<init>({parameters})V"), all),
            Some(DexExecutionResult::Void),
            "{class}"
        );
        exception
    };
    let text = |exception: &DexValue| program.fw().string_value_of_object(exception, 0).unwrap();
    let throwable = "Ljava/lang/Throwable;";

    let cause = build(
        "Ljava/lang/InterruptedException;",
        "Ljava/lang/String;",
        vec![string_value("stop")],
    );
    let assertion = build(
        "Ljava/lang/AssertionError;",
        "Ljava/lang/Object;",
        vec![cause.clone()],
    );
    let internal = build("Ljava/lang/InternalError;", throwable, vec![cause.clone()]);
    let initializer = build(
        "Ljava/lang/ExceptionInInitializerError;",
        throwable,
        vec![cause.clone()],
    );
    let invocation = build(
        "Ljava/lang/reflect/InvocationTargetException;",
        "Ljava/lang/Throwable;Ljava/lang/String;",
        vec![cause.clone(), string_value("called")],
    );
    let index = build(
        "Ljava/lang/ArrayIndexOutOfBoundsException;",
        "I",
        vec![DexValue::Int(-1)],
    );
    let number = build(
        "Ljava/lang/AssertionError;",
        "D",
        wide_arguments(&[1.0e10_f64.to_bits() as i64]),
    );
    for (exception, expected) in [
        (&cause, "java.lang.InterruptedException: stop"),
        (
            &assertion,
            "java.lang.AssertionError: java.lang.InterruptedException: stop",
        ),
        (
            &internal,
            "java.lang.InternalError: java.lang.InterruptedException: stop",
        ),
        (&initializer, "java.lang.ExceptionInInitializerError"),
        (
            &invocation,
            "java.lang.reflect.InvocationTargetException: called",
        ),
        (
            &index,
            "java.lang.ArrayIndexOutOfBoundsException: Array index out of range: -1",
        ),
        (&number, "java.lang.AssertionError: 1.0E10"),
    ] {
        assert_eq!(text(exception), expected);
    }
    for (exception, class, name) in [
        (&assertion, throwable, "getCause"),
        (&internal, throwable, "getCause"),
        (
            &initializer,
            "Ljava/lang/ExceptionInInitializerError;",
            "getException",
        ),
        (
            &invocation,
            "Ljava/lang/reflect/InvocationTargetException;",
            "getTargetException",
        ),
    ] {
        assert_eq!(
            call_builtin(
                &program,
                class,
                &format!("{name}()Ljava/lang/Throwable;"),
                vec![exception.clone()]
            ),
            Some(DexExecutionResult::Value(cause.clone())),
            "{name}"
        );
    }
}

#[test]
fn builtin_object_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let equals = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let notify_all = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "notifyAll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let same_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("same")),
        DexValue::Reference(std::rc::Rc::from("same")),
    ]);
    let different_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("left")),
        DexValue::Reference(std::rc::Rc::from("right")),
    ]);
    let to_string_invocation =
        test_invocation(vec![DexValue::String(std::rc::Rc::from("TraceTag"))]);
    let object = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lcom/example/Thing;"),
    });
    let object_string = format!(
        "com.example.Thing@{:x}",
        stable_hash_i32(&map_identity_key(&object)) as u32
    );

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&equals, Some(&same_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&equals, Some(&different_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("TraceTag")
        )))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(object_string)
        )))
    );
    assert_eq!(
        program.invoke_method(
            &notify_all,
            Some(&test_invocation(vec![DexValue::Object(DexObjectRef {
                id: 8,
                class_descriptor: std::rc::Rc::from("Ljava/lang/Object;"),
            })]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&notify_all, Some(&test_invocation(vec![DexValue::Null]))),
        None
    );
}

#[test]
fn builtin_objects_to_string_returns_null_literal_or_object_string() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Objects;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let object = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Lcom/example/Thing;"),
    });
    let object_string = format!(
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
        program.invoke_method(&method, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(object_string)
        )))
    );
}

#[test]
fn builtin_comparable_compare_to_matches_modeled_platform_values() {
    let program = DexProgram::new(Vec::new());
    let compare_to = DexMethodId {
        class_descriptor: "Ljava/lang/Comparable;".to_owned(),
        name: "compareTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let integer_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let integer_object = DexValue::Object(DexObjectRef {
        id: 21,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Integer;"),
    });

    assert_eq!(
        program.invoke_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("alpha")),
                DexValue::String(std::rc::Rc::from("beta")),
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Integer;:12")),
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Integer;:3")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Float;:80000000")),
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Float;:00000000")),
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );

    assert_eq!(
        program.invoke_method(
            &integer_constructor,
            Some(&test_invocation(vec![
                integer_object.clone(),
                DexValue::Int(7),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &compare_to,
            Some(&test_invocation(vec![
                integer_object,
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Integer;:7")),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );

    assert_eq!(
        program.invoke_method(
            &compare_to,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Integer;:1")),
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Long;:1")),
            ]))
        ),
        None
    );
}

#[test]
fn builtin_throwable_string_constructors_store_message_when_invoked() {
    let program = DexProgram::new(Vec::new());
    let illegal_state = DexMethodId {
        class_descriptor: "Ljava/lang/IllegalStateException;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let runtime_exception = DexMethodId {
        class_descriptor: "Ljava/lang/RuntimeException;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let illegal_argument = DexMethodId {
        class_descriptor: "Ljava/lang/IllegalArgumentException;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let cancellation = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/CancellationException;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let no_such_element = DexMethodId {
        class_descriptor: "Ljava/util/NoSuchElementException;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let error_with_cause = DexMethodId {
        class_descriptor: "Ljava/lang/Error;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/Throwable;".to_owned(),
            ],
        },
    };
    let init_cause = DexMethodId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "initCause".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Throwable;".to_owned(),
            parameters: vec!["Ljava/lang/Throwable;".to_owned()],
        },
    };
    let add_suppressed = DexMethodId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "addSuppressed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Throwable;".to_owned()],
        },
    };
    let get_suppressed = DexMethodId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "getSuppressed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "[Ljava/lang/Throwable;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let exception = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/CancellationException;"),
    });
    let argument_exception = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Ljava/lang/IllegalArgumentException;"),
    });
    let fatal_error = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Error;"),
    });
    let missing_element = DexValue::Object(DexObjectRef {
        id: 4,
        class_descriptor: std::rc::Rc::from("Ljava/util/NoSuchElementException;"),
    });
    let message_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };
    let cause_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "cause".to_owned(),
    };
    let suppressed_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "[Ljava/lang/Throwable;".to_owned(),
        name: "suppressedExceptions".to_owned(),
    };

    assert_eq!(
        program.invoke_method(&illegal_state, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&runtime_exception, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &illegal_argument,
            Some(&test_invocation(vec![
                argument_exception.clone(),
                DexValue::String(std::rc::Rc::from("bad argument")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &cancellation,
            Some(&test_invocation(vec![
                exception.clone(),
                DexValue::String(std::rc::Rc::from("cancelled")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &no_such_element,
            Some(&test_invocation(vec![
                missing_element.clone(),
                DexValue::String(std::rc::Rc::from("missing")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&exception, &message_field),
        Some(DexValue::String(std::rc::Rc::from("cancelled")))
    );
    let subclass_cancellation = DexValue::Object(DexObjectRef {
        id: 5,
        class_descriptor: std::rc::Rc::from("Lrv1;"),
    });
    assert_eq!(
        program.invoke_method(
            &cancellation,
            Some(&test_invocation(vec![
                subclass_cancellation.clone(),
                DexValue::String(std::rc::Rc::from("subclass cancelled")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&subclass_cancellation, &message_field),
        Some(DexValue::String(std::rc::Rc::from("subclass cancelled")))
    );
    let object_backed_message =
        DexValue::Reference(std::rc::Rc::from("Ljava/lang/String;:message"));
    assert_eq!(
        program.invoke_method(
            &cancellation,
            Some(&test_invocation(vec![
                exception.clone(),
                object_backed_message.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&exception, &message_field),
        Some(object_backed_message)
    );
    assert_eq!(
        program.read_stored_instance_field(&argument_exception, &message_field),
        Some(DexValue::String(std::rc::Rc::from("bad argument")))
    );
    assert_eq!(
        program.read_stored_instance_field(&missing_element, &message_field),
        Some(DexValue::String(std::rc::Rc::from("missing")))
    );
    assert_eq!(
        program.invoke_method(
            &error_with_cause,
            Some(&test_invocation(vec![
                fatal_error.clone(),
                DexValue::String(std::rc::Rc::from("fatal")),
                argument_exception.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&fatal_error, &message_field),
        Some(DexValue::String(std::rc::Rc::from("fatal")))
    );
    assert_eq!(
        program.read_stored_instance_field(&fatal_error, &cause_field),
        Some(argument_exception.clone())
    );
    assert_eq!(
        program.invoke_method(
            &init_cause,
            Some(&test_invocation(vec![
                exception.clone(),
                argument_exception.clone(),
            ]))
        ),
        Some(DexExecutionResult::Value(exception.clone()))
    );
    assert_eq!(
        program.read_stored_instance_field(&exception, &cause_field),
        Some(argument_exception)
    );
    let Some(DexExecutionResult::Value(empty_suppressed_array)) = program.invoke_method(
        &get_suppressed,
        Some(&test_invocation(vec![exception.clone()])),
    ) else {
        panic!("getSuppressed should return an empty Throwable array before addSuppressed");
    };
    let empty_suppressed_array_key = map_identity_key(&empty_suppressed_array);
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&empty_suppressed_array_key),
        Some(Vec::new())
    );
    assert_eq!(
        program.invoke_method(
            &add_suppressed,
            Some(&test_invocation(vec![
                fatal_error.clone(),
                exception.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(suppressed_array) =
        program.read_stored_instance_field(&fatal_error, &suppressed_field)
    else {
        panic!("addSuppressed should store a suppressed throwable array");
    };
    let suppressed_array_key = map_identity_key(&suppressed_array);
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&suppressed_array_key),
        Some(vec![exception.clone()])
    );
    let Some(DexExecutionResult::Value(returned_suppressed_array)) =
        program.invoke_method(&get_suppressed, Some(&test_invocation(vec![fatal_error])))
    else {
        panic!("getSuppressed should return a Throwable array after addSuppressed");
    };
    let returned_suppressed_array_key = map_identity_key(&returned_suppressed_array);
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&returned_suppressed_array_key),
        Some(vec![exception])
    );
}

#[test]
fn builtin_system_current_time_millis_returns_boot_wall_clock_plus_uptime() {
    let program = DexProgram::new(Vec::new());
    {
        let mut runtime = program.runtime.vm.borrow_mut();
        runtime.boot_wall_clock_millis = 1_000_000;
        runtime.main_thread_uptime_millis = 123;
    }
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        name: "currentTimeMillis".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Long(1_000_123)))
    );
}

#[test]
fn builtin_system_nano_time_returns_monotonic_runtime_time() {
    let program = DexProgram::new(Vec::new());
    program.runtime.vm.borrow_mut().main_thread_uptime_millis = 123;
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        name: "nanoTime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Long(123_000_000)))
    );
}

#[test]
fn libcore_instant_now_uses_runtime_wall_clock() {
    let program = DexProgram::new(Vec::new());
    {
        let mut runtime = program.runtime.vm.borrow_mut();
        runtime.boot_wall_clock_millis = 1_234_000;
        runtime.main_thread_uptime_millis = 567;
    }
    let now = DexMethodId {
        class_descriptor: "Ljava/time/Instant;".to_owned(),
        name: "now".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/time/Instant;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let to_epoch_milli = instant_to_epoch_milli_method();
    let get_epoch_second = instant_get_epoch_second_method();
    let get_nano = instant_get_nano_method();

    let Some(DexExecutionResult::Value(instant)) = program.invoke_method(&now, None) else {
        panic!("Instant.now should return an Instant");
    };
    assert_eq!(
        program.invoke_method(
            &to_epoch_milli,
            Some(&test_invocation(vec![instant.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1_234_567)))
    );
    assert_eq!(
        program.invoke_method(
            &get_epoch_second,
            Some(&test_invocation(vec![instant.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1234)))
    );
    assert_eq!(
        program.invoke_method(&get_nano, Some(&test_invocation(vec![instant]))),
        Some(DexExecutionResult::Int(567_000_000))
    );
}

#[test]
fn libcore_instant_of_epoch_milli_round_trips_negative_millis() {
    let program = DexProgram::new(Vec::new());
    let of_epoch_milli = DexMethodId {
        class_descriptor: "Ljava/time/Instant;".to_owned(),
        name: "ofEpochMilli".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/time/Instant;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let to_epoch_milli = instant_to_epoch_milli_method();
    let get_epoch_second = instant_get_epoch_second_method();
    let get_nano = instant_get_nano_method();

    let Some(DexExecutionResult::Value(instant)) = program.invoke_method(
        &of_epoch_milli,
        Some(&test_invocation(vec![
            DexValue::Long(-1),
            DexValue::Long(-1),
        ])),
    ) else {
        panic!("Instant.ofEpochMilli should return an Instant");
    };
    assert_eq!(
        program.invoke_method(
            &to_epoch_milli,
            Some(&test_invocation(vec![instant.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(-1)))
    );
    assert_eq!(
        program.invoke_method(
            &get_epoch_second,
            Some(&test_invocation(vec![instant.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(-1)))
    );
    assert_eq!(
        program.invoke_method(&get_nano, Some(&test_invocation(vec![instant]))),
        Some(DexExecutionResult::Int(999_000_000))
    );
}

#[test]
fn builtin_system_get_property_returns_known_or_default_values() {
    let program = DexProgram::new(Vec::new());
    let get_property = DexMethodId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        name: "getProperty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let get_property_with_default = DexMethodId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        name: "getProperty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };

    assert_eq!(
        program.invoke_method(
            &get_property,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "line.separator"
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("\n")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &get_property,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "aesopfenestra.unknown"
            ))]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &get_property_with_default,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("aesopfenestra.unknown")),
                DexValue::String(std::rc::Rc::from("fallback")),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("fallback")
        )))
    );
}

#[test]
fn builtin_system_arraycopy_copies_array_entries_with_overlap() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        name: "arraycopy".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLILII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "I".to_owned(),
                "Ljava/lang/Object;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let source = program.allocate_filled_array(
        "[Ljava/lang/Object;".to_owned(),
        vec![
            DexValue::String(std::rc::Rc::from("a")),
            DexValue::String(std::rc::Rc::from("b")),
            DexValue::String(std::rc::Rc::from("c")),
        ],
    );
    let target = program.allocate_filled_array(
        "[Ljava/lang/Object;".to_owned(),
        vec![DexValue::Null, DexValue::Null, DexValue::Null],
    );
    let overlap = program.allocate_filled_array(
        "[Ljava/lang/Object;".to_owned(),
        vec![
            DexValue::String(std::rc::Rc::from("a")),
            DexValue::String(std::rc::Rc::from("b")),
            DexValue::String(std::rc::Rc::from("c")),
            DexValue::String(std::rc::Rc::from("d")),
        ],
    );

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                source,
                DexValue::Int(1),
                target.clone(),
                DexValue::Int(0),
                DexValue::Int(2),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&map_identity_key(&target)),
        Some(vec![
            DexValue::String(std::rc::Rc::from("b")),
            DexValue::String(std::rc::Rc::from("c")),
            DexValue::Null,
        ])
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                overlap.clone(),
                DexValue::Int(0),
                overlap.clone(),
                DexValue::Int(1),
                DexValue::Int(3),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&map_identity_key(&overlap)),
        Some(vec![
            DexValue::String(std::rc::Rc::from("a")),
            DexValue::String(std::rc::Rc::from("a")),
            DexValue::String(std::rc::Rc::from("b")),
            DexValue::String(std::rc::Rc::from("c")),
        ])
    );
}

#[test]
fn builtin_system_identity_hash_code_returns_stable_identity_hash() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        name: "identityHashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let object = DexValue::Object(DexObjectRef {
        id: 23,
        class_descriptor: std::rc::Rc::from("Lcom/example/ComposeNode;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Int(stable_hash_i32("object:23")))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Ljava/lang/Thread;:main")
            )]))
        ),
        Some(DexExecutionResult::Int(stable_hash_i32(
            "reference:Ljava/lang/Thread;:main"
        )))
    );
}

#[test]
fn builtin_print_stream_println_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Lcom/android/internal/os/AndroidPrintStream;".to_owned(),
        name: "println".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from(
            "Lcom/android/internal/os/AndroidPrintStream;:System.out",
        )),
        DexValue::String(std::rc::Rc::from("message")),
    ]);
    let system_out = DexFieldId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        type_descriptor: "Ljava/io/PrintStream;".to_owned(),
        name: "out".to_owned(),
    };

    assert_eq!(
        bootstrap_static_field(&system_out),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Lcom/android/internal/os/AndroidPrintStream;:System.out"
        )))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn bootstraps_window_insets_consumed_static_field() {
    let field = DexFieldId {
        class_descriptor: "Landroid/view/WindowInsets;".to_owned(),
        type_descriptor: "Landroid/view/WindowInsets;".to_owned(),
        name: "CONSUMED".to_owned(),
    };

    assert_eq!(
        bootstrap_static_field(&field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroid/view/WindowInsets;.CONSUMED"
        )))
    );
}

#[test]
fn builtin_runtime_get_runtime_returns_bootstrap_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Runtime;".to_owned(),
        name: "getRuntime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Runtime;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Runtime;.bootstrap")
        )))
    );
}

#[test]
fn builtin_runtime_available_processors_returns_positive_count() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Runtime;".to_owned(),
        name: "availableProcessors".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Int(value)) = program.invoke_method(&method, None) else {
        panic!("availableProcessors should return an int");
    };

    assert!(value > 0);
}

#[test]
fn builtin_runtime_max_memory_equals_the_memory_class_in_bytes() {
    // cite: frameworks-base ActivityManager.java#getMemoryClass
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Runtime;".to_owned(),
        name: "maxMemory".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Long(256 * 1024 * 1024)))
    );
}

#[test]
fn builtin_math_min_and_max_return_integer_extrema() {
    let program = DexProgram::new(Vec::new());
    let min = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "min".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let max = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "max".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let min_long = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "min".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JJJ".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["J".to_owned(), "J".to_owned()],
        },
    };
    let max_long = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "max".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JJJ".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["J".to_owned(), "J".to_owned()],
        },
    };
    let abs = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "abs".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let log = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "log".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let exp = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "exp".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let log10 = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "log10".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let ulp = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "ulp".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let sqrt = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "sqrt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let pow = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "pow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DDD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned(), "D".to_owned()],
        },
    };
    let hypot = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "hypot".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DDD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned(), "D".to_owned()],
        },
    };
    let to_radians = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "toRadians".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let sin = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "sin".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let asin = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "asin".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let to_degrees = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "toDegrees".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let cos = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "cos".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let acos = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "acos".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let tan = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "tan".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let atan = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "atan".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Int(7), DexValue::Int(3)]);
    let long_invocation = test_invocation(vec![
        DexValue::Long(-4),
        DexValue::Long(-4),
        DexValue::Long(9),
        DexValue::Long(9),
    ]);
    let double_bits = 10.0_f64.to_bits() as i64;
    let double_invocation = test_invocation(vec![
        DexValue::Long(double_bits),
        DexValue::Long(double_bits),
    ]);
    let expected_log_bits = 10.0_f64.ln().to_bits() as i64;
    let expected_exp_bits = 10.0_f64.exp().to_bits() as i64;
    let expected_log10_bits = 10.0_f64.log10().to_bits() as i64;
    let negative_bits = (-7.5_f64).to_bits() as i64;
    let negative_invocation = test_invocation(vec![
        DexValue::Long(negative_bits),
        DexValue::Long(negative_bits),
    ]);
    let pow_left = 2.0_f64.to_bits() as i64;
    let pow_right = 3.0_f64.to_bits() as i64;
    let pow_invocation = test_invocation(vec![
        DexValue::Long(pow_left),
        DexValue::Long(pow_left),
        DexValue::Long(pow_right),
        DexValue::Long(pow_right),
    ]);
    let expected_pow_bits = 8.0_f64.to_bits() as i64;
    let angle_bits = 30.0_f64.to_bits() as i64;
    let angle_invocation =
        test_invocation(vec![DexValue::Long(angle_bits), DexValue::Long(angle_bits)]);
    let radians = 30.0_f64.to_radians();
    let half_bits = 0.5_f64.to_bits() as i64;
    let half_invocation =
        test_invocation(vec![DexValue::Long(half_bits), DexValue::Long(half_bits)]);

    assert_eq!(
        program.invoke_method(&min, Some(&invocation)),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(&max, Some(&invocation)),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(&min_long, Some(&long_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(-4)))
    );
    assert_eq!(
        program.invoke_method(&max_long, Some(&long_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(9)))
    );
    assert_eq!(
        program.invoke_method(&abs, Some(&negative_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(
            7.5_f64.to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(&log, Some(&double_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(expected_log_bits)))
    );
    assert_eq!(
        program.invoke_method(&exp, Some(&double_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(expected_exp_bits)))
    );
    assert_eq!(
        program.invoke_method(&log10, Some(&double_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(
            expected_log10_bits
        )))
    );
    assert_eq!(
        program.invoke_method(
            &ulp,
            Some(&test_invocation(vec![
                DexValue::Long(1.0_f64.to_bits() as i64),
                DexValue::Long(1.0_f64.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            f64::EPSILON.to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(
            &ulp,
            Some(&test_invocation(vec![
                DexValue::Long(0.0_f64.to_bits() as i64),
                DexValue::Long(0.0_f64.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1)))
    );
    assert_eq!(
        program.invoke_method(
            &sqrt,
            Some(&test_invocation(vec![
                DexValue::Long(9.0_f64.to_bits() as i64),
                DexValue::Long(9.0_f64.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            3.0_f64.to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(&pow, Some(&pow_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(expected_pow_bits)))
    );
    assert_eq!(
        program.invoke_method(
            &hypot,
            Some(&test_invocation(vec![
                DexValue::Long(3.0_f64.to_bits() as i64),
                DexValue::Long(3.0_f64.to_bits() as i64),
                DexValue::Long(4.0_f64.to_bits() as i64),
                DexValue::Long(4.0_f64.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            5.0_f64.to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(&to_radians, Some(&angle_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(
            radians.to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(
            &to_degrees,
            Some(&test_invocation(vec![
                DexValue::Long(radians.to_bits() as i64),
                DexValue::Long(radians.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            radians.to_degrees().to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(
            &sin,
            Some(&test_invocation(vec![
                DexValue::Long(radians.to_bits() as i64),
                DexValue::Long(radians.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            radians.sin().to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(&asin, Some(&half_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(
            0.5_f64.asin().to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(
            &cos,
            Some(&test_invocation(vec![
                DexValue::Long(radians.to_bits() as i64),
                DexValue::Long(radians.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            radians.cos().to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(&acos, Some(&half_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(
            0.5_f64.acos().to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(
            &tan,
            Some(&test_invocation(vec![
                DexValue::Long(radians.to_bits() as i64),
                DexValue::Long(radians.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            radians.tan().to_bits() as i64
        )))
    );
    assert_eq!(
        program.invoke_method(&atan, Some(&half_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(
            0.5_f64.atan().to_bits() as i64
        )))
    );
}

#[test]
fn builtin_math_ceil_double_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let ceil = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "ceil".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };

    for (input, expected) in [(1.2_f64, 2.0_f64), (-1.2_f64, -1.0_f64)] {
        let bits = input.to_bits() as i64;
        assert_eq!(
            program.invoke_method(
                &ceil,
                Some(&test_invocation(vec![
                    DexValue::Long(bits),
                    DexValue::Long(bits),
                ]))
            ),
            Some(DexExecutionResult::Value(DexValue::Long(
                expected.to_bits() as i64
            )))
        );
    }
}

#[test]
fn builtin_math_floor_double_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let floor = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "floor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };

    for (input, expected) in [(1.2_f64, 1.0_f64), (-1.2_f64, -2.0_f64)] {
        let bits = input.to_bits() as i64;
        assert_eq!(
            program.invoke_method(
                &floor,
                Some(&test_invocation(vec![
                    DexValue::Long(bits),
                    DexValue::Long(bits),
                ]))
            ),
            Some(DexExecutionResult::Value(DexValue::Long(
                expected.to_bits() as i64
            )))
        );
    }
}

#[test]
fn builtin_math_rint_double_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let rint = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "rint".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };

    for (input, expected) in [
        (1.2_f64, 1.0_f64),
        (1.5_f64, 2.0_f64),
        (2.5_f64, 2.0_f64),
        (-1.5_f64, -2.0_f64),
        (-0.2_f64, -0.0_f64),
    ] {
        let bits = input.to_bits() as i64;
        assert_eq!(
            program.invoke_method(
                &rint,
                Some(&test_invocation(vec![
                    DexValue::Long(bits),
                    DexValue::Long(bits),
                ]))
            ),
            Some(DexExecutionResult::Value(DexValue::Long(
                expected.to_bits() as i64
            )))
        );
    }
}

#[test]
fn builtin_math_min_and_max_float_match_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let min = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "min".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FFF".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let max = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "max".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FFF".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &min,
            Some(&test_invocation(vec![
                DexValue::Float(0.5),
                DexValue::Int(1.0_f32.to_bits() as i32)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(0.5)))
    );
    assert_eq!(
        program.invoke_method(
            &max,
            Some(&test_invocation(vec![
                DexValue::Float(0.5),
                DexValue::Int(1.0_f32.to_bits() as i32)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(1.0)))
    );

    let Some(DexExecutionResult::Value(DexValue::Float(min_zero))) = program.invoke_method(
        &min,
        Some(&test_invocation(vec![
            DexValue::Float(0.0),
            DexValue::Float(-0.0),
        ])),
    ) else {
        panic!("Math.min(0.0f, -0.0f) did not return a float");
    };
    let Some(DexExecutionResult::Value(DexValue::Float(max_zero))) = program.invoke_method(
        &max,
        Some(&test_invocation(vec![
            DexValue::Float(0.0),
            DexValue::Float(-0.0),
        ])),
    ) else {
        panic!("Math.max(0.0f, -0.0f) did not return a float");
    };
    let Some(DexExecutionResult::Value(DexValue::Float(nan_value))) = program.invoke_method(
        &min,
        Some(&test_invocation(vec![
            DexValue::Float(f32::NAN),
            DexValue::Float(1.0),
        ])),
    ) else {
        panic!("Math.min(NaN, 1.0f) did not return a float");
    };

    assert_eq!(min_zero.to_bits(), (-0.0_f32).to_bits());
    assert_eq!(max_zero.to_bits(), 0.0_f32.to_bits());
    assert!(nan_value.is_nan());
}

#[test]
fn builtin_math_signum_float_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "signum".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FF".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };

    for (input, expected) in [
        (-2.5_f32, -1.0_f32),
        (-0.0_f32, -0.0_f32),
        (0.0_f32, 0.0_f32),
        (2.5_f32, 1.0_f32),
        (f32::INFINITY, 1.0_f32),
        (f32::NEG_INFINITY, -1.0_f32),
    ] {
        let Some(DexExecutionResult::Value(DexValue::Float(value))) = program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Float(input)])),
        ) else {
            panic!("Math.signum(float) did not return a float");
        };

        assert_eq!(value.to_bits(), expected.to_bits());
    }

    let Some(DexExecutionResult::Value(DexValue::Float(value))) = program.invoke_method(
        &method,
        Some(&test_invocation(vec![DexValue::Int(
            f32::NAN.to_bits() as i32
        )])),
    ) else {
        panic!("Math.signum(NaN) did not return a float");
    };

    assert!(value.is_nan());
}

#[test]
fn builtin_math_max_double_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "max".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DDD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned(), "D".to_owned()],
        },
    };
    let half_bits = 0.5_f64.to_bits() as i64;
    let one_bits = 1.0_f64.to_bits() as i64;

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(half_bits),
                DexValue::Long(half_bits),
                DexValue::Long(one_bits),
                DexValue::Long(one_bits),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(one_bits)))
    );

    let positive_zero_bits = 0.0_f64.to_bits() as i64;
    let negative_zero_bits = (-0.0_f64).to_bits() as i64;
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(negative_zero_bits),
                DexValue::Long(negative_zero_bits),
                DexValue::Long(positive_zero_bits),
                DexValue::Long(positive_zero_bits),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            positive_zero_bits
        )))
    );

    let nan_bits = f64::NAN.to_bits() as i64;
    let Some(DexExecutionResult::Value(DexValue::Long(result_bits))) = program.invoke_method(
        &method,
        Some(&test_invocation(vec![
            DexValue::Long(nan_bits),
            DexValue::Long(nan_bits),
            DexValue::Long(one_bits),
            DexValue::Long(one_bits),
        ])),
    ) else {
        panic!("Math.max(NaN, 1.0d) did not return double bits");
    };
    assert!(f64::from_bits(result_bits as u64).is_nan());
}

#[test]
fn builtin_math_round_float_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "round".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IF".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Float(1.5)]))),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Float(-1.5)]))),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Float(f32::NAN)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Float(f32::INFINITY)]))
        ),
        Some(DexExecutionResult::Int(i32::MAX))
    );
}

#[test]
fn builtin_math_round_double_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "round".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JD".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(1.5_f64.to_bits() as i64),
                DexValue::Long(1.5_f64.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(2)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long((-1.5_f64).to_bits() as i64),
                DexValue::Long((-1.5_f64).to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(-1)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(f64::NAN.to_bits() as i64),
                DexValue::Long(f64::NAN.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(0)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(f64::INFINITY.to_bits() as i64),
                DexValue::Long(f64::INFINITY.to_bits() as i64),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(i64::MAX)))
    );
}

#[test]
fn builtin_math_abs_float_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "abs".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FF".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Float(-1.5)]))),
        Some(DexExecutionResult::Value(DexValue::Float(1.5)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(
                (-0.25_f32).to_bits() as i32
            )]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(0.25)))
    );
}

#[test]
fn builtin_math_abs_int_matches_java_overflow_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "abs".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-7)]))),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(i32::MIN)]))
        ),
        Some(DexExecutionResult::Int(i32::MIN))
    );
}

#[test]
fn builtin_integer_number_of_leading_zeros_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "numberOfLeadingZeros".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(32))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(1)]))),
        Some(DexExecutionResult::Int(31))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(6)]))),
        Some(DexExecutionResult::Int(29))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_integer_bit_count_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "bitCount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(7)]))),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-1)]))),
        Some(DexExecutionResult::Int(32))
    );
}

#[test]
fn builtin_integer_lowest_one_bit_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "lowestOneBit".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(12)]))),
        Some(DexExecutionResult::Int(4))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(i32::MIN)]))
        ),
        Some(DexExecutionResult::Int(i32::MIN))
    );
}

#[test]
fn builtin_integer_highest_one_bit_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "highestOneBit".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(24)]))),
        Some(DexExecutionResult::Int(16))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(i32::MIN)]))
        ),
        Some(DexExecutionResult::Int(i32::MIN))
    );
}

#[test]
fn builtin_integer_hash_code_returns_the_integer_value() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(37)]))),
        Some(DexExecutionResult::Int(37))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-4)]))),
        Some(DexExecutionResult::Int(-4))
    );
}

#[test]
fn builtin_integer_signum_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: "signum".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(-42)]))),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(42)]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(i32::MIN)]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
}

#[test]
fn builtin_long_number_of_trailing_zeros_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "numberOfTrailingZeros".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(0), DexValue::Long(0)]))
        ),
        Some(DexExecutionResult::Int(64))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(1), DexValue::Long(1)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(8), DexValue::Long(8)]))
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(-8),
                DexValue::Long(-8)
            ]))
        ),
        Some(DexExecutionResult::Int(3))
    );
}

#[test]
fn builtin_long_number_of_leading_zeros_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "numberOfLeadingZeros".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(0), DexValue::Long(0)]))
        ),
        Some(DexExecutionResult::Int(64))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(1), DexValue::Long(1)]))
        ),
        Some(DexExecutionResult::Int(63))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(1_i64 << 62),
                DexValue::Long(1_i64 << 62)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(-1),
                DexValue::Long(-1)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_long_compare_unsigned_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "compareUnsigned".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned(), "J".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(-1),
                DexValue::Long(-1),
                DexValue::Long(1),
                DexValue::Long(1),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(2),
                DexValue::Long(2),
                DexValue::Long(-1),
                DexValue::Long(-1),
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(7),
                DexValue::Long(7),
                DexValue::Long(7),
                DexValue::Long(7),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_long_hash_code_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(3), DexValue::Long(3)]))
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(0x0000_0001_0000_0002),
                DexValue::Long(0x0000_0001_0000_0002)
            ]))
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(-1),
                DexValue::Long(-1)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_long_signum_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "signum".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(-20),
                DexValue::Long(-20)
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Long(0), DexValue::Long(0)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(20),
                DexValue::Long(20)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_long_rotate_left_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "rotateLeft".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JJI".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["J".to_owned(), "I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(1),
                DexValue::Long(1),
                DexValue::Int(3),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(8)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(8),
                DexValue::Long(8),
                DexValue::Int(-1),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(4)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(0x4000_0000_0000_0000),
                DexValue::Long(0x4000_0000_0000_0000),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(i64::MIN)))
    );
}

#[test]
fn builtin_long_rotate_right_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "rotateRight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JJI".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["J".to_owned(), "I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(8),
                DexValue::Long(8),
                DexValue::Int(3),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(4),
                DexValue::Long(4),
                DexValue::Int(-1),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(8)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(i64::MIN),
                DexValue::Long(i64::MIN),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(
            0x4000_0000_0000_0000
        )))
    );
}

#[test]
fn builtin_float_int_bits_to_float_preserves_ieee_bits() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "intBitsToFloat".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FI".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(
                1.5_f32.to_bits() as i32
            )]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(1.5)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(
                f32::INFINITY.to_bits() as i32
            )]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(f32::INFINITY)))
    );
}

#[test]
fn builtin_float_to_int_bits_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let raw = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "floatToRawIntBits".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IF".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let canonical = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "floatToIntBits".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IF".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let custom_nan_bits = 0x7f80_0001_u32 as i32;

    assert_eq!(
        program.invoke_method(&raw, Some(&test_invocation(vec![DexValue::Float(1.5)]))),
        Some(DexExecutionResult::Int(1.5_f32.to_bits() as i32))
    );
    assert_eq!(
        program.invoke_method(
            &raw,
            Some(&test_invocation(vec![DexValue::Int(custom_nan_bits)]))
        ),
        Some(DexExecutionResult::Int(custom_nan_bits))
    );
    assert_eq!(
        program.invoke_method(
            &canonical,
            Some(&test_invocation(vec![DexValue::Int(custom_nan_bits)]))
        ),
        Some(DexExecutionResult::Int(0x7fc0_0000))
    );
}

#[test]
fn builtin_float_hash_code_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IF".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let custom_nan_bits = 0x7f80_0001_u32 as i32;

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Float(1.5)]))),
        Some(DexExecutionResult::Int(1.5_f32.to_bits() as i32))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(custom_nan_bits)]))
        ),
        Some(DexExecutionResult::Int(0x7fc0_0000))
    );
}

#[test]
fn builtin_float_compare_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "compare".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IFF".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Float(1.0),
                DexValue::Float(2.0)
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Float(-0.0),
                DexValue::Float(0.0)
            ]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Float(f32::NAN),
                DexValue::Float(f32::INFINITY)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Int(f32::NAN.to_bits() as i32),
                DexValue::Int(f32::NAN.to_bits() as i32)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_float_is_nan_accepts_float_and_raw_bits() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "isNaN".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Float(1.0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(
                f32::NAN.to_bits() as i32
            )]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_float_is_infinite_accepts_float_and_raw_bits() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "isInfinite".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Float(1.0)]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Float(f32::INFINITY)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![DexValue::Int(
                f32::NEG_INFINITY.to_bits() as i32
            )]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_double_is_nan_accepts_raw_wide_bits() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Double;".to_owned(),
        name: "isNaN".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZD".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let finite_bits = 1.0_f64.to_bits() as i64;
    let nan_bits = f64::NAN.to_bits() as i64;

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(finite_bits),
                DexValue::Long(finite_bits)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(nan_bits),
                DexValue::Long(nan_bits)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_double_to_string_formats_decimal() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Double;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LD".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let bits = 1.5_f64.to_bits() as i64;

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(bits),
                DexValue::Long(bits)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("1.5")
        )))
    );
}

#[test]
fn builtin_double_to_raw_long_bits_preserves_ieee_payload() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Double;".to_owned(),
        name: "doubleToRawLongBits".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JD".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["D".to_owned()],
        },
    };
    let finite_bits = (-12.5_f64).to_bits() as i64;
    let custom_nan_bits = 0x7ff0_0000_0000_0001_u64 as i64;

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(finite_bits),
                DexValue::Long(finite_bits)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(finite_bits)))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(custom_nan_bits),
                DexValue::Long(custom_nan_bits)
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(custom_nan_bits)))
    );
}

#[test]
fn builtin_decimal_format_symbols_return_root_separators() {
    let program = DexProgram::new(Vec::new());
    let get_instance = DexMethodId {
        class_descriptor: "Ljava/text/DecimalFormatSymbols;".to_owned(),
        name: "getInstance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/text/DecimalFormatSymbols;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let decimal_separator = DexMethodId {
        class_descriptor: "Ljava/text/DecimalFormatSymbols;".to_owned(),
        name: "getDecimalSeparator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "C".to_owned(),
            return_type: "C".to_owned(),
            parameters: Vec::new(),
        },
    };
    let grouping_separator = DexMethodId {
        class_descriptor: "Ljava/text/DecimalFormatSymbols;".to_owned(),
        name: "getGroupingSeparator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "C".to_owned(),
            return_type: "C".to_owned(),
            parameters: Vec::new(),
        },
    };
    let symbols = DexValue::Reference(std::rc::Rc::from("Ljava/text/DecimalFormatSymbols;:root"));
    let symbols_invocation = test_invocation(vec![symbols.clone()]);

    assert_eq!(
        program.invoke_method(&get_instance, None),
        Some(DexExecutionResult::Value(symbols))
    );
    assert_eq!(
        program.invoke_method(&decimal_separator, Some(&symbols_invocation)),
        Some(DexExecutionResult::Int('.' as i32))
    );
    assert_eq!(
        program.invoke_method(&grouping_separator, Some(&symbols_invocation)),
        Some(DexExecutionResult::Int(',' as i32))
    );
}

#[test]
fn builtin_system_clock_methods_return_runtime_uptime() {
    let program = DexProgram::new(Vec::new());
    program.runtime.vm.borrow_mut().main_thread_uptime_millis = 456;
    let elapsed_realtime = DexMethodId {
        class_descriptor: "Landroid/os/SystemClock;".to_owned(),
        name: "elapsedRealtime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let uptime_millis = DexMethodId {
        class_descriptor: "Landroid/os/SystemClock;".to_owned(),
        name: "uptimeMillis".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&elapsed_realtime, None),
        Some(DexExecutionResult::Value(DexValue::Long(456)))
    );
    assert_eq!(
        program.invoke_method(&uptime_millis, None),
        Some(DexExecutionResult::Value(DexValue::Long(456)))
    );
}

#[test]
fn builtin_sdk_extensions_get_extension_version_returns_zero() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/os/ext/SdkExtensions;".to_owned(),
        name: "getExtensionVersion".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Int(30)]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_looper_get_main_looper_returns_bootstrap_reference() {
    let program = DexProgram::new(Vec::new());
    for name in ["getMainLooper", "myLooper"] {
        let method = DexMethodId {
            class_descriptor: "Landroid/os/Looper;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: "Landroid/os/Looper;".to_owned(),
                parameters: Vec::new(),
            },
        };

        assert_eq!(
            program.invoke_method(&method, None),
            Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Landroid/os/Looper;:main")
            )))
        );
    }
}

// cite: frameworks-base Looper.java#myLooper, sThreadLocal
#[test]
fn builtin_looper_my_looper_is_null_on_a_thread_without_a_looper() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/os/Looper;".to_owned(),
        name: "myLooper".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/Looper;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let worker = DexValue::Object(DexObjectRef {
        id: 778,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });

    let result = program.with_current_guest_thread(worker, || program.invoke_method(&method, None));

    assert_eq!(result, Some(DexExecutionResult::Value(DexValue::Null)));
}

#[test]
fn builtin_looper_get_thread_returns_main_thread_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/os/Looper;".to_owned(),
        name: "getThread".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Thread;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Landroid/os/Looper;:main",
    ))]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Thread;:main")
        )))
    );
}

#[test]
fn builtin_thread_current_thread_returns_main_thread_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "currentThread".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Thread;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Thread;:main")
        )))
    );
}

#[test]
fn builtin_thread_interrupted_returns_false_without_interrupt_state() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "interrupted".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_thread_is_interrupted_returns_false_without_interrupt_state() {
    // cite: libcore Thread.java#isInterrupted
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "isInterrupted".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let thread = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:main"));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![thread]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_thread_uncaught_exception_handler_methods_return_bootstrap_handler() {
    let program = DexProgram::new(Vec::new());
    let get_handler = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "getUncaughtExceptionHandler".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Thread$UncaughtExceptionHandler;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_default_handler = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "getDefaultUncaughtExceptionHandler".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Thread$UncaughtExceptionHandler;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let uncaught_exception = DexMethodId {
        class_descriptor: "Ljava/lang/Thread$UncaughtExceptionHandler;".to_owned(),
        name: "uncaughtException".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Thread;".to_owned(),
                "Ljava/lang/Throwable;".to_owned(),
            ],
        },
    };
    let handler = DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Thread$UncaughtExceptionHandler;:bootstrap",
    ));
    let thread = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:main"));
    let throwable = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Error;"),
    });

    assert_eq!(
        program.invoke_method(&get_handler, Some(&test_invocation(vec![thread.clone()]))),
        Some(DexExecutionResult::Value(handler.clone()))
    );
    assert_eq!(
        program.invoke_method(&get_default_handler, None),
        Some(DexExecutionResult::Value(handler.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &uncaught_exception,
            Some(&test_invocation(vec![handler, thread, throwable]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_thread_constructors_return_void() {
    let program = DexProgram::new(Vec::new());

    for (descriptor, parameters) in [
        ("()V", Vec::new()),
        (
            "(Ljava/lang/Runnable;)V",
            vec!["Ljava/lang/Runnable;".to_owned()],
        ),
        (
            "(Ljava/lang/String;)V",
            vec!["Ljava/lang/String;".to_owned()],
        ),
        (
            "(Ljava/lang/Runnable;Ljava/lang/String;)V",
            vec![
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        ),
    ] {
        let method = DexMethodId {
            class_descriptor: "Ljava/lang/Thread;".to_owned(),
            name: "<init>".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters,
            },
        };

        assert_eq!(method.proto.descriptor(), descriptor);
        let mut arguments = vec![program.allocate_object_descriptor("Ljava/lang/Thread;")];
        arguments.extend(method.proto.parameters.iter().map(|parameter| {
            if parameter == "Ljava/lang/String;" {
                string_value("worker")
            } else {
                DexValue::Null
            }
        }));
        assert_eq!(
            program.invoke_method(&method, Some(&test_invocation(arguments))),
            Some(DexExecutionResult::Void)
        );
    }
}

#[test]
fn builtin_thread_constructor_stores_target_and_name() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });
    let target = DexValue::Object(DexObjectRef {
        id: 13,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Runnable;"),
    });
    let target_field = DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/Runnable;".to_owned(),
        name: "target".to_owned(),
    };
    let name_field = DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "name".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                thread.clone(),
                target.clone(),
                DexValue::String(std::rc::Rc::from("worker"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&thread, &target_field),
        Some(target.clone())
    );
    assert_eq!(program.fw().thread_target(&thread), Some(target.clone()));
    assert_eq!(
        program.read_stored_instance_field(&thread, &name_field),
        Some(DexValue::String(std::rc::Rc::from("worker")))
    );
}

#[test]
fn builtin_thread_start_marks_thread_started() {
    let program = DexProgram::new(Vec::new());
    let start = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "start".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Lyx;"),
    });
    let started_field = DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "started".to_owned(),
    };

    assert_eq!(
        program.invoke_method(&start, Some(&test_invocation(vec![thread.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&thread, &started_field),
        Some(DexValue::Int(1))
    );
}

#[test]
fn builtin_thread_set_daemon_stores_flag() {
    let program = DexProgram::new(Vec::new());
    let set_daemon = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "setDaemon".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });
    let field = DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "daemon".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &set_daemon,
            Some(&test_invocation(vec![thread.clone(), DexValue::Int(7)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&thread, &field),
        Some(DexValue::Int(1))
    );
}

#[test]
fn builtin_thread_set_context_class_loader_stores_loader() {
    let program = DexProgram::new(Vec::new());
    let set_context_class_loader = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "setContextClassLoader".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/ClassLoader;".to_owned()],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });
    let loader = DexValue::Object(DexObjectRef {
        id: 13,
        class_descriptor: std::rc::Rc::from("Ljava/lang/ClassLoader;"),
    });
    let field = DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/ClassLoader;".to_owned(),
        name: "contextClassLoader".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &set_context_class_loader,
            Some(&test_invocation(vec![thread.clone(), loader.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&thread, &field),
        Some(loader)
    );
}

#[test]
fn builtin_thread_set_name_stores_name() {
    let program = DexProgram::new(Vec::new());
    let set_name = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "setName".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });
    let field = DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "name".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &set_name,
            Some(&test_invocation(vec![
                thread.clone(),
                DexValue::String(std::rc::Rc::from("DefaultDispatcher-worker-1"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&thread, &field),
        Some(DexValue::String(std::rc::Rc::from(
            "DefaultDispatcher-worker-1"
        )))
    );
}

#[test]
fn builtin_thread_get_id_returns_main_thread_id() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "getId".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Thread;:main",
    ))]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(1)))
    );
}

#[test]
fn builtin_handler_constructors_store_looper_and_post_delayed_queues_runnable() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/os/Looper;".to_owned()],
        },
    };
    let default_constructor = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let post_delayed = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "postDelayed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLJ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned(), "J".to_owned()],
        },
    };
    let post = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "post".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let post_at_front = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "postAtFrontOfQueue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let remove_callbacks = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "removeCallbacks".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let get_looper = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "getLooper".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/Looper;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let obtain_message = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "obtainMessage".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIL".to_owned(),
            return_type: "Landroid/os/Message;".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/lang/Object;".to_owned()],
        },
    };
    let constructor_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("handler")),
        DexValue::Reference(std::rc::Rc::from("Landroid/os/Looper;:main")),
    ]);
    let default_constructor_invocation = test_invocation(vec![DexValue::Reference(
        std::rc::Rc::from("default-handler"),
    )]);
    let get_looper_invocation =
        test_invocation(vec![DexValue::Reference(std::rc::Rc::from("handler"))]);
    let default_get_looper_invocation = test_invocation(vec![DexValue::Reference(
        std::rc::Rc::from("default-handler"),
    )]);
    let post_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("handler")),
        DexValue::Reference(std::rc::Rc::from("runnable")),
        DexValue::Long(250),
        DexValue::Long(250),
    ]);
    let second_post_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("handler")),
        DexValue::Reference(std::rc::Rc::from("other-runnable")),
        DexValue::Long(500),
        DexValue::Long(500),
    ]);
    let immediate_post_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("handler")),
        DexValue::Reference(std::rc::Rc::from("immediate-runnable")),
    ]);
    let front_post_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("handler")),
        DexValue::Reference(std::rc::Rc::from("front-runnable")),
    ]);
    let remove_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("handler")),
        DexValue::Reference(std::rc::Rc::from("runnable")),
    ]);
    let message_object = DexValue::Reference(std::rc::Rc::from("listener"));

    assert_eq!(
        program.invoke_method(&constructor, Some(&constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&default_constructor, Some(&default_constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_looper, Some(&get_looper_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/os/Looper;:main")
        )))
    );
    assert_eq!(
        program.invoke_method(&get_looper, Some(&default_get_looper_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/os/Looper;:main")
        )))
    );
    assert_eq!(
        program.invoke_method(&post_delayed, Some(&post_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&post_delayed, Some(&second_post_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&post, Some(&immediate_post_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&post_at_front, Some(&front_post_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    let Some(DexExecutionResult::Value(message)) = program.invoke_method(
        &obtain_message,
        Some(&test_invocation(vec![
            DexValue::Reference(std::rc::Rc::from("handler")),
            DexValue::Int(-1),
            message_object.clone(),
        ])),
    ) else {
        panic!("Handler.obtainMessage should return a Message object");
    };
    assert_eq!(
        program.read_stored_instance_field(&message, &message_int_field("what")),
        Some(DexValue::Int(-1))
    );
    assert_eq!(
        program.read_stored_instance_field(&message, &message_object_field("obj")),
        Some(message_object)
    );
    assert_eq!(
        program.read_stored_instance_field(&message, &message_handler_field("target")),
        Some(DexValue::Reference(std::rc::Rc::from("handler")))
    );
    assert_eq!(
        program
            .runtime
            .vm
            .borrow()
            .handler_loopers
            .get("reference:handler"),
        Some(&DexValue::Reference(std::rc::Rc::from(
            "Landroid/os/Looper;:main"
        )))
    );
    assert_eq!(
        program
            .runtime
            .vm
            .borrow()
            .handler_loopers
            .get("reference:default-handler"),
        Some(&DexValue::Reference(std::rc::Rc::from(
            "Landroid/os/Looper;:main"
        )))
    );
    assert_eq!(
        program.runtime.vm.borrow().handler_posts,
        vec![
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("front-runnable")),
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 4,
                at_front: true,
            },
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("runnable")),
                delay_millis: 250,
                due_time_millis: 250,
                sequence: 1,
                at_front: false,
            },
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("other-runnable")),
                delay_millis: 500,
                due_time_millis: 500,
                sequence: 2,
                at_front: false,
            },
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("immediate-runnable")),
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 3,
                at_front: false,
            }
        ]
    );
    assert_eq!(
        program.invoke_method(&remove_callbacks, Some(&remove_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.runtime.vm.borrow().handler_posts,
        vec![
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("front-runnable")),
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 4,
                at_front: true,
            },
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("other-runnable")),
                delay_millis: 500,
                due_time_millis: 500,
                sequence: 2,
                at_front: false,
            },
            HandlerPost {
                handler_key: "reference:handler".to_owned(),
                runnable: DexValue::Reference(std::rc::Rc::from("immediate-runnable")),
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 3,
                at_front: false,
            }
        ]
    );
}

#[test]
fn aosp_messagequeue_androidx_androiduidispatcher_remove_callbacks_uses_runnable_identity() {
    let program = DexProgram::new(Vec::new());
    let remove_callbacks = DexMethodId {
        class_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "removeCallbacks".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let handler = DexValue::Reference(std::rc::Rc::from("Landroid/os/Handler;:compose"));
    let handler_key = map_identity_key(&handler);
    let posted_dispatcher = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Landroidx/compose/ui/platform/AndroidUiDispatcher;"),
    });
    let remove_dispatcher = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Runnable;"),
    });
    let other_runnable = DexValue::Object(DexObjectRef {
        id: 43,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Runnable;"),
    });

    {
        program
            .runtime
            .post_handler_runnable(handler_key.clone(), posted_dispatcher, 0, false);
        program.runtime.post_handler_runnable(
            handler_key.clone(),
            other_runnable.clone(),
            0,
            false,
        );
        program
            .runtime
            .vm
            .borrow_mut()
            .choreographer_frame_callbacks
            .push(remove_dispatcher.clone());
    }

    assert_eq!(
        program.invoke_method(
            &remove_callbacks,
            Some(&test_invocation(vec![handler, remove_dispatcher.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.runtime.vm.borrow().handler_posts,
        vec![HandlerPost {
            handler_key,
            runnable: other_runnable,
            delay_millis: 0,
            due_time_millis: 0,
            sequence: 2,
            at_front: false,
        }]
    );
    assert_eq!(
        program.runtime.vm.borrow().choreographer_frame_callbacks,
        vec![remove_dispatcher]
    );
}

fn instant_to_epoch_milli_method() -> DexMethodId {
    DexMethodId {
        class_descriptor: "Ljava/time/Instant;".to_owned(),
        name: "toEpochMilli".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    }
}

fn instant_get_epoch_second_method() -> DexMethodId {
    DexMethodId {
        class_descriptor: "Ljava/time/Instant;".to_owned(),
        name: "getEpochSecond".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    }
}

fn instant_get_nano_method() -> DexMethodId {
    DexMethodId {
        class_descriptor: "Ljava/time/Instant;".to_owned(),
        name: "getNano".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    }
}

// cite: libcore Long.java#compare
#[test]
fn long_compare_returns_sign_of_ordering() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        name: "compare".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned(), "J".to_owned()],
        },
    };
    let compare = |left: i64, right: i64| {
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(left),
                DexValue::Long(left),
                DexValue::Long(right),
                DexValue::Long(right),
            ])),
        )
    };

    assert_eq!(compare(1, 2), Some(DexExecutionResult::Int(-1)));
    assert_eq!(compare(2, 2), Some(DexExecutionResult::Int(0)));
    assert_eq!(compare(3, 2), Some(DexExecutionResult::Int(1)));
}

// cite: libcore Integer.java#max, min
#[test]
fn integer_max_and_min_mirror_math() {
    let program = DexProgram::new(Vec::new());
    let build = |name: &str| DexMethodId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &build("max"),
            Some(&test_invocation(vec![DexValue::Int(-3), DexValue::Int(7)]))
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(
            &build("min"),
            Some(&test_invocation(vec![DexValue::Int(-3), DexValue::Int(7)]))
        ),
        Some(DexExecutionResult::Int(-3))
    );
}

// cite: libcore Math.java#abs
#[test]
fn math_abs_long_mirrors_libcore() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "abs".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JJ".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let invoke = |value: i64| {
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(value),
                DexValue::Long(value),
            ])),
        )
    };

    assert_eq!(
        invoke(-42),
        Some(DexExecutionResult::Value(DexValue::Long(42)))
    );
    assert_eq!(
        invoke(7),
        Some(DexExecutionResult::Value(DexValue::Long(7)))
    );
    assert_eq!(
        invoke(i64::MIN),
        Some(DexExecutionResult::Value(DexValue::Long(i64::MIN)))
    );
}

#[test]
fn system_get_security_manager_is_null_and_inheritable_thread_local_constructs() {
    // cite: libcore System.java#getSecurityManager
    // cite: libcore InheritableThreadLocal.java#InheritableThreadLocal
    let program = DexProgram::new(Vec::new());
    let manager = program.invoke_method(
        &test_method(
            "Ljava/lang/System;",
            "getSecurityManager",
            "Ljava/lang/SecurityManager;",
            &[],
        ),
        Some(&test_invocation(Vec::new())),
    );
    assert_eq!(manager, Some(DexExecutionResult::Value(DexValue::Null)));
    let local = program.allocate_object("Ljava/lang/InheritableThreadLocal;".to_owned());
    let constructed = program.invoke_method(
        &test_method("Ljava/lang/InheritableThreadLocal;", "<init>", "V", &[]),
        Some(&test_invocation(vec![local])),
    );
    assert_eq!(constructed, Some(DexExecutionResult::Void));
}

#[test]
fn parse_long_date_parse_and_equals_ignore_case_null_follow_libcore() {
    // cite: libcore Long.java#parseLong
    // cite: libcore String.java#equalsIgnoreCase
    // cite: libcore Date.java#parse
    let program = DexProgram::new(Vec::new());
    let text = |value: &str| DexValue::String(std::rc::Rc::from(value));
    let parse_long = test_method(
        "Ljava/lang/Long;",
        "parseLong",
        "J",
        &["Ljava/lang/String;"],
    );
    assert_eq!(
        program.invoke_method(&parse_long, Some(&test_invocation(vec![text("2595")]))),
        Some(DexExecutionResult::Value(DexValue::Long(2595)))
    );
    assert!(matches!(
        program.invoke_method(&parse_long, Some(&test_invocation(vec![text("25x")]))),
        Some(DexExecutionResult::Throw(_))
    ));
    let equals_ignore_case = test_method(
        "Ljava/lang/String;",
        "equalsIgnoreCase",
        "Z",
        &["Ljava/lang/String;"],
    );
    assert_eq!(
        program.invoke_method(
            &equals_ignore_case,
            Some(&test_invocation(vec![text("GET"), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    let date_parse = test_method("Ljava/util/Date;", "parse", "J", &["Ljava/lang/String;"]);
    assert_eq!(
        program.invoke_method(
            &date_parse,
            Some(&test_invocation(vec![text(
                "Thu, 17 Dec 2026 09:00:00 GMT"
            )]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1_797_498_000_000)))
    );
}

#[test]
fn tree_map_with_case_insensitive_order_matches_keys_through_the_comparator() {
    // cite: libcore TreeMap.java#TreeMap, put, get, containsKey, remove
    // cite: libcore String.java#CASE_INSENSITIVE_ORDER
    let program = DexProgram::new(Vec::new());
    let text = |value: &str| DexValue::String(std::rc::Rc::from(value));
    let comparator = program
        .fw()
        .bootstrap_static_field(&DexFieldId {
            class_descriptor: "Ljava/lang/String;".to_owned(),
            type_descriptor: "Ljava/util/Comparator;".to_owned(),
            name: "CASE_INSENSITIVE_ORDER".to_owned(),
        })
        .unwrap();
    let map = construct(
        &program,
        "Ljava/util/TreeMap;",
        &["Ljava/util/Comparator;"],
        &[comparator],
    );
    let call = |name: &str, proto_return: &str, parameters: &[&str], arguments: Vec<DexValue>| {
        let method = test_method("Ljava/util/TreeMap;", name, proto_return, parameters);
        program.invoke_method(&method, Some(&test_invocation(arguments)))
    };

    call(
        "put",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;", "Ljava/lang/Object;"],
        vec![map.clone(), text("Content-Type"), text("json")],
    );
    assert_eq!(
        call(
            "get",
            "Ljava/lang/Object;",
            &["Ljava/lang/Object;"],
            vec![map.clone(), text("content-type")]
        ),
        Some(DexExecutionResult::Value(text("json")))
    );
    assert_eq!(
        call(
            "containsKey",
            "Z",
            &["Ljava/lang/Object;"],
            vec![map.clone(), text("CONTENT-TYPE")]
        ),
        Some(DexExecutionResult::Int(1))
    );
    call(
        "put",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;", "Ljava/lang/Object;"],
        vec![map.clone(), text("content-type"), text("xml")],
    );
    assert_eq!(
        call("size", "I", &[], vec![map.clone()]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        call(
            "remove",
            "Ljava/lang/Object;",
            &["Ljava/lang/Object;"],
            vec![map.clone(), text("CONTENT-type")]
        ),
        Some(DexExecutionResult::Value(text("xml")))
    );
    assert_eq!(
        call("size", "I", &[], vec![map]),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn crc32_and_reverse_bytes_follow_libcore() {
    // cite: libcore CRC32.java#update, getValue
    // cite: libcore Short.java#reverseBytes
    // cite: libcore Integer.java#reverseBytes
    // cite: libcore Long.java#reverseBytes
    let program = DexProgram::new(Vec::new());
    let crc = DexValue::Object(DexObjectRef {
        id: 41,
        class_descriptor: std::rc::Rc::from("Ljava/util/zip/CRC32;"),
    });
    let init = test_method("Ljava/util/zip/CRC32;", "<init>", "V", &[]);
    let update = test_method("Ljava/util/zip/CRC32;", "update", "V", &["I"]);
    let get_value = test_method("Ljava/util/zip/CRC32;", "getValue", "J", &[]);
    program.invoke_method(&init, Some(&test_invocation(vec![crc.clone()])));
    for byte in b"123456789" {
        program.invoke_method(
            &update,
            Some(&test_invocation(vec![
                crc.clone(),
                DexValue::Int(i32::from(*byte)),
            ])),
        );
    }
    assert_eq!(
        program.invoke_method(&get_value, Some(&test_invocation(vec![crc]))),
        Some(DexExecutionResult::Value(DexValue::Long(0xCBF4_3926)))
    );
    let reverse = test_method("Ljava/lang/Short;", "reverseBytes", "S", &["S"]);
    assert_eq!(
        program.invoke_method(
            &reverse,
            Some(&test_invocation(vec![DexValue::Int(0x0102)]))
        ),
        Some(DexExecutionResult::Int(0x0201))
    );
    assert_eq!(
        program.invoke_method(
            &reverse,
            Some(&test_invocation(vec![DexValue::Int(0x00ff)]))
        ),
        Some(DexExecutionResult::Int(-256))
    );
    let reversed = |class: &str, kind: &str, value: DexValue| {
        call_static(&program, class, "reverseBytes", &[kind], kind, &[value])
    };
    assert_eq!(
        reversed("Ljava/lang/Integer;", "I", DexValue::Int(0x0102_0380)),
        DexValue::Int(0x8003_0201_u32 as i32)
    );
    assert_eq!(
        reversed(
            "Ljava/lang/Long;",
            "J",
            DexValue::Long(0x0102_0304_0506_0708)
        ),
        DexValue::Long(0x0807_0605_0403_0201)
    );
}

#[test]
fn inflater_decompresses_a_raw_deflate_stream_in_small_output_chunks() {
    // cite: libcore Inflater.java#Inflater, setInput, inflate, finished, needsInput, getRemaining
    let program = DexProgram::new(Vec::new());
    let inflater = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Ljava/util/zip/Inflater;"),
    });
    let method = |name: &str, return_type: &str, parameters: &[&str]| {
        test_method("Ljava/util/zip/Inflater;", name, return_type, parameters)
    };
    let stored_block = [0x01u8, 0x05, 0x00, 0xFA, 0xFF, b'h', b'e', b'l', b'l', b'o'];
    let input = program.allocate_filled_array(
        "[B".to_owned(),
        stored_block
            .iter()
            .map(|byte| DexValue::Int(i32::from(*byte)))
            .collect(),
    );
    let output = program.allocate_filled_array("[B".to_owned(), vec![DexValue::Int(0); 3]);
    program.invoke_method(
        &method("<init>", "V", &["Z"]),
        Some(&test_invocation(vec![inflater.clone(), DexValue::Int(1)])),
    );
    program.invoke_method(
        &method("setInput", "V", &["[B", "I", "I"]),
        Some(&test_invocation(vec![
            inflater.clone(),
            input,
            DexValue::Int(0),
            DexValue::Int(10),
        ])),
    );
    let inflate = method("inflate", "I", &["[B", "I", "I"]);
    let mut text = Vec::new();
    for _ in 0..4 {
        let Some(DexExecutionResult::Int(count)) = program.invoke_method(
            &inflate,
            Some(&test_invocation(vec![
                inflater.clone(),
                output.clone(),
                DexValue::Int(0),
                DexValue::Int(3),
            ])),
        ) else {
            panic!("inflate should return a count");
        };
        let bytes = program.array_to_vec(&output).expect("output array");
        for value in &bytes[..count as usize] {
            let DexValue::Int(byte) = value else {
                panic!("byte element");
            };
            text.push(*byte as u8);
        }
    }
    assert_eq!(text, b"hello");
    assert_eq!(
        program.invoke_method(
            &method("finished", "Z", &[]),
            Some(&test_invocation(vec![inflater.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method("getRemaining", "I", &[]),
            Some(&test_invocation(vec![inflater]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn inflater_loop_over_chunked_input_recovers_every_output_byte() {
    // cite: libcore Inflater.java#setInput, needsInput, inflate, finished
    use std::io::Write;
    let program = DexProgram::new(Vec::new());
    let original: Vec<u8> = (0..3_000_000u32)
        .map(|index| (index.wrapping_mul(2_654_435_761) >> 24) as u8 % 61 + 32)
        .collect();
    let mut encoder =
        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&original).expect("deflate input");
    let mut compressed = encoder.finish().expect("deflate finish");
    let deflate_length = compressed.len();
    compressed.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let inflater = DexValue::Object(DexObjectRef {
        id: 43,
        class_descriptor: std::rc::Rc::from("Ljava/util/zip/Inflater;"),
    });
    let method = |name: &str, return_type: &str, parameters: &[&str]| {
        test_method("Ljava/util/zip/Inflater;", name, return_type, parameters)
    };
    let call_bool = |name: &str| {
        program.invoke_method(
            &method(name, "Z", &[]),
            Some(&test_invocation(vec![inflater.clone()])),
        ) == Some(DexExecutionResult::Int(1))
    };
    program.invoke_method(
        &method("<init>", "V", &["Z"]),
        Some(&test_invocation(vec![inflater.clone(), DexValue::Int(1)])),
    );
    let output = program.allocate_filled_array("[B".to_owned(), vec![DexValue::Int(0); 1000]);
    let inflate = method("inflate", "I", &["[B", "I", "I"]);
    let mut recovered = Vec::new();
    let mut fed = 0;
    let mut at_finish = None;
    for chunk in compressed.chunks(4098) {
        if call_bool("finished") {
            break;
        }
        fed += chunk.len();
        let input = program.allocate_filled_array(
            "[B".to_owned(),
            chunk
                .iter()
                .map(|byte| DexValue::Int(i32::from(*byte as i8)))
                .collect(),
        );
        program.invoke_method(
            &method("setInput", "V", &["[B", "I", "I"]),
            Some(&test_invocation(vec![
                inflater.clone(),
                input,
                DexValue::Int(0),
                DexValue::Int(chunk.len() as i32),
            ])),
        );
        while !call_bool("needsInput") && !call_bool("finished") {
            let Some(DexExecutionResult::Int(count)) = program.invoke_method(
                &inflate,
                Some(&test_invocation(vec![
                    inflater.clone(),
                    output.clone(),
                    DexValue::Int(0),
                    DexValue::Int(1000),
                ])),
            ) else {
                panic!("inflate should return a count");
            };
            let bytes = program.array_to_vec(&output).expect("output array");
            for value in &bytes[..count as usize] {
                let DexValue::Int(byte) = value else {
                    panic!("byte element");
                };
                recovered.push(*byte as u8);
            }
        }
        if call_bool("finished") {
            at_finish = program.invoke_method(
                &method("getRemaining", "I", &[]),
                Some(&test_invocation(vec![inflater.clone()])),
            );
        }
    }
    assert!(call_bool("finished"));
    assert_eq!(recovered.len(), original.len());
    assert!(recovered == original);
    assert_eq!(
        at_finish,
        Some(DexExecutionResult::Int((fed - deflate_length) as i32))
    );
}

#[test]
fn message_digest_update_in_chunks_equals_one_shot_digest_without_guest_copies() {
    // cite: libcore MessageDigest.java#update, digest
    let program = DexProgram::new(Vec::new());
    let get_instance = test_method(
        "Ljava/security/MessageDigest;",
        "getInstance",
        "Ljava/security/MessageDigest;",
        &["Ljava/lang/String;"],
    );
    let Some(DexExecutionResult::Value(digest)) = program.invoke_method(
        &get_instance,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "SHA-256",
        ))])),
    ) else {
        panic!("getInstance should return a digest");
    };
    let update = test_method("Ljava/security/MessageDigest;", "update", "V", &["[B"]);
    let finish = test_method("Ljava/security/MessageDigest;", "digest", "[B", &[]);
    for part in [&b"ab"[..], &b"c"[..]] {
        let array = program.allocate_filled_array(
            "[B".to_owned(),
            part.iter()
                .map(|byte| DexValue::Int(i32::from(*byte)))
                .collect(),
        );
        program.invoke_method(&update, Some(&test_invocation(vec![digest.clone(), array])));
    }
    let Some(DexExecutionResult::Value(result)) =
        program.invoke_method(&finish, Some(&test_invocation(vec![digest])))
    else {
        panic!("digest should return a byte array");
    };
    let bytes: Vec<u8> = program
        .array_to_vec(&result)
        .expect("digest array")
        .iter()
        .map(|value| match value {
            DexValue::Int(byte) => *byte as u8,
            _ => 0,
        })
        .collect();
    assert_eq!(bytes[..4], [0xba, 0x78, 0x16, 0xbf]);
}

#[test]
fn crc32_update_range_over_chunks_equals_the_one_shot_crc() {
    // cite: libcore CRC32.java#update, getValue
    let program = DexProgram::new(Vec::new());
    let data: Vec<u8> = (0..200_000u32)
        .map(|index| (index * 31 % 251) as u8)
        .collect();
    let crc = DexValue::Object(DexObjectRef {
        id: 45,
        class_descriptor: std::rc::Rc::from("Ljava/util/zip/CRC32;"),
    });
    let init = test_method("Ljava/util/zip/CRC32;", "<init>", "V", &[]);
    let update = test_method("Ljava/util/zip/Checksum;", "update", "V", &["[B", "I", "I"]);
    let get_value = test_method("Ljava/util/zip/CRC32;", "getValue", "J", &[]);
    program.invoke_method(&init, Some(&test_invocation(vec![crc.clone()])));
    let array = program.allocate_filled_array(
        "[B".to_owned(),
        data.iter()
            .map(|byte| DexValue::Int(i32::from(*byte as i8)))
            .collect(),
    );
    for start in (0..data.len()).step_by(4098) {
        let length = 4098.min(data.len() - start);
        program.invoke_method(
            &update,
            Some(&test_invocation(vec![
                crc.clone(),
                array.clone(),
                DexValue::Int(start as i32),
                DexValue::Int(length as i32),
            ])),
        );
    }
    let mut expected = flate2::Crc::new();
    expected.update(&data);
    assert_eq!(
        program.invoke_method(&get_value, Some(&test_invocation(vec![crc]))),
        Some(DexExecutionResult::Value(DexValue::Long(i64::from(
            expected.sum()
        ))))
    );
}

#[test]
fn heap_byte_buffer_array_aliases_the_buffer_contents() {
    // cite: libcore ByteBuffer.java#allocate, array
    let program = DexProgram::new(Vec::new());
    let allocate = test_method(
        "Ljava/nio/ByteBuffer;",
        "allocate",
        "Ljava/nio/ByteBuffer;",
        &["I"],
    );
    let array_method = test_method("Ljava/nio/ByteBuffer;", "array", "[B", &[]);
    let get = test_method("Ljava/nio/ByteBuffer;", "get", "B", &["I"]);
    let Some(DexExecutionResult::Value(buffer)) =
        program.invoke_method(&allocate, Some(&test_invocation(vec![DexValue::Int(4)])))
    else {
        panic!("allocate should return a buffer");
    };
    let Some(DexExecutionResult::Value(first)) =
        program.invoke_method(&array_method, Some(&test_invocation(vec![buffer.clone()])))
    else {
        panic!("array should return the backing array");
    };
    let Some(DexExecutionResult::Value(second)) =
        program.invoke_method(&array_method, Some(&test_invocation(vec![buffer.clone()])))
    else {
        panic!("array should return the backing array");
    };
    assert_eq!(first, second);
    assert!(program.array_set(&first, 1, DexValue::Int(7)));
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![buffer, DexValue::Int(1)]))),
        Some(DexExecutionResult::Int(7))
    );
}

#[test]
fn build_supported_abis_is_a_string_array_with_the_host_abi() {
    // cite: frameworks-base Build.java#SUPPORTED_ABIS
    let program = DexProgram::new(Vec::new());
    let field = DexFieldId {
        class_descriptor: "Landroid/os/Build;".to_owned(),
        type_descriptor: "[Ljava/lang/String;".to_owned(),
        name: "SUPPORTED_ABIS".to_owned(),
    };
    let value = FrameworkVm::bootstrap_static_field(&program, &field).expect("array");
    assert_eq!(program.array_len(&value), Some(1));
    assert_eq!(
        program.array_get(&value, 0),
        Some(DexValue::String(std::rc::Rc::from("x86_64")))
    );
}

#[test]
fn package_manager_system_available_features_is_an_array_consistent_with_has_system_feature() {
    // cite: frameworks-base PackageManager.java#getSystemAvailableFeatures, hasSystemFeature
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Landroid/content/pm/PackageManager;",
        "getSystemAvailableFeatures",
        "[Landroid/content/pm/FeatureInfo;",
        &[],
    );
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/pm/PackageManager;.bootstrap",
    ));
    let Some(DexExecutionResult::Value(features)) =
        program.invoke_method(&method, Some(&test_invocation(vec![manager])))
    else {
        panic!("features array expected");
    };
    assert_eq!(program.array_len(&features), Some(1));
    let info = program.array_get(&features, 0).expect("feature info");
    let name_field = DexFieldId {
        class_descriptor: "Landroid/content/pm/FeatureInfo;".to_owned(),
        name: "name".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    };
    assert_eq!(
        FrameworkVm::read_stored_instance_field(&program, &info, &name_field),
        Some(DexValue::String(std::rc::Rc::from(
            "android.hardware.touchscreen"
        )))
    );

    let has_feature = test_method(
        "Landroid/content/pm/PackageManager;",
        "hasSystemFeature",
        "Z",
        &["Ljava/lang/String;"],
    );
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/pm/PackageManager;.bootstrap",
    ));
    for (feature, expected) in [
        ("android.hardware.touchscreen", 1),
        ("android.hardware.camera", 0),
    ] {
        assert_eq!(
            program.invoke_method(
                &has_feature,
                Some(&test_invocation(vec![
                    manager.clone(),
                    DexValue::String(std::rc::Rc::from(feature))
                ]))
            ),
            Some(DexExecutionResult::Int(expected))
        );
    }
}

#[test]
fn file_separator_statics_match_android() {
    // cite: libcore File.java#separator, separatorChar, pathSeparator, pathSeparatorChar
    let field = |name: &str, type_descriptor: &str| DexFieldId {
        class_descriptor: "Ljava/io/File;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    };

    assert_eq!(
        bootstrap_static_field(&field("separator", "Ljava/lang/String;")),
        Some(DexValue::String(std::rc::Rc::from("/")))
    );
    assert_eq!(
        bootstrap_static_field(&field("separatorChar", "C")),
        Some(DexValue::Int(47))
    );
    assert_eq!(
        bootstrap_static_field(&field("pathSeparatorChar", "C")),
        Some(DexValue::Int(58))
    );
}

#[test]
fn arrays_copy_of_range_bytes_copies_and_zero_pads() {
    // cite: libcore Arrays.java#copyOfRange
    let program = DexProgram::new(Vec::new());
    let method = test_method("Ljava/util/Arrays;", "copyOfRange", "[B", &["[B", "I", "I"]);
    let source =
        program.allocate_filled_array("[B".to_owned(), (1..=4).map(DexValue::Int).collect());
    let Some(DexExecutionResult::Value(copy)) = program.invoke_method(
        &method,
        Some(&test_invocation(vec![
            source,
            DexValue::Int(1),
            DexValue::Int(6),
        ])),
    ) else {
        panic!("copyOfRange should return an array");
    };
    assert_eq!(
        program.array_to_vec(&copy),
        Some(vec![
            DexValue::Int(2),
            DexValue::Int(3),
            DexValue::Int(4),
            DexValue::Int(0),
            DexValue::Int(0)
        ])
    );
}

#[test]
fn digest_input_stream_updates_the_digest_with_the_bytes_read() {
    // cite: libcore DigestInputStream.java#read
    let program = DexProgram::new(Vec::new());
    let Some(DexExecutionResult::Value(digest)) = program.invoke_method(
        &test_method(
            "Ljava/security/MessageDigest;",
            "getInstance",
            "Ljava/security/MessageDigest;",
            &["Ljava/lang/String;"],
        ),
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "SHA-256",
        ))])),
    ) else {
        panic!("getInstance should return a digest");
    };
    let content = program.allocate_filled_array(
        "[B".to_owned(),
        b"abc"
            .iter()
            .map(|b| DexValue::Int(i32::from(*b)))
            .collect(),
    );
    let inner = program.allocate_object("Ljava/io/ByteArrayInputStream;".to_owned());
    program.invoke_method(
        &test_method("Ljava/io/ByteArrayInputStream;", "<init>", "V", &["[B"]),
        Some(&test_invocation(vec![inner.clone(), content])),
    );
    let stream = program.allocate_object("Ljava/security/DigestInputStream;".to_owned());
    program.invoke_method(
        &test_method(
            "Ljava/security/DigestInputStream;",
            "<init>",
            "V",
            &["Ljava/io/InputStream;", "Ljava/security/MessageDigest;"],
        ),
        Some(&test_invocation(vec![
            stream.clone(),
            inner,
            digest.clone(),
        ])),
    );
    let buffer = program.allocate_filled_array("[B".to_owned(), vec![DexValue::Int(0); 8]);
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Ljava/security/DigestInputStream;",
                "read",
                "I",
                &["[B", "I", "I"]
            ),
            Some(&test_invocation(vec![
                stream.clone(),
                buffer.clone(),
                DexValue::Int(0),
                DexValue::Int(8),
            ])),
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Ljava/security/DigestInputStream;",
                "read",
                "I",
                &["[B", "I", "I"]
            ),
            Some(&test_invocation(vec![
                stream,
                buffer,
                DexValue::Int(0),
                DexValue::Int(8),
            ])),
        ),
        Some(DexExecutionResult::Int(-1))
    );
    let Some(DexExecutionResult::Value(result)) = program.invoke_method(
        &test_method("Ljava/security/MessageDigest;", "digest", "[B", &[]),
        Some(&test_invocation(vec![digest])),
    ) else {
        panic!("digest should return a byte array");
    };
    let bytes: Vec<i32> = program
        .array_to_vec(&result)
        .expect("digest array")
        .iter()
        .take(4)
        .map(|value| match value {
            DexValue::Int(byte) => *byte & 0xff,
            _ => -1,
        })
        .collect();
    assert_eq!(bytes, [0xba, 0x78, 0x16, 0xbf]);
}

// cite: libcore Math.java#min
#[test]
fn builtin_math_min_double_matches_java_behavior() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Math;".to_owned(),
        name: "min".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "DDD".to_owned(),
            return_type: "D".to_owned(),
            parameters: vec!["D".to_owned(), "D".to_owned()],
        },
    };
    let min = |left: f64, right: f64| {
        let (left, right) = (left.to_bits() as i64, right.to_bits() as i64);
        let Some(DexExecutionResult::Value(DexValue::Long(bits))) = program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Long(left),
                DexValue::Long(left),
                DexValue::Long(right),
                DexValue::Long(right),
            ])),
        ) else {
            panic!("Math.min(double, double) did not return a double");
        };
        f64::from_bits(bits as u64)
    };

    assert_eq!(min(0.5, 1.0), 0.5);
    assert!(min(0.0, -0.0).is_sign_negative());
    assert!(min(f64::NAN, 1.0).is_nan());
}

// cite: frameworks-base PackageInstaller.java#createSession, openSession, commit
// cite: frameworks-base PendingIntent.java#getIntentSender
#[test]
fn package_installer_commit_without_data_reports_invalid_failure_once() {
    let program = DexProgram::new(Vec::new());
    let call = |class: &str, name: &str, ret: &str, params: &[&str], args: Vec<DexValue>| {
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: ret.to_owned(),
                parameters: params.iter().map(|p| (*p).to_owned()).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };
    let installer = program.allocate_object("Landroid/content/pm/PackageInstaller;".to_owned());
    let params_class = "Landroid/content/pm/PackageInstaller$SessionParams;";
    let params = program.allocate_object(params_class.to_owned());
    call(
        params_class,
        "<init>",
        "V",
        &["I"],
        vec![params.clone(), DexValue::Int(1)],
    );

    let Some(DexExecutionResult::Int(session_id)) = call(
        "Landroid/content/pm/PackageInstaller;",
        "createSession",
        "I",
        &[params_class],
        vec![installer.clone(), params],
    ) else {
        panic!("createSession should return a session id");
    };
    let Some(DexExecutionResult::Value(session)) = call(
        "Landroid/content/pm/PackageInstaller;",
        "openSession",
        "Landroid/content/pm/PackageInstaller$Session;",
        &["I"],
        vec![installer, DexValue::Int(session_id)],
    ) else {
        panic!("openSession should return the session");
    };

    let context = program.allocate_object("Landroid/content/Context;".to_owned());
    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let Some(DexExecutionResult::Value(pending)) = call(
        "Landroid/app/PendingIntent;",
        "getBroadcast",
        "Landroid/app/PendingIntent;",
        &[
            "Landroid/content/Context;",
            "I",
            "Landroid/content/Intent;",
            "I",
        ],
        vec![context, DexValue::Int(1), intent.clone(), DexValue::Int(0)],
    ) else {
        panic!("getBroadcast should return a PendingIntent");
    };
    let Some(DexExecutionResult::Value(sender)) = call(
        "Landroid/app/PendingIntent;",
        "getIntentSender",
        "Landroid/content/IntentSender;",
        &[],
        vec![pending],
    ) else {
        panic!("getIntentSender should return an IntentSender");
    };

    let commit = |session: &DexValue, sender: &DexValue| {
        call(
            "Landroid/content/pm/PackageInstaller$Session;",
            "commit",
            "V",
            &["Landroid/content/IntentSender;"],
            vec![session.clone(), sender.clone()],
        )
    };
    assert_eq!(commit(&session, &sender), Some(DexExecutionResult::Void));
    assert_eq!(
        call(
            "Landroid/content/Intent;",
            "getIntExtra",
            "I",
            &["Ljava/lang/String;", "I"],
            vec![
                intent,
                DexValue::String(std::rc::Rc::from("android.content.pm.extra.STATUS")),
                DexValue::Int(-99),
            ],
        ),
        Some(DexExecutionResult::Int(4))
    );
    assert!(matches!(
        commit(&session, &sender),
        Some(DexExecutionResult::Throw(_))
    ));
}

// cite: frameworks-base ContextImpl.java#registerReceiver, unregisterReceiver
#[test]
fn unregister_receiver_removes_the_registration_and_rejects_an_unknown_receiver() {
    let program = DexProgram::new(Vec::new());
    let call = |name: &str, ret: &str, params: &[&str], args: Vec<DexValue>| {
        let method = DexMethodId {
            class_descriptor: "Landroid/content/Context;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: ret.to_owned(),
                parameters: params.iter().map(|p| (*p).to_owned()).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };
    let context = program.allocate_object("Landroid/content/Context;".to_owned());
    let receiver = program.allocate_object("Landroid/content/BroadcastReceiver;".to_owned());
    let filter = program.allocate_object("Landroid/content/IntentFilter;".to_owned());
    let receiver_class = "Landroid/content/BroadcastReceiver;";

    assert_eq!(
        call(
            "registerReceiver",
            "Landroid/content/Intent;",
            &[receiver_class, "Landroid/content/IntentFilter;"],
            vec![context.clone(), receiver.clone(), filter],
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let unregister = || {
        call(
            "unregisterReceiver",
            "V",
            &[receiver_class],
            vec![context.clone(), receiver.clone()],
        )
    };
    assert_eq!(unregister(), Some(DexExecutionResult::Void));
    assert!(matches!(unregister(), Some(DexExecutionResult::Throw(_))));
}

// cite: frameworks-base Intent.java#getParcelableExtra, getStringArrayListExtra
#[test]
fn intent_without_extras_returns_null_for_parcelable_and_string_list_extras() {
    let program = DexProgram::new(Vec::new());
    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let name = DexValue::String(std::rc::Rc::from("android.intent.extra.INTENT"));
    let call = |method: &str, ret: &str, params: &[&str], args: Vec<DexValue>| {
        let method = DexMethodId {
            class_descriptor: "Landroid/content/Intent;".to_owned(),
            name: method.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "L".to_owned(),
                return_type: ret.to_owned(),
                parameters: params.iter().map(|p| (*p).to_owned()).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    assert_eq!(
        call(
            "getParcelableExtra",
            "Ljava/lang/Object;",
            &["Ljava/lang/String;", "Ljava/lang/Class;"],
            vec![intent.clone(), name.clone(), DexValue::Null],
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        call(
            "getStringArrayListExtra",
            "Ljava/util/ArrayList;",
            &["Ljava/lang/String;"],
            vec![intent, name],
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

// cite: frameworks-base Process.java#isIsolatedUid, FIRST_ISOLATED_UID, LAST_ISOLATED_UID, FIRST_APP_ZYGOTE_ISOLATED_UID, LAST_APP_ZYGOTE_ISOLATED_UID
// cite: frameworks-base UserHandle.java#getAppId, PER_USER_RANGE
#[test]
fn builtin_process_is_isolated_uid_covers_both_isolated_ranges_for_every_user() {
    let program = DexProgram::new(Vec::new());
    let is_isolated = |uid: i32| {
        let method = test_method("Landroid/os/Process;", "isIsolated", "Z", &["I"]);
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(uid)])))
    };

    assert_eq!(is_isolated(99000), Some(DexExecutionResult::Int(1)));
    assert_eq!(is_isolated(90000), Some(DexExecutionResult::Int(1)));
    assert_eq!(is_isolated(199999), Some(DexExecutionResult::Int(1)));
    assert_eq!(is_isolated(89999), Some(DexExecutionResult::Int(0)));
    assert_eq!(is_isolated(10000), Some(DexExecutionResult::Int(0)));

    let own = test_method("Landroid/os/Process;", "isIsolated", "Z", &[]);
    assert_eq!(
        program.invoke_method(&own, None),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: libcore Thread.java#setDefaultUncaughtExceptionHandler, getDefaultUncaughtExceptionHandler
#[test]
fn builtin_thread_default_uncaught_exception_handler_returns_the_one_that_was_set() {
    let program = DexProgram::new(Vec::new());
    let handler_type = "Ljava/lang/Thread$UncaughtExceptionHandler;";
    let handler = DexValue::Reference(std::rc::Rc::from("Lfoo/Handler;:custom"));
    let set = test_method(
        "Ljava/lang/Thread;",
        "setDefaultUncaughtExceptionHandler",
        "V",
        &[handler_type],
    );
    let get = test_method(
        "Ljava/lang/Thread;",
        "getDefaultUncaughtExceptionHandler",
        handler_type,
        &[],
    );

    assert_eq!(
        program.invoke_method(&set, Some(&test_invocation(vec![handler.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(Vec::new()))),
        Some(DexExecutionResult::Value(handler))
    );
}

// cite: frameworks-base DefaultDatabaseErrorHandler.java#DefaultDatabaseErrorHandler
#[test]
fn builtin_default_database_error_handler_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let handler =
        program.allocate_object_descriptor("Landroid/database/DefaultDatabaseErrorHandler;");
    let init = test_method(
        "Landroid/database/DefaultDatabaseErrorHandler;",
        "<init>",
        "V",
        &[],
    );

    assert_eq!(
        program.invoke_method(&init, Some(&test_invocation(vec![handler]))),
        Some(DexExecutionResult::Void)
    );
}

// cite: frameworks-base ResultReceiver.java#ResultReceiver, send, onReceiveResult
#[test]
fn builtin_result_receiver_without_a_handler_calls_the_overriding_on_receive_result() {
    use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
    const RECEIVER: &str = "Lwinedroid/tests/CodeReceiver;";
    let bytes = build_dex(&TestClass {
        descriptor: RECEIVER,
        superclass: "Landroid/os/ResultReceiver;",
        static_fields: &[("code", "I")],
        methods: vec![TestMethod {
            name: "onReceiveResult",
            return_type: "V",
            parameters: &["I", "Landroid/os/Bundle;"],
            constructor: false,
            registers: 4,
            code: vec![Op::Sput(2, "code"), Op::ReturnVoid],
        }],
    });
    let program = DexProgram::new(vec![
        crate::dex::parse_dex_file("receiver.dex", bytes).expect("dex")
    ]);
    let receiver = program.allocate_object_descriptor(RECEIVER);
    let init = test_method(
        "Landroid/os/ResultReceiver;",
        "<init>",
        "V",
        &["Landroid/os/Handler;"],
    );
    let send = test_method(
        "Landroid/os/ResultReceiver;",
        "send",
        "V",
        &["I", "Landroid/os/Bundle;"],
    );

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![receiver.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    let sent = program.invoke_method(
        &send,
        Some(&test_invocation(vec![
            receiver,
            DexValue::Int(7),
            DexValue::Null,
        ])),
    );

    assert_eq!(sent, Some(DexExecutionResult::Void));
    assert_eq!(
        program.fw().read_static_field(&DexFieldId {
            class_descriptor: RECEIVER.to_owned(),
            type_descriptor: "I".to_owned(),
            name: "code".to_owned(),
        }),
        Some(DexValue::Int(7))
    );
}

// cite: libcore Unsafe.java#getUnsafe
#[test]
fn builtin_unsafe_get_unsafe_denies_application_callers() {
    let program = DexProgram::new(Vec::new());
    let method = test_method("Lsun/misc/Unsafe;", "getUnsafe", "Lsun/misc/Unsafe;", &[]);

    let result = program.invoke_method(&method, Some(&test_invocation(Vec::new())));

    let Some(DexExecutionResult::Throw(DexValue::Object(exception))) = result else {
        panic!("getUnsafe should throw, got {result:?}");
    };
    assert_eq!(
        exception.class_descriptor.to_string(),
        "Ljava/lang/SecurityException;"
    );
}

// cite: libcore Class.java#getDeclaredFields
// cite: libcore Unsafe.java#theUnsafe
#[test]
fn builtin_class_get_declared_fields_lists_framework_static_fields() {
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/lang/Class;",
        "getDeclaredFields",
        "[Ljava/lang/reflect/Field;",
        &[],
    );
    let class = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Lsun/misc/Unsafe;"));

    let Some(DexExecutionResult::Value(array)) =
        program.invoke_method(&method, Some(&test_invocation(vec![class])))
    else {
        panic!("getDeclaredFields should return an array");
    };

    assert_eq!(
        program.array_to_vec(&array),
        Some(vec![DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/reflect/Field;:Lsun/misc/Unsafe;:theUnsafe"
        ))])
    );
}

const PRIVILEGED_ACTION_CLASS: &str = "Lwinedroid/tests/Action;";
const PRIVILEGED_FAILING_CLASS: &str = "Lwinedroid/tests/FailingAction;";

fn privileged_program() -> DexProgram {
    use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
    const OBJECT: &str = "Ljava/lang/Object;";
    let succeeding = build_dex(&TestClass {
        descriptor: PRIVILEGED_ACTION_CLASS,
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![TestMethod {
            name: "run",
            return_type: OBJECT,
            parameters: &[],
            constructor: false,
            registers: 2,
            code: vec![Op::ConstString(0, "done"), Op::ReturnObject(0)],
        }],
    });
    let failing = build_dex(&TestClass {
        descriptor: PRIVILEGED_FAILING_CLASS,
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![TestMethod {
            name: "run",
            return_type: OBJECT,
            parameters: &[],
            constructor: false,
            registers: 2,
            code: vec![
                Op::ConstString(0, "not a number"),
                Op::InvokeStatic {
                    owner: "Ljava/lang/Integer;",
                    name: "parseInt",
                    return_type: "I",
                    parameters: &["Ljava/lang/String;"],
                    registers: &[0],
                },
                Op::MoveResult(1),
                Op::ReturnObject(0),
            ],
        }],
    });
    DexProgram::new(vec![
        crate::dex::parse_dex_file("ok.dex", succeeding).expect("dex"),
        crate::dex::parse_dex_file("fail.dex", failing).expect("dex"),
    ])
}

fn do_privileged(
    program: &DexProgram,
    action_type: &str,
    class: &str,
) -> Option<DexExecutionResult> {
    let method = test_method(
        "Ljava/security/AccessController;",
        "doPrivileged",
        "Ljava/lang/Object;",
        &[action_type],
    );
    let action = program.allocate_object_descriptor(class);
    program.invoke_method(&method, Some(&test_invocation(vec![action])))
}

// cite: libcore AccessController.java#doPrivileged
#[test]
fn builtin_access_controller_do_privileged_returns_the_action_result() {
    let program = privileged_program();

    for action_type in [
        "Ljava/security/PrivilegedAction;",
        "Ljava/security/PrivilegedExceptionAction;",
    ] {
        assert_eq!(
            do_privileged(&program, action_type, PRIVILEGED_ACTION_CLASS),
            Some(DexExecutionResult::Value(DexValue::String(
                std::rc::Rc::from("done")
            )))
        );
    }
}

// cite: libcore AccessController.java#doPrivileged
// cite: libcore PrivilegedActionException.java#getException
#[test]
fn builtin_access_controller_wraps_an_exception_action_failure() {
    let program = privileged_program();

    let result = do_privileged(
        &program,
        "Ljava/security/PrivilegedExceptionAction;",
        PRIVILEGED_FAILING_CLASS,
    );

    let Some(DexExecutionResult::Throw(wrapper)) = result else {
        panic!("the failure should be thrown, got {result:?}");
    };
    assert_eq!(
        value_class_descriptor(&wrapper),
        Some("Ljava/security/PrivilegedActionException;")
    );
    let get_exception = test_method(
        "Ljava/security/PrivilegedActionException;",
        "getException",
        "Ljava/lang/Exception;",
        &[],
    );
    let Some(DexExecutionResult::Value(cause)) =
        program.invoke_method(&get_exception, Some(&test_invocation(vec![wrapper])))
    else {
        panic!("getException should return the cause");
    };
    assert_eq!(
        value_class_descriptor(&cause),
        Some("Ljava/lang/NumberFormatException;")
    );
}

// cite: libcore AccessController.java#doPrivileged
#[test]
fn builtin_access_controller_does_not_wrap_a_privileged_action_failure() {
    let program = privileged_program();

    let result = do_privileged(
        &program,
        "Ljava/security/PrivilegedAction;",
        PRIVILEGED_FAILING_CLASS,
    );

    let Some(DexExecutionResult::Throw(exception)) = result else {
        panic!("the failure should be thrown, got {result:?}");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/NumberFormatException;")
    );
}

// cite: frameworks-base FileObserver.java#ALL_EVENTS, MODIFY, MOVE_SELF
#[test]
fn builtin_file_observer_event_constants_match_inotify_masks() {
    let read = |name: &str| match crate::framework::FrameworkRegistry::global().static_field(
        "Landroid/os/FileObserver;",
        name,
        "I",
    ) {
        Some(crate::framework::StaticFieldValue::Int(value)) => Some(DexValue::Int(value)),
        _ => None,
    };

    assert_eq!(read("MODIFY"), Some(DexValue::Int(0x2)));
    assert_eq!(read("MOVE_SELF"), Some(DexValue::Int(0x800)));
    assert_eq!(read("ALL_EVENTS"), Some(DexValue::Int(0xfff)));
}

// cite: frameworks-base FileObserver.java#FileObserver, startWatching, stopWatching
#[test]
fn builtin_file_observer_constructs_and_stops_but_start_watching_is_a_missing_primitive() {
    let program = DexProgram::new(Vec::new());
    let observer = program.allocate_object_descriptor("Landroid/os/FileObserver;");
    let call = |name: &str, parameters: &[&str], arguments: Vec<DexValue>| {
        program.invoke_method(
            &test_method("Landroid/os/FileObserver;", name, "V", parameters),
            Some(&test_invocation(arguments)),
        )
    };

    assert_eq!(
        call(
            "<init>",
            &["Ljava/lang/String;", "I"],
            vec![
                observer.clone(),
                DexValue::String(std::rc::Rc::from("/data")),
                DexValue::Int(0x2)
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        call("stopWatching", &[], vec![observer.clone()]),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(call("startWatching", &[], vec![observer]), None);
}

// cite: libcore AccessController.java#doPrivileged, getContext
// cite: libcore PrivilegedActionException.java#toString, getCause
// cite: libcore BasicPermission.java#BasicPermission
// cite: libcore ReflectUtil.java#needsPackageAccessCheck, ensureMemberAccess
// cite: libcore VMRuntime.java#getTargetSdkVersion
#[test]
fn security_classes_answer_like_libcore() {
    let program = DexProgram::new(Vec::new());
    let ask = |class: &str, signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, class, signature, arguments)
    };
    let action_exception =
        program.allocate_object_descriptor("Ljava/security/PrivilegedActionException;");
    let cause = program.allocate_object_descriptor("Ljava/io/IOException;");
    let wrapper = "Ljava/security/PrivilegedActionException;";
    ask(
        wrapper,
        "<init>(Ljava/lang/Exception;)V",
        vec![action_exception.clone(), cause.clone()],
    );
    assert_eq!(
        ask(
            wrapper,
            "getCause()Ljava/lang/Throwable;",
            vec![action_exception.clone()]
        ),
        Some(DexExecutionResult::Value(cause))
    );
    assert_eq!(
        ask(
            wrapper,
            "toString()Ljava/lang/String;",
            vec![action_exception]
        ),
        string_outcome("java.security.PrivilegedActionException: java.io.IOException")
    );

    let permission = program.allocate_object_descriptor("Ljava/lang/RuntimePermission;");
    ask(
        "Ljava/lang/RuntimePermission;",
        "<init>(Ljava/lang/String;)V",
        vec![permission.clone(), string_value("modifyThread")],
    );
    assert_eq!(
        ask(
            "Ljava/security/Permission;",
            "getName()Ljava/lang/String;",
            vec![permission]
        ),
        string_outcome("")
    );

    let loader = |name: &str| {
        DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/ClassLoader;.{name}")))
    };
    let util = "Lsun/reflect/misc/ReflectUtil;";
    for (from, to, needed) in [("app", "bootstrap", 1), ("bootstrap", "app", 0)] {
        assert_eq!(
            ask(
                util,
                "needsPackageAccessCheck(Ljava/lang/ClassLoader;Ljava/lang/ClassLoader;)Z",
                vec![loader(from), loader(to)]
            ),
            Some(DexExecutionResult::Int(needed)),
            "{from} to {to}"
        );
    }
    let class = |descriptor: &str| {
        DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
    };
    let member_access = |modifiers: i32| {
        ask(
            util,
            "ensureMemberAccess(Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/Object;I)V",
            vec![
                class("Ljava/util/Locale;"),
                class("Ljava/lang/String;"),
                DexValue::Null,
                DexValue::Int(modifiers),
            ],
        )
    };
    assert_eq!(member_access(1), Some(DexExecutionResult::Void));
    let denied = member_access(2);
    assert_eq!(
        thrown_text(&program, denied),
        "java.lang.IllegalAccessException: Class java.util.Locale can not access a member of class java.lang.String with modifiers \"private\""
    );
    assert_eq!(
        ask(
            "Ldalvik/system/VMRuntime;",
            "getTargetSdkVersion()I",
            vec![DexValue::Null]
        ),
        Some(DexExecutionResult::Int(program.fw().target_sdk_version()))
    );
    let seed = ask(
        "Ljava/security/SecureRandom;",
        "getSeed(I)[B",
        vec![DexValue::Int(16)],
    );
    let Some(DexExecutionResult::Value(seed)) = seed else {
        panic!("getSeed returns bytes");
    };
    let seed = program.fw().array_to_vec(&seed).expect("array");
    assert_eq!(seed.len(), 16);
    assert!(seed
        .iter()
        .all(|byte| matches!(byte, DexValue::Int(-128..=127))));
}
