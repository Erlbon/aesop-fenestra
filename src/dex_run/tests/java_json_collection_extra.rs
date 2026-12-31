use super::super::*;
use super::helpers::*;

// cite: libcore ThreadLocal.java#initialValue, get, setInitialValue
// A plain ThreadLocal's initialValue() is null, and get() stores that result, so a later get()
// returns the same value. (A DEX subclass overriding initialValue() is covered by running
// Aerial Views, whose j$ ThreadLocalRandom relies on it; no javac here to build a fixture.)
#[test]
fn builtin_thread_local_initial_value_is_null_and_get_keeps_it() {
    let program = DexProgram::new(Vec::new());
    let initial_value = DexMethodId {
        class_descriptor: "Ljava/lang/ThreadLocal;".to_owned(),
        name: "initialValue".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/lang/ThreadLocal;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let thread_local = DexValue::Reference(std::rc::Rc::from("Ljava/lang/ThreadLocal;:lazy"));
    let invocation = test_invocation(vec![thread_local.clone()]);

    assert_eq!(
        program.invoke_method(&initial_value, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.fw().read_stored_thread_local_value(&invocation),
        Some(DexValue::Null),
        "get() stores the initial value"
    );
}

#[test]
fn builtin_thread_local_stores_value_per_instance() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/ThreadLocal;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/lang/ThreadLocal;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/lang/ThreadLocal;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let remove = DexMethodId {
        class_descriptor: "Ljava/lang/ThreadLocal;".to_owned(),
        name: "remove".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let thread_local = DexValue::Reference(std::rc::Rc::from("Ljava/lang/ThreadLocal;:formatter"));
    let get_invocation = test_invocation(vec![thread_local.clone()]);
    let value = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Object;:value"));
    let set_invocation = test_invocation(vec![thread_local.clone(), value.clone()]);

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&get_invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&set, Some(&set_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&get_invocation)),
        Some(DexExecutionResult::Value(value))
    );
    assert_eq!(
        program.invoke_method(&remove, Some(&get_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&get_invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_json_array_serializes_collection_with_boxed_numbers() {
    let program = DexProgram::new(Vec::new());
    let boxed = call_static(
        &program,
        "Ljava/lang/Integer;",
        "valueOf",
        &["I"],
        "Ljava/lang/Integer;",
        &[DexValue::Int(42)],
    );
    let mut values = strings(&["EUR", "GBP"]);
    values.push(boxed);
    let list = list_of(&program, values);
    let array = DexValue::Reference(std::rc::Rc::from("Lorg/json/JSONArray;:1"));
    let init = DexMethodId {
        class_descriptor: "Lorg/json/JSONArray;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Lorg/json/JSONArray;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&init, Some(&test_invocation(vec![array.clone(), list]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&test_invocation(vec![array]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("[\"EUR\",\"GBP\",42]")
        )))
    );
}

#[test]
fn builtin_json_object_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_json_object_put_int_stores_value_and_returns_object() {
    let program = DexProgram::new(Vec::new());
    let put_int = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLI".to_owned(),
            return_type: "Lorg/json/JSONObject;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let put_object = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Lorg/json/JSONObject;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let put_long = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLJ".to_owned(),
            return_type: "Lorg/json/JSONObject;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "J".to_owned()],
        },
    };
    let length = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_null = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "isNull".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let object = DexValue::Reference(std::rc::Rc::from("json"));
    let put_int_invocation = test_invocation(vec![
        object.clone(),
        DexValue::String(std::rc::Rc::from("elapsed")),
        DexValue::Int(7),
    ]);
    let put_object_invocation = test_invocation(vec![
        object.clone(),
        DexValue::String(std::rc::Rc::from("country")),
        DexValue::String(std::rc::Rc::from("US")),
    ]);
    let put_long_invocation = test_invocation(vec![
        object.clone(),
        DexValue::String(std::rc::Rc::from("duration")),
        DexValue::Long(42),
        DexValue::Long(42),
    ]);
    let length_invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from("json"))]);
    let present_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("json")),
        DexValue::String(std::rc::Rc::from("country")),
    ]);
    let missing_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("json")),
        DexValue::String(std::rc::Rc::from("missing")),
    ]);

    assert_eq!(
        program.invoke_method(&put_int, Some(&put_int_invocation)),
        Some(DexExecutionResult::Value(object.clone()))
    );
    assert_eq!(
        program.invoke_method(&put_object, Some(&put_object_invocation)),
        Some(DexExecutionResult::Value(object))
    );
    assert_eq!(
        program.invoke_method(&put_long, Some(&put_long_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("json")
        )))
    );
    assert_eq!(
        program.invoke_method(&length, Some(&length_invocation)),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(&is_null, Some(&present_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_null, Some(&missing_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&length_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("{\"country\":\"US\",\"duration\":42,\"elapsed\":7}")
        )))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .json_entries
            .get(&("reference:json".to_owned(), "elapsed".to_owned())),
        Some(&DexValue::Int(7))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .json_entries
            .get(&("reference:json".to_owned(), "country".to_owned())),
        Some(&DexValue::String(std::rc::Rc::from("US")))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .json_entries
            .get(&("reference:json".to_owned(), "duration".to_owned())),
        Some(&DexValue::Long(42))
    );
}

