use super::super::*;
use super::helpers::*;

#[test]
fn java_collection_interface_pre_dispatch_includes_set() {
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "iterator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Iterator;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert!(java_collection_interface_method(&method));
}

#[test]
fn java_collection_interface_pre_dispatch_includes_iterator() {
    let method = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "hasNext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert!(java_collection_interface_method(&method));
}

#[test]
fn builtin_set_remove_removes_matching_value() {
    let program = DexProgram::new(Vec::new());
    let remove = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "remove".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let set = program.allocate_object("Ljava/util/HashSet;".to_owned());
    let keep = DexValue::String(std::rc::Rc::from("keep"));
    let remove_value = DexValue::String(std::rc::Rc::from("remove"));
    program
        .runtime
        .framework
        .collections
        .borrow_mut()
        .list_entries
        .insert(
            map_identity_key(&set),
            vec![keep.clone(), remove_value.clone()],
        );

    assert_eq!(
        program.invoke_builtin_method(
            &remove,
            Some(&test_invocation(vec![set.clone(), remove_value]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&set)),
        Some(&vec![keep])
    );
    assert_eq!(
        program.invoke_builtin_method(
            &remove,
            Some(&test_invocation(vec![
                set,
                DexValue::String(std::rc::Rc::from("missing")),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_set_add_returns_false_for_existing_value() {
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = program.allocate_object("Ljava/util/LinkedHashSet;".to_owned());
    let value = DexValue::Reference(std::rc::Rc::from("value"));

    assert_eq!(
        program.invoke_builtin_method(
            &add,
            Some(&test_invocation(vec![set.clone(), value.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &add,
            Some(&test_invocation(vec![set.clone(), value.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![set.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&set)),
        Some(&vec![value])
    );
}

#[test]
fn java_set_membership_uses_object_equals() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", always_equal_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let add = DexMethodId {
        class_descriptor: "Ljava/util/HashSet;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let contains = DexMethodId {
        class_descriptor: "Ljava/util/HashSet;".to_owned(),
        name: "contains".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let remove = DexMethodId {
        class_descriptor: "Ljava/util/HashSet;".to_owned(),
        name: "remove".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let set = program.allocate_object("Ljava/util/HashSet;".to_owned());
    let first = program.allocate_object("Lcom/example/Equal;".to_owned());
    let second = program.allocate_object("Lcom/example/Equal;".to_owned());

    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &add,
                &test_invocation(vec![set.clone(), first.clone()]),
                0,
            )
            .expect("Set.add should run"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &add,
                &test_invocation(vec![set.clone(), second.clone()]),
                0,
            )
            .expect("Set.add should run"),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &contains,
                &test_invocation(vec![set.clone(), second.clone()]),
                0,
            )
            .expect("Set.contains should run"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &remove,
                &test_invocation(vec![set.clone(), second]),
                0,
            )
            .expect("Set.remove should run"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&set)),
        Some(&Vec::new())
    );
}

#[test]
fn java_hash_map_keys_use_object_equals() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", always_equal_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let put = DexMethodId {
        class_descriptor: "Ljava/util/HashMap;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/HashMap;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let contains_key = DexMethodId {
        class_descriptor: "Ljava/util/HashMap;".to_owned(),
        name: "containsKey".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let remove = DexMethodId {
        class_descriptor: "Ljava/util/HashMap;".to_owned(),
        name: "remove".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let map = program.allocate_object("Ljava/util/HashMap;".to_owned());
    let first = program.allocate_object("Lcom/example/Equal;".to_owned());
    let second = program.allocate_object("Lcom/example/Equal;".to_owned());

    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &put,
                &test_invocation(vec![
                    map.clone(),
                    first.clone(),
                    DexValue::String(std::rc::Rc::from("value")),
                ]),
                0,
            )
            .expect("HashMap.put should run"),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &contains_key,
                &test_invocation(vec![map.clone(), second.clone()]),
                0,
            )
            .expect("HashMap.containsKey should run"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &get,
                &test_invocation(vec![map.clone(), second.clone()]),
                0,
            )
            .expect("HashMap.get should run"),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("value")
        )))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &put,
                &test_invocation(vec![
                    map.clone(),
                    second.clone(),
                    DexValue::String(std::rc::Rc::from("updated")),
                ]),
                0,
            )
            .expect("HashMap.put should run"),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("value")
        )))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &remove,
                &test_invocation(vec![map.clone(), second]),
                0,
            )
            .expect("HashMap.remove should run"),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("updated")
        )))
    );
    assert!(program
        .runtime
        .framework
        .collections
        .borrow()
        .map_entries
        .get_value(&map)
        .is_none_or(|entries| entries.is_empty()));
}

