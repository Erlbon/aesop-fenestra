use super::super::*;
use super::helpers::*;

const SET: &str = "Ljava/util/Set;";
const HASH_SET: &str = "Ljava/util/HashSet;";
const LINKED_HASH_SET: &str = "Ljava/util/LinkedHashSet;";
const HASH_MAP: &str = "Ljava/util/HashMap;";
const IDENTITY_HASH_MAP: &str = "Ljava/util/IdentityHashMap;";
const COLLECTION: &str = "Ljava/util/Collection;";
const COLLECTIONS: &str = "Ljava/util/Collections;";
const ITERATOR: &str = "Ljava/util/Iterator;";
const ALWAYS_EQUAL: &str = "Ltest/AlwaysEqual;";

fn add(program: &DexProgram, collection: &DexValue, value: &DexValue) -> DexValue {
    call(
        program,
        collection,
        "add",
        &[OBJECT],
        "Z",
        std::slice::from_ref(value),
    )
}

fn size(program: &DexProgram, collection: &DexValue) -> DexValue {
    call(program, collection, "size", &[], "I", &[])
}

fn singleton(program: &DexProgram, value: DexValue) -> DexValue {
    call_static(program, COLLECTIONS, "singleton", &[OBJECT], SET, &[value])
}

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

// cite: libcore HashSet.java#add, remove
#[test]
fn set_add_reports_new_values_and_remove_removes_matching_ones() {
    let program = DexProgram::new(Vec::new());
    let set = construct(&program, HASH_SET, &[], &[]);
    let value = string_value("value");

    assert_eq!(add(&program, &set, &value), DexValue::Int(1));
    assert_eq!(add(&program, &set, &value), DexValue::Int(0));
    assert_eq!(size(&program, &set), DexValue::Int(1));
    assert_eq!(
        call(
            &program,
            &set,
            "remove",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&value)
        ),
        DexValue::Int(1)
    );
    assert_eq!(size(&program, &set), DexValue::Int(0));
}

// cite: libcore HashMap.java#putVal, getNode
#[test]
fn set_membership_uses_guest_hash_code_and_equals() {
    let program = guest_key_program();
    let set = construct(&program, HASH_SET, &[], &[]);
    let first = construct(&program, ALWAYS_EQUAL, &[], &[]);
    let second = construct(&program, ALWAYS_EQUAL, &[], &[]);

    assert_eq!(add(&program, &set, &first), DexValue::Int(1));
    assert_eq!(add(&program, &set, &second), DexValue::Int(0));
    assert_eq!(
        call(
            &program,
            &set,
            "contains",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&second)
        ),
        DexValue::Int(1)
    );
    assert_eq!(
        call(&program, &set, "remove", &[OBJECT], "Z", &[second]),
        DexValue::Int(1)
    );
    assert_eq!(size(&program, &set), DexValue::Int(0));
}

// cite: libcore HashMap.java#put, containsKey, get, remove
#[test]
fn hash_map_keys_use_guest_hash_code_and_equals() {
    let program = guest_key_program();
    let map = construct(&program, HASH_MAP, &[], &[]);
    let first = construct(&program, ALWAYS_EQUAL, &[], &[]);
    let second = construct(&program, ALWAYS_EQUAL, &[], &[]);

    assert_eq!(
        put(&program, &map, &first, &string_value("value")),
        DexValue::Null
    );
    assert_eq!(
        call(
            &program,
            &map,
            "containsKey",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&second)
        ),
        DexValue::Int(1)
    );
    assert_eq!(
        call(
            &program,
            &map,
            "get",
            &[OBJECT],
            OBJECT,
            std::slice::from_ref(&second)
        ),
        string_value("value")
    );
    assert_eq!(
        put(&program, &map, &second, &string_value("updated")),
        string_value("value")
    );
    assert_eq!(
        call(&program, &map, "remove", &[OBJECT], OBJECT, &[second]),
        string_value("updated")
    );
    assert_eq!(size(&program, &map), DexValue::Int(0));
}

// cite: libcore AbstractMap.java#equals
#[test]
fn hash_map_equals_uses_the_key_equals_method() {
    let program = guest_key_program();
    let left = construct(&program, HASH_MAP, &[], &[]);
    let right = construct(&program, HASH_MAP, &[], &[]);
    let value = string_value("value");
    put(
        &program,
        &left,
        &construct(&program, ALWAYS_EQUAL, &[], &[]),
        &value,
    );
    put(
        &program,
        &right,
        &construct(&program, ALWAYS_EQUAL, &[], &[]),
        &value,
    );

    assert_eq!(
        call(&program, &left, "equals", &[OBJECT], "Z", &[right]),
        DexValue::Int(1)
    );
}