#[test]
fn builtin_json_object_to_string_serializes_nested_json_objects() {
    let program = DexProgram::new(Vec::new());
    let put_int = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLI".to_owned(),
            return_type: "Lorg/json/JSONObject;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let put_object = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Lorg/json/JSONObject;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let to_string = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let parent = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lorg/json/JSONObject;"),
    });
    let child = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Lorg/json/JSONObject;"),
    });
    let child_put_invocation = test_invocation(vec![
        child.clone(),
        DexValue::String(std::rc::Rc::from("count")),
        DexValue::Int(3),
    ]);
    let parent_put_invocation = test_invocation(vec![
        parent.clone(),
        DexValue::String(std::rc::Rc::from("child")),
        child,
    ]);
    let to_string_invocation = test_invocation(vec![parent]);

    assert_eq!(
        program.invoke_method(&put_int, Some(&child_put_invocation)),
        Some(DexExecutionResult::Value(DexValue::Object(DexObjectRef {
            id: 2,
            class_descriptor: std::rc::Rc::from("Lorg/json/JSONObject;")
        })))
    );
    assert_eq!(
        program.invoke_method(&put_object, Some(&parent_put_invocation)),
        Some(DexExecutionResult::Value(DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lorg/json/JSONObject;")
        })))
    );
    assert_eq!(
        program.invoke_method(&to_string, Some(&to_string_invocation)),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("{\"child\":{\"count\":3}}")
        )))
    );
}