#[test]
fn java_hash_map_equals_uses_object_equals_for_keys() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", always_equal_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let put = DexMethodId {
        class_descriptor: "Ljava/util/HashMap;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let left = program.allocate_object("Ljava/util/HashMap;".to_owned());
    let right = program.allocate_object("Ljava/util/HashMap;".to_owned());
    let first_key = program.allocate_object("Lcom/example/Equal;".to_owned());
    let second_key = program.allocate_object("Lcom/example/Equal;".to_owned());
    let value = DexValue::String(std::rc::Rc::from("value"));

    program
        .fw()
        .invoke_java_collection_equality_method(
            &put,
            &test_invocation(vec![left.clone(), first_key, value.clone()]),
            0,
        )
        .expect("left HashMap.put should run");
    program
        .fw()
        .invoke_java_collection_equality_method(
            &put,
            &test_invocation(vec![right.clone(), second_key, value]),
            0,
        )
        .expect("right HashMap.put should run");

    assert_eq!(
        program
            .fw()
            .runtime_object_equals(&test_invocation(vec![left, right]), 0)
            .expect("HashMap.equals should run"),
        1
    );
}

#[test]
fn java_identity_hash_map_keeps_identity_key_semantics() {
    let program = DexProgram::new(Vec::new());
    let get = DexMethodId {
        class_descriptor: "Ljava/util/Map;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let map = program.allocate_object("Ljava/util/IdentityHashMap;".to_owned());
    let key = DexValue::Reference(std::rc::Rc::from("key"));

    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &get,
                &test_invocation(vec![map.clone(), key]),
                0,
            )
            .expect("IdentityHashMap should be checked"),
        None
    );
}

#[test]
fn java_identity_hash_map_equals_keeps_identity_key_semantics() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", always_equal_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let put = DexMethodId {
        class_descriptor: "Ljava/util/IdentityHashMap;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let left = program.allocate_object("Ljava/util/IdentityHashMap;".to_owned());
    let right = program.allocate_object("Ljava/util/IdentityHashMap;".to_owned());
    let first_key = program.allocate_object("Lcom/example/Equal;".to_owned());
    let second_key = program.allocate_object("Lcom/example/Equal;".to_owned());
    let value = DexValue::String(std::rc::Rc::from("value"));

    assert_eq!(
        program.invoke_builtin_method(
            &put,
            Some(&test_invocation(vec![
                left.clone(),
                first_key,
                value.clone()
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &put,
            Some(&test_invocation(vec![right.clone(), second_key, value]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program
            .fw()
            .runtime_object_equals(&test_invocation(vec![left, right]), 0)
            .expect("IdentityHashMap.equals should run"),
        0
    );
}

fn always_equal_class_dex() -> Vec<u8> {
    const DEX_HEADER_SIZE: usize = 0x70;
    const DEX_HEADER_SIZE_U32: u32 = 0x70;
    const DEX_ENDIAN_CONSTANT: u32 = 0x1234_5678;
    const STRING_ID_SIZE: usize = 4;
    const TYPE_ID_SIZE: usize = 4;
    const PROTO_ID_SIZE: usize = 12;
    const METHOD_ID_SIZE: usize = 8;
    const CLASS_DEF_SIZE: usize = 32;

    let string_ids_off = DEX_HEADER_SIZE;
    let type_ids_off = string_ids_off + STRING_ID_SIZE * 5;
    let proto_ids_off = type_ids_off + TYPE_ID_SIZE * 3;
    let method_ids_off = proto_ids_off + PROTO_ID_SIZE;
    let class_defs_off = method_ids_off + METHOD_ID_SIZE;
    let data_off = class_defs_off + CLASS_DEF_SIZE;
    let mut data = vec![0; data_off];
    let strings = [
        "Lcom/example/Equal;",
        "Ljava/lang/Object;",
        "Z",
        "equals",
        "ZL",
    ];

    let parameters_off = data.len() as u32;
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());

    let mut string_offsets = Vec::new();
    for value in strings {
        string_offsets.push(data.len() as u32);
        write_test_uleb128(&mut data, value.len() as u32);
        data.extend_from_slice(value.as_bytes());
        data.push(0);
    }

    let class_data_off = data.len() as u32;
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 1);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, JAVA_ACC_PUBLIC);
    let code_off_index = data.len();
    data.extend_from_slice(&[0, 0]);

    while data.len() % 4 != 0 {
        data.push(0);
    }
    let code_off = data.len() as u32;
    assert!((0x80..0x4000).contains(&code_off));
    data[code_off_index] = ((code_off & 0x7f) as u8) | 0x80;
    data[code_off_index + 1] = (code_off >> 7) as u8;

    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&0x1012u16.to_le_bytes());
    data.extend_from_slice(&0x000fu16.to_le_bytes());

    let file_size = data.len() as u32;
    data[0..8].copy_from_slice(b"dex\n035\0");
    write_test_u32(&mut data, 32, file_size);
    write_test_u32(&mut data, 36, DEX_HEADER_SIZE_U32);
    write_test_u32(&mut data, 40, DEX_ENDIAN_CONSTANT);
    write_test_u32(&mut data, 56, 5);
    write_test_u32(&mut data, 60, string_ids_off as u32);
    write_test_u32(&mut data, 64, 3);
    write_test_u32(&mut data, 68, type_ids_off as u32);
    write_test_u32(&mut data, 72, 1);
    write_test_u32(&mut data, 76, proto_ids_off as u32);
    write_test_u32(&mut data, 88, 1);
    write_test_u32(&mut data, 92, method_ids_off as u32);
    write_test_u32(&mut data, 96, 1);
    write_test_u32(&mut data, 100, class_defs_off as u32);
    write_test_u32(&mut data, 104, file_size - data_off as u32);
    write_test_u32(&mut data, 108, data_off as u32);

    for (index, offset) in string_offsets.iter().enumerate() {
        write_test_u32(&mut data, string_ids_off + index * STRING_ID_SIZE, *offset);
    }

    write_test_u32(&mut data, type_ids_off, 0);
    write_test_u32(&mut data, type_ids_off + TYPE_ID_SIZE, 1);
    write_test_u32(&mut data, type_ids_off + TYPE_ID_SIZE * 2, 2);

    write_test_u32(&mut data, proto_ids_off, 4);
    write_test_u32(&mut data, proto_ids_off + 4, 2);
    write_test_u32(&mut data, proto_ids_off + 8, parameters_off);

    write_test_u16(&mut data, method_ids_off, 0);
    write_test_u16(&mut data, method_ids_off + 2, 0);
    write_test_u32(&mut data, method_ids_off + 4, 3);

    write_test_u32(&mut data, class_defs_off, 0);
    write_test_u32(
        &mut data,
        class_defs_off + 4,
        JAVA_ACC_PUBLIC | JAVA_ACC_FINAL,
    );
    write_test_u32(&mut data, class_defs_off + 8, 1);
    write_test_u32(&mut data, class_defs_off + 16, u32::MAX);
    write_test_u32(&mut data, class_defs_off + 24, class_data_off);

    data
}

#[test]
fn builtin_hash_set_capacity_constructor_initializes_empty_set() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/HashSet;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/HashSet;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = program.allocate_object("Ljava/util/HashSet;".to_owned());

    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![set.clone(), DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![set.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&set)),
        Some(&Vec::new())
    );
    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![set, DexValue::Int(-1)]))
        ),
        None
    );
}