// cite: libcore IdentityHashMap.java#get, put, equals
#[test]
fn identity_hash_map_keeps_identity_key_semantics() {
    let program = guest_key_program();
    let left = construct(&program, IDENTITY_HASH_MAP, &[], &[]);
    let right = construct(&program, IDENTITY_HASH_MAP, &[], &[]);
    let first = construct(&program, ALWAYS_EQUAL, &[], &[]);
    let second = construct(&program, ALWAYS_EQUAL, &[], &[]);
    let value = string_value("value");

    assert_eq!(put(&program, &left, &first, &value), DexValue::Null);
    assert_eq!(put(&program, &right, &second, &value), DexValue::Null);
    assert_eq!(
        call(&program, &left, "get", &[OBJECT], OBJECT, &[second]),
        DexValue::Null
    );
    assert_eq!(
        call(&program, &left, "equals", &[OBJECT], "Z", &[right]),
        DexValue::Int(0)
    );
}

// cite: libcore HashSet.java#HashSet
#[test]
fn hash_set_capacity_constructor_makes_an_empty_set_and_rejects_negative_capacity() {
    let program = DexProgram::new(Vec::new());
    let set = construct(&program, HASH_SET, &["I"], &[DexValue::Int(8)]);
    assert_eq!(size(&program, &set), DexValue::Int(0));

    let outcome = program.invoke_method(
        &test_method(HASH_SET, "<init>", "V", &["I"]),
        Some(&test_invocation(vec![
            program.allocate_object(HASH_SET.to_owned()),
            DexValue::Int(-1),
        ])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: libcore Collections.java#singleton, newSetFromMap
#[test]
fn collections_singleton_and_new_set_from_map() {
    let program = DexProgram::new(Vec::new());
    let value = program.allocate_object("Lexample/Fragment;".to_owned());
    let set = singleton(&program, value.clone());

    assert_eq!(size(&program, &set), DexValue::Int(1));
    assert_eq!(
        call(
            &program,
            &set,
            "contains",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&value)
        ),
        DexValue::Int(1)
    );
    let iterator = call(&program, &set, "iterator", &[], ITERATOR, &[]);
    assert_eq!(
        call(&program, &iterator, "hasNext", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(call(&program, &iterator, "next", &[], OBJECT, &[]), value);

    let backing = construct(&program, IDENTITY_HASH_MAP, &[], &[]);
    let from_map = call_static(
        &program,
        COLLECTIONS,
        "newSetFromMap",
        &["Ljava/util/Map;"],
        SET,
        &[backing],
    );
    assert_eq!(size(&program, &from_map), DexValue::Int(0));
}

// cite: libcore AbstractSet.java#equals
#[test]
fn linked_hash_sets_are_equal_when_their_values_are() {
    let program = DexProgram::new(Vec::new());
    let left = construct(&program, LINKED_HASH_SET, &[], &[]);
    let right = construct(&program, LINKED_HASH_SET, &[], &[]);
    let equals = || {
        call(
            &program,
            &left,
            "equals",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&right),
        )
    };

    assert_eq!(equals(), DexValue::Int(1));
    add(&program, &left, &string_value("index"));
    assert_eq!(equals(), DexValue::Int(0));
    add(&program, &right, &string_value("index"));
    assert_eq!(equals(), DexValue::Int(1));
}

// cite: libcore LinkedHashSet.java#LinkedHashSet
#[test]
fn linked_hash_set_collection_constructor_copies_values_without_duplicates() {
    let program = guest_key_program();
    let first = construct(&program, ALWAYS_EQUAL, &[], &[]);
    let duplicate = construct(&program, ALWAYS_EQUAL, &[], &[]);
    let second = string_value("second");
    let source = list_of(&program, vec![first.clone(), duplicate, second.clone()]);
    let target = construct(&program, LINKED_HASH_SET, &[COLLECTION], &[source]);

    assert_eq!(size(&program, &target), DexValue::Int(2));
    let iterator = call(&program, &target, "iterator", &[], ITERATOR, &[]);
    assert_eq!(call(&program, &iterator, "next", &[], OBJECT, &[]), first);
    assert_eq!(call(&program, &iterator, "next", &[], OBJECT, &[]), second);
    assert_eq!(
        call(&program, &iterator, "hasNext", &[], "Z", &[]),
        DexValue::Int(0)
    );
}

// cite: libcore CopyOnWriteArraySet.java#add, iterator
#[test]
fn sets_added_to_through_collection_can_be_iterated() {
    let program = DexProgram::new(Vec::new());
    for (class, value) in [
        (HASH_SET, "worker"),
        ("Ljava/util/concurrent/CopyOnWriteArraySet;", "callback"),
    ] {
        let set = construct(&program, class, &[], &[]);
        assert_eq!(
            call(
                &program,
                &set,
                "add",
                &[OBJECT],
                "Z",
                &[string_value(value)]
            ),
            DexValue::Int(1),
            "{class}"
        );
        assert_eq!(size(&program, &set), DexValue::Int(1), "{class}");
        let iterator = call(&program, &set, "iterator", &[], ITERATOR, &[]);
        assert_eq!(
            call(&program, &iterator, "hasNext", &[], "Z", &[]),
            DexValue::Int(1)
        );
        assert_eq!(
            call(&program, &iterator, "next", &[], OBJECT, &[]),
            string_value(value)
        );
        assert_eq!(
            call(&program, &iterator, "hasNext", &[], "Z", &[]),
            DexValue::Int(0)
        );
    }
}

// cite: libcore TreeSet.java#TreeSet, first, iterator
#[test]
fn tree_set_with_comparator_orders_by_it() {
    let program = DexProgram::new(Vec::new());
    let comparator = call_static(
        &program,
        COLLECTIONS,
        "reverseOrder",
        &[],
        "Ljava/util/Comparator;",
        &[],
    );
    let set = construct(
        &program,
        "Ljava/util/TreeSet;",
        &["Ljava/util/Comparator;"],
        &[comparator],
    );
    add(&program, &set, &string_value("a"));
    add(&program, &set, &string_value("node"));

    assert_eq!(size(&program, &set), DexValue::Int(2));
    assert_eq!(
        call(&program, &set, "first", &[], OBJECT, &[]),
        string_value("node")
    );
    let iterator = call(&program, &set, "iterator", &[], ITERATOR, &[]);
    assert_eq!(
        call(&program, &iterator, "next", &[], OBJECT, &[]),
        string_value("node")
    );
}

// cite: libcore TreeMap.java#put, compare
#[test]
fn tree_set_without_comparator_needs_comparable_values() {
    let program = DexProgram::new(Vec::new());
    let set = construct(&program, "Ljava/util/TreeSet;", &[], &[]);

    assert_eq!(add(&program, &set, &string_value("node")), DexValue::Int(1));
    let outcome = program.invoke_method(
        &test_method("Ljava/util/TreeSet;", "add", "Z", &[OBJECT]),
        Some(&test_invocation(vec![
            set,
            program.allocate_object("Ljava/lang/Object;".to_owned()),
        ])),
    );
    assert_eq!(thrown_class(outcome), "Ljava/lang/ClassCastException;");
}

// cite: libcore AbstractCollection.java#removeAll, retainAll, addAll
#[test]
fn collection_remove_all_retain_all_and_add_all_change_only_matching_values() {
    let program = DexProgram::new(Vec::new());
    let collection = list_of(&program, strings(&["kept", "removed"]));
    let removed = singleton(&program, string_value("removed"));

    assert_eq!(
        call(
            &program,
            &collection,
            "removeAll",
            &[COLLECTION],
            "Z",
            &[removed]
        ),
        DexValue::Int(1)
    );
    assert_eq!(size(&program, &collection), DexValue::Int(1));
    let target = construct(&program, "Ljava/util/ArrayList;", &[], &[]);
    assert_eq!(
        call(
            &program,
            &target,
            "addAll",
            &[COLLECTION],
            "Z",
            std::slice::from_ref(&collection)
        ),
        DexValue::Int(1)
    );
    assert_eq!(contents(&program, &target), strings(&["kept"]));

    let retained = list_of(&program, strings(&["kept", "removed"]));
    let kept = singleton(&program, string_value("kept"));
    assert_eq!(
        call(
            &program,
            &retained,
            "retainAll",
            &[COLLECTION],
            "Z",
            &[kept]
        ),
        DexValue::Int(1)
    );
    assert_eq!(contents(&program, &retained), strings(&["kept"]));
}

// cite: libcore AbstractCollection.java#addAll
#[test]
fn set_add_all_adds_collection_values_once() {
    let program = DexProgram::new(Vec::new());
    let target = construct(&program, LINKED_HASH_SET, &[], &[]);
    let source = singleton(&program, string_value("route"));
    let add_all = || {
        call(
            &program,
            &target,
            "addAll",
            &[COLLECTION],
            "Z",
            std::slice::from_ref(&source),
        )
    };

    assert_eq!(add_all(), DexValue::Int(1));
    assert_eq!(add_all(), DexValue::Int(0));
    assert_eq!(size(&program, &target), DexValue::Int(1));
}

// cite: libcore AbstractList.java#lastIndexOf
#[test]
fn list_last_index_of_finds_the_final_occurrence() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["dup", "other", "dup"]));

    assert_eq!(
        call(
            &program,
            &list,
            "lastIndexOf",
            &[OBJECT],
            "I",
            &[string_value("dup")]
        ),
        DexValue::Int(2)
    );
}

