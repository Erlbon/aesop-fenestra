use super::super::*;
use super::helpers::*;

const MAP: &str = "Ljava/util/Map;";
const HASH_MAP: &str = "Ljava/util/HashMap;";
const LINKED_HASH_MAP: &str = "Ljava/util/LinkedHashMap;";
const LINKED_HASH_SET: &str = "Ljava/util/LinkedHashSet;";
const COLLECTIONS: &str = "Ljava/util/Collections;";
const ENTRY: &str = "Ljava/util/Map$Entry;";
const SET: &str = "Ljava/util/Set;";
const ITERATOR: &str = "Ljava/util/Iterator;";

fn put(program: &DexProgram, map: &DexValue, key: &DexValue, value: &DexValue) -> DexValue {
    call(
        program,
        map,
        "put",
        &[OBJECT, OBJECT],
        OBJECT,
        &[key.clone(), value.clone()],
    )
}

fn get(program: &DexProgram, map: &DexValue, key: &DexValue) -> DexValue {
    call(
        program,
        map,
        "get",
        &[OBJECT],
        OBJECT,
        std::slice::from_ref(key),
    )
}

fn size(program: &DexProgram, map: &DexValue) -> DexValue {
    call(program, map, "size", &[], "I", &[])
}

fn map_of(program: &DexProgram, class_descriptor: &str, pairs: &[(&str, &str)]) -> DexValue {
    let map = construct(program, class_descriptor, &[], &[]);
    for (key, value) in pairs {
        put(program, &map, &string_value(key), &string_value(value));
    }
    map
}