#[test]
fn builtin_collections_singleton_set_stores_one_value() {
    let program = DexProgram::new(Vec::new());
    let singleton_set = DexMethodId {
        class_descriptor: "Ljava/util/Collections;".to_owned(),
        name: "singleton".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/Set;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let set_size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_iterator = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "iterator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Iterator;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_contains = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "contains".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let has_next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "hasNext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "next".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let value = DexValue::Reference(std::rc::Rc::from("fragment"));
    let result =
        program.invoke_builtin_method(&singleton_set, Some(&test_invocation(vec![value.clone()])));
    let Some(DexExecutionResult::Value(set)) = result else {
        panic!("singleton did not return a set reference");
    };

    assert_eq!(
        program.invoke_builtin_method(&set_size, Some(&test_invocation(vec![set.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &set_contains,
            Some(&test_invocation(vec![set.clone(), value.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    let Some(DexExecutionResult::Value(iterator)) =
        program.invoke_builtin_method(&set_iterator, Some(&test_invocation(vec![set])))
    else {
        panic!("singleton set did not return an iterator");
    };
    let iterator_invocation = test_invocation(vec![iterator]);

    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Value(value))
    );
}

#[test]
fn builtin_collections_new_set_from_map_returns_empty_set() {
    let program = DexProgram::new(Vec::new());
    let new_set_from_map = DexMethodId {
        class_descriptor: "Ljava/util/Collections;".to_owned(),
        name: "newSetFromMap".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/Set;".to_owned(),
            parameters: vec!["Ljava/util/Map;".to_owned()],
        },
    };
    let set_size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let backing_map = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/util/IdentityHashMap;"),
    });
    let result =
        program.invoke_builtin_method(&new_set_from_map, Some(&test_invocation(vec![backing_map])));
    let Some(DexExecutionResult::Value(set)) = result else {
        panic!("newSetFromMap did not return a set reference");
    };

    assert_eq!(
        program.invoke_builtin_method(&set_size, Some(&test_invocation(vec![set]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn runtime_object_equals_compares_managed_set_entries() {
    let program = DexProgram::new(Vec::new());
    let left = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/util/LinkedHashSet;"),
    });
    let right = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Ljava/util/LinkedHashSet;"),
    });

    assert_eq!(
        program
            .fw()
            .runtime_object_equals(&test_invocation(vec![left.clone(), right.clone()]), 0)
            .expect("empty set equality should run"),
        1
    );

    program
        .runtime
        .framework
        .collections
        .borrow_mut()
        .list_entries
        .insert(
            map_identity_key(&left),
            vec![DexValue::String(std::rc::Rc::from("index"))],
        );

    assert_eq!(
        program
            .fw()
            .runtime_object_equals(&test_invocation(vec![left.clone(), right.clone()]), 0)
            .expect("set equality should run"),
        0
    );

    program
        .runtime
        .framework
        .collections
        .borrow_mut()
        .list_entries
        .insert(
            map_identity_key(&right),
            vec![DexValue::String(std::rc::Rc::from("index"))],
        );

    assert_eq!(
        program
            .fw()
            .runtime_object_equals(&test_invocation(vec![left, right]), 0)
            .expect("set equality should run"),
        1
    );
}

#[test]
fn builtin_linked_hash_set_constructor_initializes_empty_storage() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/LinkedHashSet;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = program.allocate_object("Ljava/util/LinkedHashSet;".to_owned());

    assert_eq!(
        program.invoke_builtin_method(&constructor, Some(&test_invocation(vec![set.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&set)),
        Some(&Vec::new())
    );
}

#[test]
fn java_linked_hash_set_collection_constructor_copies_values() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", always_equal_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/LinkedHashSet;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let iterator_method = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "iterator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Iterator;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "hasNext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "next".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let source = program.allocate_object("Ljava/util/ArrayList;".to_owned());
    let target = program.allocate_object("Ljava/util/LinkedHashSet;".to_owned());
    let first = program.allocate_object("Lcom/example/Equal;".to_owned());
    let duplicate = program.allocate_object("Lcom/example/Equal;".to_owned());
    let second = DexValue::String(std::rc::Rc::from("second"));

    program
        .runtime
        .framework
        .collections
        .borrow_mut()
        .list_entries
        .insert(
            map_identity_key(&source),
            vec![first.clone(), duplicate, second.clone()],
        );

    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &constructor,
                &test_invocation(vec![target.clone(), source]),
                0,
            )
            .expect("LinkedHashSet(Collection) should run"),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![target.clone()]))),
        Some(DexExecutionResult::Int(2))
    );

    let Some(DexExecutionResult::Value(iterator)) =
        program.invoke_builtin_method(&iterator_method, Some(&test_invocation(vec![target])))
    else {
        panic!("LinkedHashSet(Collection) did not return an iterator");
    };
    let iterator_invocation = test_invocation(vec![iterator]);

    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Value(first))
    );
    assert_eq!(
        program.invoke_builtin_method(&next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Value(second))
    );
    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_collection_add_feeds_set_iteration() {
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let abstract_collection_add = DexMethodId {
        class_descriptor: "Ljava/util/AbstractCollection;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let copy_on_write_add = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/CopyOnWriteArraySet;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let iterator_method = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "iterator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Iterator;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let copy_on_write_iterator_method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/CopyOnWriteArraySet;".to_owned(),
        name: "iterator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Iterator;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "hasNext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "next".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexValue::Reference(std::rc::Rc::from("set"));
    let value = DexValue::String(std::rc::Rc::from("worker"));
    let add_invocation = test_invocation(vec![set.clone(), value.clone()]);
    let set_invocation = test_invocation(vec![set]);
    let abstract_set = DexValue::Reference(std::rc::Rc::from("abstract-set"));
    let abstract_value = DexValue::String(std::rc::Rc::from("abstract-worker"));
    let abstract_add_invocation =
        test_invocation(vec![abstract_set.clone(), abstract_value.clone()]);
    let abstract_set_invocation = test_invocation(vec![abstract_set]);
    let iterator = DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Iterator;:iterator:5000000000000000000",
    ));
    let iterator_invocation = test_invocation(vec![iterator.clone()]);
    let copy_on_write_set = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/CopyOnWriteArraySet;"),
    });
    let copy_on_write_value = DexValue::String(std::rc::Rc::from("callback"));
    let copy_on_write_add_invocation =
        test_invocation(vec![copy_on_write_set.clone(), copy_on_write_value.clone()]);
    let copy_on_write_set_invocation = test_invocation(vec![copy_on_write_set.clone()]);
    let copy_on_write_iterator = DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Iterator;:iterator:5000000000000000001",
    ));
    let copy_on_write_iterator_invocation = test_invocation(vec![copy_on_write_iterator.clone()]);

    assert_eq!(
        program.invoke_builtin_method(&add, Some(&add_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&set_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&iterator_method, Some(&set_invocation)),
        Some(DexExecutionResult::Value(iterator.clone()))
    );
    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Value(value))
    );
    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&iterator_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_builtin_method(&abstract_collection_add, Some(&abstract_add_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&abstract_set_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&copy_on_write_add, Some(&copy_on_write_add_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&copy_on_write_set_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &copy_on_write_iterator_method,
            Some(&copy_on_write_set_invocation)
        ),
        Some(DexExecutionResult::Value(copy_on_write_iterator.clone()))
    );
    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&copy_on_write_iterator_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&next, Some(&copy_on_write_iterator_invocation)),
        Some(DexExecutionResult::Value(copy_on_write_value))
    );
}