// cite: libcore Arrays.java#stream
// cite: libcore AbstractPipeline.java#MSG_STREAM_LINKED
#[test]
fn arrays_stream_supports_to_array_count_and_rejects_reuse() {
    const STREAM: &str = "Ljava/util/stream/Stream;";
    const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";
    let program = DexProgram::new(Vec::new());
    let source =
        program.allocate_filled_array("[Ljava/lang/String;".to_owned(), strings(&["a", "b", "c"]));
    let stream_of = |array: &DexValue| {
        program.invoke_method(
            &test_method("Ljava/util/Arrays;", "stream", STREAM, &[OBJECT_ARRAY]),
            Some(&test_invocation(vec![array.clone()])),
        )
    };
    let stream_range = |array: &DexValue, from: i32, to: i32| {
        program.invoke_method(
            &test_method(
                "Ljava/util/Arrays;",
                "stream",
                STREAM,
                &[OBJECT_ARRAY, "I", "I"],
            ),
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(from),
                DexValue::Int(to),
            ])),
        )
    };
    let value_of = |outcome: Option<DexExecutionResult>| match outcome {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("expected a stream, got {other:?}"),
    };
    let count = |stream: &DexValue| {
        program.invoke_method(
            &test_method(STREAM, "count", "J", &[]),
            Some(&test_invocation(vec![stream.clone()])),
        )
    };

    let stream = value_of(stream_of(&source));
    let array = call(&program, &stream, "toArray", &[], OBJECT_ARRAY, &[]);
    assert_eq!(
        program.fw().array_to_vec(&array),
        Some(strings(&["a", "b", "c"]))
    );
    assert_eq!(
        thrown_class(count(&stream)),
        "Ljava/lang/IllegalStateException;"
    );

    let slice = value_of(stream_range(&source, 1, 3));
    assert_eq!(
        count(&slice),
        Some(DexExecutionResult::Value(DexValue::Long(2)))
    );
    assert_eq!(
        thrown_class(stream_of(&DexValue::Null)),
        "Ljava/lang/NullPointerException;"
    );
    let bad_source =
        program.allocate_filled_array("[Ljava/lang/String;".to_owned(), strings(&["x"]));
    assert_eq!(
        thrown_class(stream_range(&bad_source, -1, 1)),
        "Ljava/lang/ArrayIndexOutOfBoundsException;"
    );

    for (name, parameter, return_type) in [
        ("map", "Ljava/util/function/Function;", STREAM),
        ("filter", "Ljava/util/function/Predicate;", STREAM),
        ("toArray", "Ljava/util/function/IntFunction;", OBJECT_ARRAY),
    ] {
        let fresh = value_of(stream_of(&bad_source));
        let outcome = program.invoke_method(
            &test_method(STREAM, name, return_type, &[parameter]),
            Some(&test_invocation(vec![fresh, DexValue::Null])),
        );
        assert_eq!(
            thrown_class(outcome),
            "Ljava/lang/NullPointerException;",
            "{name}"
        );
    }
}