#[test]
fn builtin_json_object_get_and_opt_int_long_contract() {
    // cite: libcore JSONObject.java#getInt, optInt, getLong, optLong
    let program = DexProgram::new(Vec::new());
    let obj = program.allocate_object("Lorg/json/JSONObject;".to_owned());
    let init = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let get_int = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "getInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let opt_int_default = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "optInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let get_long = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "getLong".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JL".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![
                obj.clone(),
                DexValue::String(std::rc::Rc::from(
                    "{\"channels\":1,\"sampleRate\":\"44100\",\"ts\":9000000000}"
                )),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_int,
            Some(&test_invocation(vec![
                obj.clone(),
                DexValue::String(std::rc::Rc::from("channels")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_int,
            Some(&test_invocation(vec![
                obj.clone(),
                DexValue::String(std::rc::Rc::from("sampleRate")),
            ]))
        ),
        Some(DexExecutionResult::Int(44100))
    );
    assert_eq!(
        program.invoke_method(
            &opt_int_default,
            Some(&test_invocation(vec![
                obj.clone(),
                DexValue::String(std::rc::Rc::from("missing")),
                DexValue::Int(7),
            ]))
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(
            &get_long,
            Some(&test_invocation(vec![
                obj.clone(),
                DexValue::String(std::rc::Rc::from("ts")),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(9_000_000_000)))
    );
    let Some(DexExecutionResult::Throw(ex)) = program.invoke_method(
        &get_int,
        Some(&test_invocation(vec![
            obj,
            DexValue::String(std::rc::Rc::from("missing")),
        ])),
    ) else {
        panic!("JSONObject.getInt should throw JSONException when key is absent");
    };
    assert_eq!(
        value_class_descriptor(&ex),
        Some("Lorg/json/JSONException;")
    );
}

#[test]
fn builtin_json_array_parses_string_and_reads_back_elements() {
    let program = DexProgram::new(Vec::new());
    let array = DexValue::Reference(std::rc::Rc::from("Lorg/json/JSONArray;:names"));
    let init_string = DexMethodId {
        class_descriptor: "Lorg/json/JSONArray;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let length = DexMethodId {
        class_descriptor: "Lorg/json/JSONArray;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_string = DexMethodId {
        class_descriptor: "Lorg/json/JSONArray;".to_owned(),
        name: "getString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let is_null = DexMethodId {
        class_descriptor: "Lorg/json/JSONArray;".to_owned(),
        name: "isNull".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    program.invoke_method(
        &init_string,
        Some(&test_invocation(vec![
            array.clone(),
            DexValue::String(std::rc::Rc::from(r#"["GBP","CAD","USD","EUR"]"#.to_owned())),
        ])),
    );

    assert_eq!(
        program.invoke_method(&length, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Int(4))
    );
    assert_eq!(
        program.invoke_method(
            &get_string,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("CAD")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &is_null,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &is_null,
            Some(&test_invocation(vec![array, DexValue::Int(9)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: libcore Objects.java#equals
// cite: libcore ArrayList.java#add
// cite: libcore JSONObject.java#getInt, optInt, getLong, optLong, put
// cite: libcore ByteBuffer.java#put
// cite: libcore ArrayDeque.java#addFirst
// cite: libcore LinkedList.java#addFirst
#[test]
fn objects_equals_json_numbers_deque_nulls_and_byte_buffer_overflow_contracts() {
    let program = DexProgram::new(Vec::new());

    let list_a = program.allocate_object("Ljava/util/ArrayList;".to_owned());
    let list_b = program.allocate_object("Ljava/util/ArrayList;".to_owned());
    let list_init = DexMethodId {
        class_descriptor: "Ljava/util/ArrayList;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let list_add = DexMethodId {
        class_descriptor: "Ljava/util/ArrayList;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let objects_equals = DexMethodId {
        class_descriptor: "Ljava/util/Objects;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    program.invoke_method(&list_init, Some(&test_invocation(vec![list_a.clone()])));
    program.invoke_method(&list_init, Some(&test_invocation(vec![list_b.clone()])));
    program.invoke_method(
        &list_add,
        Some(&test_invocation(vec![
            list_a.clone(),
            DexValue::String(std::rc::Rc::from("x")),
        ])),
    );
    program.invoke_method(
        &list_add,
        Some(&test_invocation(vec![
            list_b.clone(),
            DexValue::String(std::rc::Rc::from("x")),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &objects_equals,
            Some(&test_invocation(vec![list_a, list_b]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    let json = program.allocate_object("Lorg/json/JSONObject;".to_owned());
    let json_init = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let json_put_obj = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Lorg/json/JSONObject;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let json_get_int = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "getInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let json_opt_int = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "optInt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let json_to_string = DexMethodId {
        class_descriptor: "Lorg/json/JSONObject;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    program.invoke_method(
        &json_init,
        Some(&test_invocation(vec![
            json.clone(),
            DexValue::String(std::rc::Rc::from(r#"{"flag":true}"#)),
        ])),
    );
    program.invoke_method(
        &json_put_obj,
        Some(&test_invocation(vec![
            json.clone(),
            DexValue::String(std::rc::Rc::from("boxed")),
            DexValue::Reference(std::rc::Rc::from("Ljava/lang/Integer;:42")),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &json_get_int,
            Some(&test_invocation(vec![
                json.clone(),
                DexValue::String(std::rc::Rc::from("boxed")),
            ]))
        ),
        Some(DexExecutionResult::Int(42))
    );
    assert!(matches!(
        program.invoke_method(
            &json_get_int,
            Some(&test_invocation(vec![
                json.clone(),
                DexValue::String(std::rc::Rc::from("flag")),
            ]))
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert_eq!(
        program.invoke_method(
            &json_opt_int,
            Some(&test_invocation(vec![
                json.clone(),
                DexValue::Null,
                DexValue::Int(7),
            ]))
        ),
        Some(DexExecutionResult::Int(7))
    );
    let Some(DexExecutionResult::Value(DexValue::String(serialized))) =
        program.invoke_method(&json_to_string, Some(&test_invocation(vec![json])))
    else {
        panic!("JSONObject.toString should return JSON");
    };
    assert!(serialized.contains("\"flag\":true"));
    assert!(serialized.contains("\"boxed\":42"));

    let array_deque = construct(&program, "Ljava/util/ArrayDeque;", &[], &[]);
    let linked_list = construct(&program, "Ljava/util/LinkedList;", &[], &[]);
    let deque_add_first = DexMethodId {
        class_descriptor: "Ljava/util/Deque;".to_owned(),
        name: "addFirst".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    assert!(matches!(
        program.invoke_method(
            &deque_add_first,
            Some(&test_invocation(vec![array_deque, DexValue::Null]))
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert_eq!(
        program.invoke_method(
            &deque_add_first,
            Some(&test_invocation(vec![linked_list, DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );

    let alloc_buf = DexMethodId {
        class_descriptor: "Ljava/nio/ByteBuffer;".to_owned(),
        name: "allocate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/nio/ByteBuffer;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let put_buf = DexMethodId {
        class_descriptor: "Ljava/nio/ByteBuffer;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/nio/ByteBuffer;".to_owned(),
            parameters: vec!["Ljava/nio/ByteBuffer;".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(dst_buf)) =
        program.invoke_method(&alloc_buf, Some(&test_invocation(vec![DexValue::Int(2)])))
    else {
        panic!("ByteBuffer.allocate should return a buffer");
    };
    let Some(DexExecutionResult::Value(src_buf)) =
        program.invoke_method(&alloc_buf, Some(&test_invocation(vec![DexValue::Int(4)])))
    else {
        panic!("ByteBuffer.allocate should return a buffer");
    };
    assert!(matches!(
        program.invoke_method(
            &put_buf,
            Some(&test_invocation(vec![dst_buf.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert!(matches!(
        program.invoke_method(&put_buf, Some(&test_invocation(vec![dst_buf, src_buf]))),
        Some(DexExecutionResult::Throw(_))
    ));
}

#[test]
fn json_decimals_are_doubles() {
    const JSON: &str = "Lorg/json/JSONObject;";
    let program = DexProgram::new(Vec::new());
    let json = construct(
        &program,
        JSON,
        &[STRING],
        &[string_value(
            r#"{"lat":59.913891,"count":3,"text":"2.5","flag":true,"main":{"temp":-4.5}}"#,
        )],
    );
    let bits = |number: f64| DexValue::Long(number.to_bits() as i64);
    let opt = |name: &str, fallback: f64| {
        call(
            &program,
            &json,
            "optDouble",
            &[STRING, "D"],
            "D",
            &[string_value(name), bits(fallback)],
        )
    };
    assert_eq!(opt("lat", 0.0), bits(59.913891));
    assert_eq!(opt("count", 0.0), bits(3.0));
    assert_eq!(opt("text", 0.0), bits(2.5));
    assert_eq!(opt("flag", 7.5), bits(7.5));
    assert_eq!(opt("absent", 7.5), bits(7.5));
    assert_eq!(
        call(
            &program,
            &json,
            "optString",
            &[STRING],
            STRING,
            &[string_value("lat")]
        ),
        string_value("59.913891")
    );
    assert!(text(&program, &json).contains(r#""lat":59.913891"#));
    let main = call(
        &program,
        &json,
        "getJSONObject",
        &[STRING],
        JSON,
        &[string_value("main")],
    );
    assert_eq!(text(&program, &main), r#"{"temp":-4.5}"#);
}