#[test]
fn builtin_tree_set_constructor_stores_comparator_and_feeds_set_iteration() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/util/Comparator;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let iterator_method = DexMethodId {
        class_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "iterator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Iterator;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let first = DexMethodId {
        class_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "first".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "hasNext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let next = DexMethodId {
        class_descriptor: "Ljava/util/Iterator;".to_owned(),
        name: "next".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let tree_set = DexValue::Object(DexObjectRef {
        id: 100,
        class_descriptor: std::rc::Rc::from("Ljava/util/TreeSet;"),
    });
    let comparator = DexValue::Object(DexObjectRef {
        id: 101,
        class_descriptor: std::rc::Rc::from("Lcom/example/Comparator;"),
    });
    let value = DexValue::String(std::rc::Rc::from("node"));
    let iterator = DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/Iterator;:iterator:5000000000000000000",
    ));

    assert_eq!(
        program.invoke_builtin_method(
            &constructor,
            Some(&test_invocation(vec![tree_set.clone(), comparator.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .tree_set_comparators
            .get(&map_identity_key(&tree_set)),
        Some(&comparator)
    );
    assert_eq!(
        program
            .fw()
            .tree_set_add_value(&test_invocation(vec![tree_set.clone(), value.clone()]), 0)
            .expect("TreeSet add should accept first value with a comparator"),
        1
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![tree_set.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&first, Some(&test_invocation(vec![tree_set.clone()]))),
        Some(DexExecutionResult::Value(value.clone()))
    );
    assert_eq!(
        program.invoke_builtin_method(&iterator_method, Some(&test_invocation(vec![tree_set]))),
        Some(DexExecutionResult::Value(iterator.clone()))
    );
    assert_eq!(
        program.invoke_builtin_method(&has_next, Some(&test_invocation(vec![iterator.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&next, Some(&test_invocation(vec![iterator]))),
        Some(DexExecutionResult::Value(value))
    );
}

#[test]
fn tree_set_add_without_comparator_reports_missing_natural_ordering() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let add = DexMethodId {
        class_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let tree_set = DexValue::Object(DexObjectRef {
        id: 102,
        class_descriptor: std::rc::Rc::from("Ljava/util/TreeSet;"),
    });

    assert_eq!(
        program.invoke_builtin_method(&constructor, Some(&test_invocation(vec![tree_set.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method(
            &add,
            Some(&test_invocation(vec![
                tree_set.clone(),
                DexValue::String(std::rc::Rc::from("node")),
            ])),
        ),
        None
    );
    assert!(program
        .fw()
        .tree_set_add_value(
            &test_invocation(vec![tree_set, DexValue::String(std::rc::Rc::from("node"))]),
            0,
        )
        .is_err());
}

#[test]
fn builtin_collection_remove_all_removes_matching_values() {
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let singleton = DexMethodId {
        class_descriptor: "Ljava/util/Collections;".to_owned(),
        name: "singleton".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/Set;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let remove_all = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "removeAll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let add_all = DexMethodId {
        class_descriptor: "Ljava/util/ArrayList;".to_owned(),
        name: "addAll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let collection = DexValue::Reference(std::rc::Rc::from("collection"));
    let target = DexValue::Reference(std::rc::Rc::from("target"));
    let kept = DexValue::Reference(std::rc::Rc::from("kept"));
    let removed = DexValue::Reference(std::rc::Rc::from("removed"));

    assert_eq!(
        program
            .invoke_builtin_method(&add, Some(&test_invocation(vec![collection.clone(), kept])),),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &add,
            Some(&test_invocation(vec![collection.clone(), removed.clone()])),
        ),
        Some(DexExecutionResult::Int(1))
    );

    let Some(DexExecutionResult::Value(removed_collection)) =
        program.invoke_builtin_method(&singleton, Some(&test_invocation(vec![removed])))
    else {
        panic!("singleton did not return a set reference");
    };

    assert_eq!(
        program.invoke_builtin_method(
            &remove_all,
            Some(&test_invocation(vec![
                collection.clone(),
                removed_collection
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![collection.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &add_all,
                &test_invocation(vec![target.clone(), collection]),
                0,
            )
            .expect("ArrayList.addAll should run"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![target]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_set_add_stores_value_for_later_size() {
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexValue::Reference(std::rc::Rc::from("set"));
    let value = DexValue::String(std::rc::Rc::from("tag"));
    let add_invocation = test_invocation(vec![set.clone(), value]);
    let size_invocation = test_invocation(vec![set]);

    assert_eq!(
        program.invoke_builtin_method(&add, Some(&add_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&size_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_set_add_all_adds_projected_collection_values_once() {
    let program = DexProgram::new(Vec::new());
    let singleton = DexMethodId {
        class_descriptor: "Ljava/util/Collections;".to_owned(),
        name: "singleton".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/Set;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let add_all = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "addAll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Set;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let target = program.allocate_object("Ljava/util/LinkedHashSet;".to_owned());
    let value = DexValue::String(std::rc::Rc::from("route"));
    let Some(DexExecutionResult::Value(source)) =
        program.invoke_builtin_method(&singleton, Some(&test_invocation(vec![value])))
    else {
        panic!("singleton did not return a set reference");
    };

    assert_eq!(
        program.invoke_builtin_method(
            &add_all,
            Some(&test_invocation(vec![target.clone(), source.clone()])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &add_all,
            Some(&test_invocation(vec![target.clone(), source])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![target]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_appcompat_array_set_add_stores_value_for_later_size() {
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ls/e;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ls/e;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexValue::Reference(std::rc::Rc::from("Ls/e;.bootstrap"));
    let value = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lg/F;"),
    });
    let add_invocation = test_invocation(vec![set.clone(), value]);
    let size_invocation = test_invocation(vec![set]);

    assert_eq!(
        program.invoke_builtin_method(&add, Some(&add_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&size_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_collection_is_empty_reads_collection_storage() {
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let is_empty = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "isEmpty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let abstract_remove = DexMethodId {
        class_descriptor: "Ljava/util/AbstractCollection;".to_owned(),
        name: "remove".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let collection = DexValue::Reference(std::rc::Rc::from("collection"));
    let collection_invocation = test_invocation(vec![collection.clone()]);
    let value = DexValue::String(std::rc::Rc::from("content-uri"));
    let add_invocation = test_invocation(vec![collection.clone(), value.clone()]);

    assert_eq!(
        program.invoke_builtin_method(&is_empty, Some(&collection_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&add, Some(&add_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&is_empty, Some(&collection_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&collection_invocation)),
        Some(DexExecutionResult::Int(1))
    );

    let abstract_is_empty = DexMethodId {
        class_descriptor: "Ljava/util/AbstractCollection;".to_owned(),
        name: "isEmpty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let abstract_size = DexMethodId {
        class_descriptor: "Ljava/util/AbstractCollection;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_builtin_method(&abstract_is_empty, Some(&collection_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_builtin_method(&abstract_size, Some(&collection_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &abstract_remove,
            Some(&test_invocation(vec![collection.clone(), value])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&abstract_is_empty, Some(&collection_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn java_abstract_collection_add_all_copies_values() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/AbstractCollection;".to_owned(),
        name: "addAll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let target = DexValue::Reference(std::rc::Rc::from("target"));
    let source = DexValue::Reference(std::rc::Rc::from("source"));
    let first = DexValue::String(std::rc::Rc::from("first"));
    let second = DexValue::String(std::rc::Rc::from("second"));

    program
        .runtime
        .framework
        .collections
        .borrow_mut()
        .list_entries
        .insert(
            map_identity_key(&source),
            vec![first.clone(), second.clone()],
        );

    assert_eq!(
        program
            .fw()
            .invoke_java_collection_equality_method(
                &method,
                &test_invocation(vec![target.clone(), source]),
                0,
            )
            .expect("AbstractCollection.addAll should run"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .list_entries
            .get(&map_identity_key(&target)),
        Some(&vec![first, second])
    );
}

#[test]
fn builtin_collection_retain_all_keeps_only_matching_values() {
    // cite: libcore AbstractCollection.java#retainAll
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let singleton = DexMethodId {
        class_descriptor: "Ljava/util/Collections;".to_owned(),
        name: "singleton".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/Set;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let retain_all = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "retainAll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/util/Collection;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let collection = DexValue::Reference(std::rc::Rc::from("retain-collection"));
    let kept = DexValue::Reference(std::rc::Rc::from("kept"));
    let removed = DexValue::Reference(std::rc::Rc::from("removed"));

    assert_eq!(
        program.invoke_builtin_method(
            &add,
            Some(&test_invocation(vec![collection.clone(), kept.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &add,
            Some(&test_invocation(vec![collection.clone(), removed]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    let Some(DexExecutionResult::Value(retained_set)) =
        program.invoke_builtin_method(&singleton, Some(&test_invocation(vec![kept])))
    else {
        panic!("Collections.singleton should return a set");
    };

    assert_eq!(
        program.invoke_builtin_method(
            &retain_all,
            Some(&test_invocation(vec![collection.clone(), retained_set]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![collection]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_list_last_index_of_finds_the_final_occurrence() {
    // cite: libcore AbstractList.java#lastIndexOf
    let program = DexProgram::new(Vec::new());
    let add = DexMethodId {
        class_descriptor: "Ljava/util/Collection;".to_owned(),
        name: "add".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let last_index_of = DexMethodId {
        class_descriptor: "Ljava/util/List;".to_owned(),
        name: "lastIndexOf".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let list = DexValue::Reference(std::rc::Rc::from("last-index-of-list"));
    let target = DexValue::String(std::rc::Rc::from("dup"));
    let other = DexValue::String(std::rc::Rc::from("other"));

    for value in [target.clone(), other, target.clone()] {
        assert_eq!(
            program.invoke_builtin_method(&add, Some(&test_invocation(vec![list.clone(), value]))),
            Some(DexExecutionResult::Int(1))
        );
    }

    assert_eq!(
        program.invoke_builtin_method(&last_index_of, Some(&test_invocation(vec![list, target]))),
        Some(DexExecutionResult::Int(2))
    );
}

// cite: libcore Arrays.java#stream
// cite: libcore AbstractPipeline.java#MSG_STREAM_LINKED
#[test]
fn libcore_arrays_stream_supports_to_array_count_and_rejects_reuse() {
    let program = DexProgram::new(Vec::new());
    let source = program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        vec![
            DexValue::String(std::rc::Rc::from("a")),
            DexValue::String(std::rc::Rc::from("b")),
            DexValue::String(std::rc::Rc::from("c")),
        ],
    );
    let arrays_stream = DexMethodId {
        class_descriptor: "Ljava/util/Arrays;".to_owned(),
        name: "stream".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/stream/Stream;".to_owned(),
            parameters: vec!["[Ljava/lang/Object;".to_owned()],
        },
    };
    let arrays_stream_range = DexMethodId {
        class_descriptor: "Ljava/util/Arrays;".to_owned(),
        name: "stream".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLII".to_owned(),
            return_type: "Ljava/util/stream/Stream;".to_owned(),
            parameters: vec![
                "[Ljava/lang/Object;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let stream_to_array = DexMethodId {
        class_descriptor: "Ljava/util/stream/Stream;".to_owned(),
        name: "toArray".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "[Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let stream_count = DexMethodId {
        class_descriptor: "Ljava/util/stream/Stream;".to_owned(),
        name: "count".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(stream)) =
        program.invoke_builtin_method(&arrays_stream, Some(&test_invocation(vec![source.clone()])))
    else {
        panic!("Arrays.stream should return a Stream");
    };
    let Some(DexExecutionResult::Value(out_arr)) = program.invoke_builtin_method(
        &stream_to_array,
        Some(&test_invocation(vec![stream.clone()])),
    ) else {
        panic!("Stream.toArray should return an array");
    };
    assert_eq!(
        program.fw().array_to_vec(&out_arr),
        Some(vec![
            DexValue::String(std::rc::Rc::from("a")),
            DexValue::String(std::rc::Rc::from("b")),
            DexValue::String(std::rc::Rc::from("c")),
        ])
    );
    let reuse = program.invoke_builtin_method(&stream_count, Some(&test_invocation(vec![stream])));
    assert!(matches!(
        reuse,
        Some(DexExecutionResult::Throw(DexValue::Object(ref obj)))
            if obj.class_descriptor.as_ref() == "Ljava/lang/IllegalStateException;"
    ));

    let Some(DexExecutionResult::Value(slice_stream)) = program.invoke_builtin_method(
        &arrays_stream_range,
        Some(&test_invocation(vec![
            source,
            DexValue::Int(1),
            DexValue::Int(3),
        ])),
    ) else {
        panic!("Arrays.stream(T[], int, int) should return a Stream");
    };
    assert_eq!(
        program.invoke_builtin_method(&stream_count, Some(&test_invocation(vec![slice_stream]))),
        Some(DexExecutionResult::Value(DexValue::Long(2)))
    );

    let null_stream =
        program.invoke_builtin_method(&arrays_stream, Some(&test_invocation(vec![DexValue::Null])));
    assert!(matches!(
        null_stream,
        Some(DexExecutionResult::Throw(DexValue::Object(ref obj)))
            if obj.class_descriptor.as_ref() == "Ljava/lang/NullPointerException;"
    ));

    let bad_source = program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        vec![DexValue::String(std::rc::Rc::from("x"))],
    );
    let oob_stream = program.invoke_builtin_method(
        &arrays_stream_range,
        Some(&test_invocation(vec![
            bad_source.clone(),
            DexValue::Int(-1),
            DexValue::Int(1),
        ])),
    );
    assert!(matches!(
        oob_stream,
        Some(DexExecutionResult::Throw(DexValue::Object(ref obj)))
            if obj.class_descriptor.as_ref() == "Ljava/lang/ArrayIndexOutOfBoundsException;"
    ));

    let stream_map = DexMethodId {
        class_descriptor: "Ljava/util/stream/Stream;".to_owned(),
        name: "map".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/stream/Stream;".to_owned(),
            parameters: vec!["Ljava/util/function/Function;".to_owned()],
        },
    };
    let stream_filter = DexMethodId {
        class_descriptor: "Ljava/util/stream/Stream;".to_owned(),
        name: "filter".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/stream/Stream;".to_owned(),
            parameters: vec!["Ljava/util/function/Predicate;".to_owned()],
        },
    };
    let stream_to_typed = DexMethodId {
        class_descriptor: "Ljava/util/stream/Stream;".to_owned(),
        name: "toArray".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "[Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/util/function/IntFunction;".to_owned()],
        },
    };
    for bad_method in [&stream_map, &stream_filter, &stream_to_typed] {
        let Some(DexExecutionResult::Value(fresh)) = program.invoke_builtin_method(
            &arrays_stream,
            Some(&test_invocation(vec![bad_source.clone()])),
        ) else {
            panic!("Arrays.stream should allocate stream");
        };
        assert!(matches!(
            program.invoke_builtin_method(
                bad_method,
                Some(&test_invocation(vec![fresh, DexValue::Null])),
            ),
            Some(DexExecutionResult::Throw(DexValue::Object(ref obj)))
                if obj.class_descriptor.as_ref() == "Ljava/lang/NullPointerException;"
        ));
    }
}

// cite: libcore UUID.java#UUID, toString, getMostSignificantBits, getLeastSignificantBits, equals, hashCode
#[test]
fn libcore_uuid_object_constructor_formats_canonical_string_and_equality() {
    let program = DexProgram::new(Vec::new());
    let msb: i64 = 0x1234_5678_9abc_def0u64 as i64;
    let lsb: i64 = 0xfedc_ba98_7654_3210u64 as i64;

    let uuid_init = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VJJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["J".to_owned(), "J".to_owned()],
        },
    };
    let uuid_to_string = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "toString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let uuid_msb = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "getMostSignificantBits".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let uuid_lsb = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "getLeastSignificantBits".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let uuid_equals = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let uuid_hash = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let uuid_from_string = DexMethodId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        name: "fromString".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/util/UUID;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    let obj = program.allocate_object("Ljava/util/UUID;".to_owned());
    assert_eq!(
        program.invoke_builtin_method(
            &uuid_init,
            Some(&test_invocation(vec![
                obj.clone(),
                DexValue::Long(msb),
                DexValue::Long(msb),
                DexValue::Long(lsb),
                DexValue::Long(lsb),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let expected = "12345678-9abc-def0-fedc-ba9876543210";
    assert_eq!(
        program.invoke_builtin_method(&uuid_to_string, Some(&test_invocation(vec![obj.clone()]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(expected)
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(&uuid_msb, Some(&test_invocation(vec![obj.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Long(msb)))
    );
    assert_eq!(
        program.invoke_builtin_method(&uuid_lsb, Some(&test_invocation(vec![obj.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Long(lsb)))
    );
    let Some(DexExecutionResult::Value(parsed)) = program.invoke_builtin_method(
        &uuid_from_string,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            expected,
        ))])),
    ) else {
        panic!("UUID.fromString should parse canonical string");
    };
    assert_eq!(
        program.invoke_builtin_method(
            &uuid_equals,
            Some(&test_invocation(vec![obj.clone(), parsed.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    let hilo = msb ^ lsb;
    let expected_hash = ((hilo >> 32) as i32) ^ (hilo as i32);
    assert_eq!(
        program.invoke_builtin_method(&uuid_hash, Some(&test_invocation(vec![obj]))),
        Some(DexExecutionResult::Int(expected_hash))
    );
}

// cite: libcore EnumSet.java#noneOf, of
#[test]
fn enum_set_of_and_none_of_build_sets_that_behave_as_sets() {
    let program = DexProgram::new(Vec::new());
    let of = test_method(
        "Ljava/util/EnumSet;",
        "of",
        "Ljava/util/EnumSet;",
        &["Ljava/lang/Enum;"],
    );
    let none_of = test_method(
        "Ljava/util/EnumSet;",
        "noneOf",
        "Ljava/util/EnumSet;",
        &["Ljava/lang/Class;"],
    );
    let size = test_method("Ljava/util/Set;", "size", "I", &[]);
    let contains = test_method("Ljava/util/Set;", "contains", "Z", &["Ljava/lang/Object;"]);
    let add = test_method("Ljava/util/Set;", "add", "Z", &["Ljava/lang/Object;"]);
    let first = DexValue::Reference(std::rc::Rc::from("first"));
    let second = DexValue::Reference(std::rc::Rc::from("second"));

    let Some(DexExecutionResult::Value(set)) =
        program.invoke_builtin_method(&of, Some(&test_invocation(vec![first.clone()])))
    else {
        panic!("EnumSet.of should return a set");
    };
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![set.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&contains, Some(&test_invocation(vec![set.clone(), first]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&add, Some(&test_invocation(vec![set.clone(), second]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![set]))),
        Some(DexExecutionResult::Int(2))
    );

    let class = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Lcom/example/E;"));
    let Some(DexExecutionResult::Value(empty)) =
        program.invoke_builtin_method(&none_of, Some(&test_invocation(vec![class])))
    else {
        panic!("EnumSet.noneOf should return a set");
    };
    assert_eq!(
        program.invoke_builtin_method(&size, Some(&test_invocation(vec![empty]))),
        Some(DexExecutionResult::Int(0))
    );
}