// cite: libcore UUID.java#UUID, toString, getMostSignificantBits, getLeastSignificantBits, equals, hashCode
#[test]
fn uuid_object_constructor_formats_canonical_string_and_equality() {
    const UUID: &str = "Ljava/util/UUID;";
    let program = DexProgram::new(Vec::new());
    let msb: i64 = 0x1234_5678_9abc_def0u64 as i64;
    let lsb: i64 = 0xfedc_ba98_7654_3210u64 as i64;
    let uuid = construct(
        &program,
        UUID,
        &["J", "J"],
        &[DexValue::Long(msb), DexValue::Long(lsb)],
    );
    let expected = "12345678-9abc-def0-fedc-ba9876543210";

    assert_eq!(text(&program, &uuid), expected);
    assert_eq!(
        call(&program, &uuid, "getMostSignificantBits", &[], "J", &[]),
        DexValue::Long(msb)
    );
    assert_eq!(
        call(&program, &uuid, "getLeastSignificantBits", &[], "J", &[]),
        DexValue::Long(lsb)
    );
    let parsed = call_static(
        &program,
        UUID,
        "fromString",
        &[STRING],
        UUID,
        &[string_value(expected)],
    );
    assert_eq!(
        call(&program, &uuid, "equals", &[OBJECT], "Z", &[parsed]),
        DexValue::Int(1)
    );
    let hilo = msb ^ lsb;
    assert_eq!(
        call(&program, &uuid, "hashCode", &[], "I", &[]),
        DexValue::Int(((hilo >> 32) as i32) ^ (hilo as i32))
    );
}