// cite: libcore Collections.java#synchronizedMap, unmodifiableMap, SynchronizedMap, UnmodifiableMap
#[test]
fn collections_map_wrappers_read_through_and_unmodifiable_rejects_writes() {
    let program = DexProgram::new(Vec::new());
    let map = map_of(&program, HASH_MAP, &[("a", "alpha")]);

    for wrapper in ["synchronizedMap", "unmodifiableMap"] {
        let view = call_static(&program, COLLECTIONS, wrapper, &[MAP], MAP, &[map.clone()]);
        assert_ne!(view, map, "{wrapper}");
        assert_eq!(
            get(&program, &view, &string_value("a")),
            string_value("alpha")
        );
    }
    let view = call_static(
        &program,
        COLLECTIONS,
        "unmodifiableMap",
        &[MAP],
        MAP,
        &[map.clone()],
    );
    put(&program, &map, &string_value("b"), &string_value("beta"));
    assert_eq!(size(&program, &view), DexValue::Int(2));
    let outcome = program.invoke_method(
        &test_method(MAP, "put", OBJECT, &[OBJECT, OBJECT]),
        Some(&test_invocation(vec![
            view,
            string_value("c"),
            string_value("gamma"),
        ])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/lang/UnsupportedOperationException;"
    );
}

// cite: libcore AbstractMap.java#equals
#[test]
fn linked_hash_maps_are_equal_when_their_entries_are() {
    let program = DexProgram::new(Vec::new());
    let left = map_of(&program, LINKED_HASH_MAP, &[("name", "TEXT")]);
    let right = map_of(&program, LINKED_HASH_MAP, &[("name", "TEXT")]);
    let equals = |first: &DexValue, second: &DexValue| {
        call(
            &program,
            first,
            "equals",
            &[OBJECT],
            "Z",
            std::slice::from_ref(second),
        )
    };

    assert_eq!(equals(&left, &right), DexValue::Int(1));
    assert_eq!(
        put(
            &program,
            &right,
            &string_value("name"),
            &string_value("INTEGER")
        ),
        string_value("TEXT")
    );
    assert_eq!(equals(&left, &right), DexValue::Int(0));
}

// cite: libcore HashMap.java#containsValue
#[test]
fn hash_map_contains_value_uses_equals_and_null() {
    let program = DexProgram::new(Vec::new());
    let map = construct(&program, HASH_MAP, &[], &[]);
    put(&program, &map, &string_value("a"), &string_value("alpha"));
    put(&program, &map, &string_value("b"), &DexValue::Null);
    let contains = |map: &DexValue, needle: DexValue| {
        call(&program, map, "containsValue", &[OBJECT], "Z", &[needle])
    };

    assert_eq!(contains(&map, string_value("alpha")), DexValue::Int(1));
    assert_eq!(contains(&map, string_value("beta")), DexValue::Int(0));
    assert_eq!(contains(&map, DexValue::Null), DexValue::Int(1));
    let empty = construct(&program, HASH_MAP, &[], &[]);
    assert_eq!(contains(&empty, DexValue::Null), DexValue::Int(0));
}

// cite: libcore HashMap.java#put, get, containsKey, remove, clear, putAll, HashMap
// cite: libcore LinkedHashMap.java#LinkedHashMap
// cite: libcore WeakHashMap.java#put, get, isEmpty, keySet
#[test]
fn hash_maps_store_copy_and_clear_entries() {
    let program = DexProgram::new(Vec::new());
    let map = construct(&program, HASH_MAP, &[], &[]);
    let key = string_value("key");
    let contains_key = |map: &DexValue| {
        call(
            &program,
            map,
            "containsKey",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&key),
        )
    };

    assert_eq!(size(&program, &map), DexValue::Int(0));
    assert_eq!(get(&program, &map, &key), DexValue::Null);
    assert_eq!(contains_key(&map), DexValue::Int(0));
    assert_eq!(
        put(&program, &map, &key, &string_value("value")),
        DexValue::Null
    );
    assert_eq!(get(&program, &map, &key), string_value("value"));
    assert_eq!(contains_key(&map), DexValue::Int(1));
    assert_eq!(size(&program, &map), DexValue::Int(1));
    assert_eq!(
        put(&program, &map, &key, &string_value("replacement")),
        string_value("value")
    );

    let linked = map_of(&program, LINKED_HASH_MAP, &[("enabled", "true")]);
    let copied = construct(&program, HASH_MAP, &[MAP], std::slice::from_ref(&linked));
    assert_eq!(
        get(&program, &copied, &string_value("enabled")),
        string_value("true")
    );
    assert_eq!(size(&program, &copied), DexValue::Int(1));
    let copied_linked = construct(
        &program,
        LINKED_HASH_MAP,
        &[MAP],
        std::slice::from_ref(&map),
    );
    assert_eq!(
        get(&program, &copied_linked, &key),
        string_value("replacement")
    );
    assert_eq!(size(&program, &copied_linked), DexValue::Int(1));

    let target = construct(&program, HASH_MAP, &[], &[]);
    call(
        &program,
        &target,
        "putAll",
        &[MAP],
        "V",
        std::slice::from_ref(&map),
    );
    assert_eq!(get(&program, &target, &key), string_value("replacement"));
    assert_eq!(
        call(
            &program,
            &target,
            "remove",
            &[OBJECT],
            OBJECT,
            std::slice::from_ref(&key)
        ),
        string_value("replacement")
    );
    assert_eq!(size(&program, &target), DexValue::Int(0));
    call(&program, &map, "clear", &[], "V", &[]);
    assert_eq!(size(&program, &map), DexValue::Int(0));
    assert_eq!(get(&program, &map, &key), DexValue::Null);

    let weak = construct(&program, "Ljava/util/WeakHashMap;", &[], &[]);
    let weak_key = program.allocate_object("Ljava/lang/Object;".to_owned());
    assert_eq!(
        call(&program, &weak, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(
        put(&program, &weak, &weak_key, &string_value("weak-value")),
        DexValue::Null
    );
    assert_eq!(
        call(&program, &weak, "isEmpty", &[], "Z", &[]),
        DexValue::Int(0)
    );
    assert_eq!(get(&program, &weak, &weak_key), string_value("weak-value"));
    let key_set = call(&program, &weak, "keySet", &[], SET, &[]);
    assert_eq!(contents(&program, &key_set), vec![weak_key]);
}

// cite: libcore HashMap.java#entrySet, values
// cite: libcore Map.java#Entry
#[test]
fn map_entry_set_and_values_iterate_stored_entries() {
    let program = DexProgram::new(Vec::new());
    let map = map_of(&program, HASH_MAP, &[("isCompressed", "true")]);
    let entry_set = call(&program, &map, "entrySet", &[], SET, &[]);

    assert_eq!(
        call(&program, &entry_set, "size", &[], "I", &[]),
        DexValue::Int(1)
    );
    let iterator = call(&program, &entry_set, "iterator", &[], ITERATOR, &[]);
    assert_eq!(
        call(&program, &iterator, "hasNext", &[], "Z", &[]),
        DexValue::Int(1)
    );
    let entry = call(&program, &iterator, "next", &[], OBJECT, &[]);
    assert_eq!(
        call(&program, &entry, "getKey", &[], OBJECT, &[]),
        string_value("isCompressed")
    );
    assert_eq!(
        call(&program, &entry, "getValue", &[], OBJECT, &[]),
        string_value("true")
    );
    assert_eq!(
        call(&program, &iterator, "hasNext", &[], "Z", &[]),
        DexValue::Int(0)
    );

    let values = call(&program, &map, "values", &[], "Ljava/util/Collection;", &[]);
    let values_iterator = call(&program, &values, "iterator", &[], ITERATOR, &[]);
    assert_eq!(
        call(&program, &values_iterator, "hasNext", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(
        call(&program, &values_iterator, "next", &[], OBJECT, &[]),
        string_value("true")
    );
}

// cite: libcore Collections.java#emptyMap
#[test]
fn collections_empty_map_is_empty() {
    let program = DexProgram::new(Vec::new());
    let map = call_static(&program, COLLECTIONS, "emptyMap", &[], MAP, &[]);

    assert_eq!(size(&program, &map), DexValue::Int(0));
}

// cite: libcore TreeMap.java#ceilingEntry, floorEntry, higherEntry, lowerEntry, firstEntry, lastEntry, ceilingKey, floorKey, higherKey, lowerKey
#[test]
fn tree_map_navigable_entries_and_keys_match_libcore() {
    let program = DexProgram::new(Vec::new());
    let integer = |value: i32| {
        call_static(
            &program,
            "Ljava/lang/Integer;",
            "valueOf",
            &["I"],
            "Ljava/lang/Integer;",
            &[DexValue::Int(value)],
        )
    };
    let map = construct(&program, "Ljava/util/TreeMap;", &[], &[]);
    let (k10, k15, k20, k30) = (integer(10), integer(15), integer(20), integer(30));
    for (key, value) in [(&k30, "thirty"), (&k10, "ten"), (&k20, "twenty")] {
        put(&program, &map, key, &string_value(value));
    }
    let navigate = |name: &str, return_type: &str, key: &DexValue| {
        call(
            &program,
            &map,
            name,
            &[OBJECT],
            return_type,
            std::slice::from_ref(key),
        )
    };

    let entry = navigate("ceilingEntry", ENTRY, &k15);
    assert_eq!(call(&program, &entry, "getKey", &[], OBJECT, &[]), k20);
    assert_eq!(
        call(&program, &entry, "getValue", &[], OBJECT, &[]),
        string_value("twenty")
    );
    assert_eq!(navigate("floorKey", OBJECT, &k15), k10);
    assert_eq!(navigate("higherKey", OBJECT, &k20), k30);
    assert_eq!(navigate("lowerKey", OBJECT, &k20), k10);
    assert_eq!(navigate("higherEntry", ENTRY, &k30), DexValue::Null);
}

// cite: libcore HashMap.java#putIfAbsent, getOrDefault, replace
#[test]
fn map_put_if_absent_get_or_default_and_replace_follow_map_contract() {
    let program = DexProgram::new(Vec::new());
    for class in [HASH_MAP, "Ljava/util/concurrent/ConcurrentHashMap;"] {
        let map = construct(&program, class, &[], &[]);
        let key = string_value("plugin");
        let (first, second, fallback) = (
            string_value("first"),
            string_value("second"),
            string_value("fallback"),
        );
        let call_map = |name: &str, parameters: &[&str], rest: &[DexValue]| {
            call(&program, &map, name, parameters, OBJECT, rest)
        };
        let two = [OBJECT, OBJECT];

        assert_eq!(
            call_map("getOrDefault", &two, &[key.clone(), fallback.clone()]),
            fallback,
            "{class}: absent key gives the default"
        );
        assert_eq!(
            call_map("replace", &two, &[key.clone(), first.clone()]),
            DexValue::Null,
            "{class}: replace on an absent key does nothing"
        );
        assert_eq!(
            call_map("get", &[OBJECT], &[key.clone()]),
            DexValue::Null,
            "{class}"
        );
        assert_eq!(
            call_map("putIfAbsent", &two, &[key.clone(), first.clone()]),
            DexValue::Null,
            "{class}: first putIfAbsent returns null"
        );
        assert_eq!(
            call_map("putIfAbsent", &two, &[key.clone(), second.clone()]),
            first,
            "{class}: second putIfAbsent returns the existing value"
        );
        assert_eq!(call_map("get", &[OBJECT], &[key.clone()]), first, "{class}");
        assert_eq!(
            call_map("getOrDefault", &two, &[key.clone(), fallback]),
            first,
            "{class}: present key ignores the default"
        );
        assert_eq!(
            call_map("replace", &two, &[key.clone(), second.clone()]),
            first,
            "{class}: replace returns the previous value"
        );
        assert_eq!(call_map("get", &[OBJECT], &[key]), second, "{class}");
    }
}

// cite: libcore HashMap.java#getNode, putVal
// cite: libcore Object.java#equals
#[test]
fn hash_map_matches_guest_keys_by_hash_code_and_equals() {
    let program = guest_key_program();
    let map = construct(&program, HASH_MAP, &[], &[]);
    let value = string_value("value");

    for (class, expected) in [
        ("Ltest/AlwaysEqual;", value.clone()),
        ("Ltest/Identity;", DexValue::Null),
    ] {
        let stored = construct(&program, class, &[], &[]);
        let lookup = construct(&program, class, &[], &[]);
        put(&program, &map, &stored, &value);
        assert_eq!(get(&program, &map, &lookup), expected, "{class}");
        call(&program, &map, "clear", &[], "V", &[]);
    }
}

// cite: libcore HashSet.java#contains, add
#[test]
fn hash_set_contains_uses_the_guest_hash_code_and_equals_methods() {
    let program = guest_key_program();
    let set = construct(&program, "Ljava/util/HashSet;", &[], &[]);
    let stored = construct(&program, "Ltest/AlwaysEqual;", &[], &[]);
    let lookup = construct(&program, "Ltest/AlwaysEqual;", &[], &[]);

    call(&program, &set, "add", &[OBJECT], "Z", &[stored]);
    assert_eq!(
        call(&program, &set, "contains", &[OBJECT], "Z", &[lookup]),
        DexValue::Int(1)
    );
}

// cite: libcore AbstractMap.java#SimpleImmutableEntry
#[test]
fn simple_immutable_entry_answers_map_entry_key_and_value() {
    let program = DexProgram::new(Vec::new());
    let entry = construct(
        &program,
        "Ljava/util/AbstractMap$SimpleImmutableEntry;",
        &[OBJECT, OBJECT],
        &[string_value("key"), string_value("value")],
    );

    assert_eq!(
        call(&program, &entry, "getKey", &[], OBJECT, &[]),
        string_value("key")
    );
    assert_eq!(
        call(&program, &entry, "getValue", &[], OBJECT, &[]),
        string_value("value")
    );
}

// cite: libcore LinkedHashMap.java#LinkedHashMap, linkNodeLast, afterNodeRemoval, afterNodeAccess
#[test]
fn linked_hash_map_orders_keys_by_insertion_and_optionally_by_access() {
    let program = DexProgram::new(Vec::new());
    let keys = |map: &DexValue| contents(&program, &call(&program, map, "keySet", &[], SET, &[]));
    let map = construct(&program, LINKED_HASH_MAP, &[], &[]);
    for key in ["z", "a", "m", "b"] {
        put(&program, &map, &string_value(key), &string_value(key));
    }
    assert_eq!(
        put(&program, &map, &string_value("a"), &string_value("again")),
        string_value("a")
    );

    assert_eq!(keys(&map), strings(&["z", "a", "m", "b"]));
    assert_eq!(size(&program, &map), DexValue::Int(4));
    assert_eq!(
        get(&program, &map, &string_value("a")),
        string_value("again")
    );
    call(
        &program,
        &map,
        "remove",
        &[OBJECT],
        OBJECT,
        &[string_value("a")],
    );
    put(&program, &map, &string_value("a"), &string_value("a"));
    assert_eq!(keys(&map), strings(&["z", "m", "b", "a"]));

    let many = construct(&program, LINKED_HASH_MAP, &[], &[]);
    for number in 0..100 {
        put(
            &program,
            &many,
            &string_value(&format!("k{number}")),
            &string_value("v"),
        );
    }
    for number in 0..90 {
        call(
            &program,
            &many,
            "remove",
            &[OBJECT],
            OBJECT,
            &[string_value(&format!("k{number}"))],
        );
    }
    let remaining: Vec<DexValue> = (90..100)
        .map(|number| string_value(&format!("k{number}")))
        .collect();
    assert_eq!(keys(&many), remaining);
    assert_eq!(size(&program, &many), DexValue::Int(10));
    assert_eq!(
        get(&program, &many, &string_value("k95")),
        string_value("v")
    );

    let by_access = construct(
        &program,
        LINKED_HASH_MAP,
        &["I", "F", "Z"],
        &[DexValue::Int(4), DexValue::Float(0.75), DexValue::Int(1)],
    );
    for key in ["a", "b", "c"] {
        put(&program, &by_access, &string_value(key), &string_value(key));
    }
    get(&program, &by_access, &string_value("a"));
    assert_eq!(keys(&by_access), strings(&["b", "c", "a"]));
}

// cite: libcore HashMap.java#HashMap
// cite: libcore HashSet.java#HashSet
// cite: libcore Collections.java#emptyIterator
#[test]
fn map_and_set_constructors_build_empty_collections_that_accept_entries() {
    let program = DexProgram::new(Vec::new());
    let capacity = [DexValue::Int(4)];
    let maps: [(&str, &[&str], &[DexValue]); 8] = [
        (HASH_MAP, &[], &[]),
        (LINKED_HASH_MAP, &[], &[]),
        (LINKED_HASH_MAP, &["I"], &capacity),
        ("Ljava/util/WeakHashMap;", &[], &[]),
        ("Ljava/util/WeakHashMap;", &["I"], &capacity),
        ("Ljava/util/IdentityHashMap;", &[], &[]),
        ("Ljava/util/TreeMap;", &[], &[]),
        ("Ljava/util/concurrent/ConcurrentHashMap;", &[], &[]),
    ];
    for (class, parameters, arguments) in maps {
        let map = construct(&program, class, parameters, arguments);

        assert_eq!(size(&program, &map), DexValue::Int(0), "{class}");
        assert_eq!(
            call(&program, &map, "isEmpty", &[], "Z", &[]),
            DexValue::Int(1),
            "{class}"
        );
        assert_eq!(
            put(&program, &map, &string_value("k"), &string_value("v")),
            DexValue::Null,
            "{class}"
        );
        assert_eq!(size(&program, &map), DexValue::Int(1), "{class}");
    }

    let sets: [(&str, &[&str], &[DexValue]); 4] = [
        ("Ljava/util/HashSet;", &[], &[]),
        (LINKED_HASH_SET, &[], &[]),
        (LINKED_HASH_SET, &["I"], &capacity),
        ("Ljava/util/concurrent/CopyOnWriteArraySet;", &[], &[]),
    ];
    for (class, parameters, arguments) in sets {
        let set = construct(&program, class, parameters, arguments);
        let iterator = call(&program, &set, "iterator", &[], ITERATOR, &[]);

        assert_eq!(
            call(&program, &iterator, "hasNext", &[], "Z", &[]),
            DexValue::Int(0),
            "{class}"
        );
        assert_eq!(
            call(&program, &set, "add", &[OBJECT], "Z", &[string_value("x")]),
            DexValue::Int(1),
            "{class}"
        );
        assert_eq!(
            call(&program, &set, "size", &[], "I", &[]),
            DexValue::Int(1),
            "{class}"
        );
    }

    let empty = call_static(
        &program,
        "Ljava/util/Collections;",
        "emptyIterator",
        &[],
        ITERATOR,
        &[],
    );
    assert_eq!(
        call(&program, &empty, "hasNext", &[], "Z", &[]),
        DexValue::Int(0)
    );
}

// cite: libcore AbstractMap.java#AbstractMap, size, isEmpty, get, containsKey, equals, toString
#[test]
fn guest_subclass_of_abstract_map_inherits_the_library_methods() {
    use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
    let class = TestClass {
        descriptor: "Ltest/EmptyMap;",
        superclass: "Ljava/util/AbstractMap;",
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "entrySet",
                return_type: SET,
                parameters: &[],
                constructor: false,
                registers: 2,
                code: vec![
                    Op::InvokeStatic {
                        owner: COLLECTIONS,
                        name: "emptySet",
                        return_type: SET,
                        parameters: &[],
                        registers: &[],
                    },
                    Op::MoveResultObject(0),
                    Op::ReturnObject(0),
                ],
            },
        ],
    };
    let dex_file = crate::dex::parse_dex_file("empty_map.dex", build_dex(&class))
        .expect("empty map dex should parse");
    let program = DexProgram::new(vec![dex_file]);
    let map = construct(&program, "Ltest/EmptyMap;", &[], &[]);

    assert_eq!(size(&program, &map), DexValue::Int(0));
    assert_eq!(
        call(&program, &map, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(get(&program, &map, &string_value("key")), DexValue::Null);
    assert_eq!(
        call(
            &program,
            &map,
            "containsKey",
            &[OBJECT],
            "Z",
            &[string_value("key")]
        ),
        DexValue::Int(0)
    );
    assert_eq!(text(&program, &map), "{}");
    let other = construct(&program, HASH_MAP, &[], &[]);
    assert_eq!(
        call(&program, &map, "equals", &[OBJECT], "Z", &[other]),
        DexValue::Int(1)
    );
}