// cite: libcore EnumSet.java#noneOf, of
#[test]
fn enum_set_of_and_none_of_build_sets_that_behave_as_sets() {
    const ROUNDING: &str = "Ljava/math/RoundingMode;";
    const ENUM_SET: &str = "Ljava/util/EnumSet;";
    let program = DexProgram::new(Vec::new());
    let constant = |name: &str| {
        program
            .fw()
            .java_static_field(ROUNDING, name, ROUNDING, 0)
            .unwrap()
    };
    let (first, second) = (constant("UP"), constant("DOWN"));
    let set = call_static(
        &program,
        ENUM_SET,
        "of",
        &["Ljava/lang/Enum;"],
        ENUM_SET,
        std::slice::from_ref(&first),
    );

    assert_eq!(size(&program, &set), DexValue::Int(1));
    assert_eq!(
        call(&program, &set, "contains", &[OBJECT], "Z", &[first.clone()]),
        DexValue::Int(1)
    );
    assert_eq!(add(&program, &set, &second), DexValue::Int(1));
    assert_eq!(size(&program, &set), DexValue::Int(2));

    let class = call(
        &program,
        &first,
        "getDeclaringClass",
        &[],
        "Ljava/lang/Class;",
        &[],
    );
    let empty = call_static(
        &program,
        ENUM_SET,
        "noneOf",
        &["Ljava/lang/Class;"],
        ENUM_SET,
        &[class],
    );
    assert_eq!(size(&program, &empty), DexValue::Int(0));
}

// cite: libcore ArrayList.java#addAll
#[test]
fn array_list_add_all_appends_values_in_order_and_reports_whether_it_changed() {
    let program = DexProgram::new(Vec::new());
    let target = list_of(&program, strings(&["zero"]));
    let add_all =
        |source: DexValue| call(&program, &target, "addAll", &[COLLECTION], "Z", &[source]);

    assert_eq!(
        add_all(list_of(&program, strings(&["first", "second"]))),
        DexValue::Int(1)
    );
    assert_eq!(
        contents(&program, &target),
        strings(&["zero", "first", "second"])
    );
    assert_eq!(add_all(list_of(&program, Vec::new())), DexValue::Int(0));
    assert_eq!(size(&program, &target), DexValue::Int(3));
}

// cite: libcore HashSet.java#add, remove, isEmpty
#[test]
fn linked_hash_set_remove_reports_missing_values_and_duplicate_add_is_refused() {
    let program = DexProgram::new(Vec::new());
    let set = construct(&program, LINKED_HASH_SET, &[], &[]);
    let remove = |value: &str| {
        call(
            &program,
            &set,
            "remove",
            &[OBJECT],
            "Z",
            &[string_value(value)],
        )
    };

    assert_eq!(add(&program, &set, &string_value("keep")), DexValue::Int(1));
    assert_eq!(add(&program, &set, &string_value("keep")), DexValue::Int(0));
    assert_eq!(add(&program, &set, &string_value("drop")), DexValue::Int(1));
    assert_eq!(remove("missing"), DexValue::Int(0));
    assert_eq!(remove("drop"), DexValue::Int(1));
    assert_eq!(contents(&program, &set), strings(&["keep"]));
    assert_eq!(remove("keep"), DexValue::Int(1));
    assert_eq!(
        call(&program, &set, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
}
