use super::super::*;
use super::helpers::*;

const ARRAY_LIST: &str = "Ljava/util/ArrayList;";
const LIST: &str = "Ljava/util/List;";
const COLLECTION: &str = "Ljava/util/Collection;";
const COLLECTIONS: &str = "Ljava/util/Collections;";
const ARRAYS: &str = "Ljava/util/Arrays;";
const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";

fn size(program: &DexProgram, collection: &DexValue) -> DexValue {
    call(program, collection, "size", &[], "I", &[])
}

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

fn get(program: &DexProgram, list: &DexValue, index: i32) -> DexValue {
    call(
        program,
        list,
        "get",
        &["I"],
        OBJECT,
        &[DexValue::Int(index)],
    )
}

fn array_values(program: &DexProgram, array: &DexValue) -> Vec<DexValue> {
    program.fw().array_to_vec(array).unwrap()
}

// cite: libcore ArrayDeque.java#offer, offerLast, addLast
#[test]
fn libcore_array_deque_offer_appends_tail_entry_and_returns_true() {
    let program = DexProgram::new(Vec::new());
    let deque = construct(&program, "Ljava/util/ArrayDeque;", &[], &[]);
    let head = string_value("head");
    let tail = string_value("tail");

    assert_eq!(add(&program, &deque, &head), DexValue::Int(1));
    assert_eq!(
        call(
            &program,
            &deque,
            "offer",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&tail)
        ),
        DexValue::Int(1)
    );
    assert_eq!(contents(&program, &deque), vec![head, tail]);
}

// cite: libcore ArrayList.java#listIterator, nextIndex, previous
#[test]
fn list_iterator_at_supports_previous_and_next() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["first", "second"]));
    let iterator = call(
        &program,
        &list,
        "listIterator",
        &["I"],
        "Ljava/util/ListIterator;",
        &[DexValue::Int(2)],
    );
    let step =
        |name: &str, return_type: &str| call(&program, &iterator, name, &[], return_type, &[]);

    assert_eq!(step("nextIndex", "I"), DexValue::Int(2));
    assert_eq!(step("hasPrevious", "Z"), DexValue::Int(1));
    assert_eq!(step("previous", OBJECT), string_value("second"));
    assert_eq!(step("nextIndex", "I"), DexValue::Int(1));
    assert_eq!(step("previous", OBJECT), string_value("first"));
    assert_eq!(step("hasPrevious", "Z"), DexValue::Int(0));
    assert_eq!(step("hasNext", "Z"), DexValue::Int(1));
    assert_eq!(step("next", OBJECT), string_value("first"));
}

// cite: libcore ArrayList.java#iterator, remove
#[test]
fn iterator_remove_updates_backing_list() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["first", "second"]));
    let iterator = call(
        &program,
        &list,
        "iterator",
        &[],
        "Ljava/util/Iterator;",
        &[],
    );

    assert_eq!(
        call(&program, &iterator, "next", &[], OBJECT, &[]),
        string_value("first")
    );
    call(&program, &iterator, "remove", &[], "V", &[]);
    assert_eq!(contents(&program, &list), strings(&["second"]));
}

// cite: libcore ArrayList.java#ArrayList, add, get, set, remove, clear, contains
// cite: libcore CopyOnWriteArrayList.java#add, remove, size, isEmpty, iterator
#[test]
fn array_list_and_copy_on_write_list_follow_the_list_contract() {
    let program = DexProgram::new(Vec::new());
    let list = construct(&program, ARRAY_LIST, &[], &[]);
    let with_capacity = construct(&program, ARRAY_LIST, &["I"], &[DexValue::Int(2)]);
    let value = string_value("value");

    assert_eq!(size(&program, &with_capacity), DexValue::Int(0));
    assert_eq!(
        call(&program, &list, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(
        call(
            &program,
            &list,
            "contains",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&value)
        ),
        DexValue::Int(0)
    );
    assert_eq!(add(&program, &list, &value), DexValue::Int(1));
    assert_eq!(
        call(
            &program,
            &list,
            "contains",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&value)
        ),
        DexValue::Int(1)
    );

    let indexed = construct(&program, ARRAY_LIST, &[], &[]);
    add(&program, &indexed, &string_value("right"));
    call(
        &program,
        &indexed,
        "add",
        &["I", OBJECT],
        "V",
        &[DexValue::Int(0), string_value("left")],
    );
    call(
        &program,
        &indexed,
        "add",
        &["I", OBJECT],
        "V",
        &[DexValue::Int(1), string_value("middle")],
    );
    assert_eq!(size(&program, &indexed), DexValue::Int(3));
    assert_eq!(get(&program, &indexed, 0), string_value("left"));
    assert_eq!(
        call(
            &program,
            &indexed,
            "set",
            &["I", OBJECT],
            OBJECT,
            &[DexValue::Int(1), string_value("new-middle")]
        ),
        string_value("middle")
    );
    assert_eq!(get(&program, &indexed, 1), string_value("new-middle"));

    let copied = construct(
        &program,
        ARRAY_LIST,
        &[COLLECTION],
        std::slice::from_ref(&indexed),
    );
    assert_eq!(size(&program, &copied), DexValue::Int(3));
    assert_eq!(
        call(
            &program,
            &list,
            "remove",
            &["I"],
            OBJECT,
            &[DexValue::Int(0)]
        ),
        value
    );
    assert_eq!(size(&program, &list), DexValue::Int(0));
    add(&program, &list, &value);
    call(&program, &list, "clear", &[], "V", &[]);
    assert_eq!(size(&program, &list), DexValue::Int(0));

    let shared = construct(
        &program,
        "Ljava/util/concurrent/CopyOnWriteArrayList;",
        &[],
        &[],
    );
    assert_eq!(
        call(&program, &shared, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(add(&program, &shared, &value), DexValue::Int(1));
    assert_eq!(size(&program, &shared), DexValue::Int(1));
    let iterator = call(
        &program,
        &shared,
        "iterator",
        &[],
        "Ljava/util/Iterator;",
        &[],
    );
    assert_eq!(call(&program, &iterator, "next", &[], OBJECT, &[]), value);
    assert_eq!(
        call(
            &program,
            &shared,
            "remove",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&value)
        ),
        DexValue::Int(1)
    );
    assert_eq!(size(&program, &shared), DexValue::Int(0));
    assert_eq!(
        call(
            &program,
            &shared,
            "remove",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&value)
        ),
        DexValue::Int(0)
    );
}

// cite: libcore Collections.java#singletonList
#[test]
fn collections_singleton_list_holds_one_value() {
    let program = DexProgram::new(Vec::new());
    let value = program.allocate_object("Lexample/WorkRequest;".to_owned());
    let list = call_static(
        &program,
        COLLECTIONS,
        "singletonList",
        &[OBJECT],
        LIST,
        std::slice::from_ref(&value),
    );

    assert_eq!(size(&program, &list), DexValue::Int(1));
    assert_eq!(get(&program, &list, 0), value);
}

// cite: libcore Arrays.java#asList
#[test]
fn arrays_as_list_reads_the_array() {
    let program = DexProgram::new(Vec::new());
    let array = program.allocate_filled_array(OBJECT_ARRAY.to_owned(), strings(&["left", "right"]));
    let list = call_static(&program, ARRAYS, "asList", &[OBJECT_ARRAY], LIST, &[array]);

    assert_eq!(size(&program, &list), DexValue::Int(2));
    assert_eq!(get(&program, &list, 1), string_value("right"));
}

// cite: libcore Arrays.java#fill, sort
#[test]
fn arrays_fill_and_sort_ranges_touch_only_the_range() {
    let program = DexProgram::new(Vec::new());
    let longs =
        program.allocate_filled_array("[J".to_owned(), (1..=4).map(DexValue::Long).collect());
    call_static(
        &program,
        ARRAYS,
        "fill",
        &["[J", "I", "I", "J"],
        "V",
        &[
            longs.clone(),
            DexValue::Int(1),
            DexValue::Int(3),
            DexValue::Long(9),
        ],
    );
    assert_eq!(
        array_values(&program, &longs),
        vec![
            DexValue::Long(1),
            DexValue::Long(9),
            DexValue::Long(9),
            DexValue::Long(4)
        ]
    );

    let ints = program.allocate_filled_array("[I".to_owned(), (1..=4).map(DexValue::Int).collect());
    call_static(
        &program,
        ARRAYS,
        "fill",
        &["[I", "I", "I", "I"],
        "V",
        &[
            ints.clone(),
            DexValue::Int(1),
            DexValue::Int(3),
            DexValue::Int(-1),
        ],
    );
    assert_eq!(
        array_values(&program, &ints),
        vec![
            DexValue::Int(1),
            DexValue::Int(-1),
            DexValue::Int(-1),
            DexValue::Int(4)
        ]
    );

    let unsorted =
        program.allocate_filled_array("[I".to_owned(), [9, 4, 7, 1, 6].map(DexValue::Int).to_vec());
    call_static(
        &program,
        ARRAYS,
        "sort",
        &["[I", "I", "I"],
        "V",
        &[unsorted.clone(), DexValue::Int(1), DexValue::Int(4)],
    );
    assert_eq!(
        array_values(&program, &unsorted),
        [9, 1, 4, 7, 6].map(DexValue::Int).to_vec()
    );

    let objects = program.allocate_filled_array(
        OBJECT_ARRAY.to_owned(),
        strings(&["keep-left", "old-a", "old-b", "keep-right"]),
    );
    let value = string_value("fill-object");
    call_static(
        &program,
        ARRAYS,
        "fill",
        &[OBJECT_ARRAY, "I", "I", OBJECT],
        "V",
        &[
            objects.clone(),
            DexValue::Int(1),
            DexValue::Int(3),
            value.clone(),
        ],
    );
    assert_eq!(
        array_values(&program, &objects),
        vec![
            string_value("keep-left"),
            value.clone(),
            value,
            string_value("keep-right")
        ]
    );
}

// cite: libcore Arrays.java#equals
#[test]
fn arrays_equals_object_compares_elements() {
    let program = DexProgram::new(Vec::new());
    let array = |text: &str| {
        program.allocate_filled_array(OBJECT_ARRAY.to_owned(), vec![string_value(text)])
    };
    let left = array("same");
    let equals = |first: DexValue, second: DexValue| {
        call_static(
            &program,
            ARRAYS,
            "equals",
            &[OBJECT_ARRAY, OBJECT_ARRAY],
            "Z",
            &[first, second],
        )
    };

    assert_eq!(equals(left.clone(), left.clone()), DexValue::Int(1));
    assert_eq!(equals(left.clone(), array("same")), DexValue::Int(1));
    assert_eq!(equals(left.clone(), array("different")), DexValue::Int(0));
    assert_eq!(equals(left, DexValue::Null), DexValue::Int(0));
    assert_eq!(equals(DexValue::Null, DexValue::Null), DexValue::Int(1));
}

// cite: libcore Arrays.java#copyOf
#[test]
fn arrays_copy_of_grows_with_defaults_and_truncates() {
    let program = DexProgram::new(Vec::new());
    let left = program.allocate_object("Lrw;".to_owned());
    let right = program.allocate_object("Lrw;".to_owned());
    let objects =
        program.allocate_filled_array("[Lrw;".to_owned(), vec![left.clone(), right.clone()]);
    let copy_of = |array: &DexValue, parameter: &str, length: i32| {
        call_static(
            &program,
            ARRAYS,
            "copyOf",
            &[parameter, "I"],
            parameter,
            &[array.clone(), DexValue::Int(length)],
        )
    };

    let grown = copy_of(&objects, OBJECT_ARRAY, 3);
    assert_eq!(
        array_values(&program, &grown),
        vec![left.clone(), right, DexValue::Null]
    );
    assert_eq!(
        array_values(&program, &copy_of(&objects, OBJECT_ARRAY, 1)),
        vec![left]
    );

    let ints =
        program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(4), DexValue::Int(7)]);
    assert_eq!(
        array_values(&program, &copy_of(&ints, "[I", 4)),
        [4, 7, 0, 0].map(DexValue::Int).to_vec()
    );
    assert_eq!(
        array_values(&program, &copy_of(&ints, "[I", 1)),
        vec![DexValue::Int(4)]
    );

    let longs =
        program.allocate_filled_array("[J".to_owned(), vec![DexValue::Long(4), DexValue::Long(7)]);
    assert_eq!(
        array_values(&program, &copy_of(&longs, "[J", 4)),
        [4, 7, 0, 0].map(DexValue::Long).to_vec()
    );
    assert_eq!(
        array_values(&program, &copy_of(&longs, "[J", 1)),
        vec![DexValue::Long(4)]
    );

    let floats = program.allocate_filled_array(
        "[F".to_owned(),
        vec![DexValue::Float(1.5), DexValue::Float(-2.0)],
    );
    let grown = copy_of(&floats, "[F", 3);
    assert_eq!(program.array_len(&grown), Some(3));
    let element = |index| match program.array_get(&grown, index) {
        Some(DexValue::Float(value)) => value,
        Some(DexValue::Int(bits)) => f32::from_bits(bits as u32),
        other => panic!("unexpected element {other:?}"),
    };
    assert_eq!((element(0), element(1), element(2)), (1.5, -2.0, 0.0));
}

// cite: libcore Arrays.java#sort, rangeCheck
// cite: libcore ComparableTimSort.java#sort
#[test]
fn arrays_sort_object_range_allows_empty_range_and_rejects_non_comparable() {
    let program = DexProgram::new(Vec::new());
    let left = program.allocate_object("Ljava/lang/Object;".to_owned());
    let right = program.allocate_object("Ljava/lang/Object;".to_owned());
    let array =
        program.allocate_filled_array(OBJECT_ARRAY.to_owned(), vec![left.clone(), right.clone()]);
    let sort_range = |from: i32, to: i32| {
        program.invoke_method(
            &test_method(ARRAYS, "sort", "V", &[OBJECT_ARRAY, "I", "I"]),
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(from),
                DexValue::Int(to),
            ])),
        )
    };

    assert_eq!(sort_range(1, 1), Some(DexExecutionResult::Void));
    assert_eq!(array_values(&program, &array), vec![left, right]);
    assert_eq!(
        thrown_class(sort_range(0, 2)),
        "Ljava/lang/ClassCastException;"
    );

    let empty = program.allocate_filled_array(OBJECT_ARRAY.to_owned(), Vec::new());
    call_static(&program, ARRAYS, "sort", &[OBJECT_ARRAY], "V", &[empty]);
}

// cite: libcore ArrayList.java#toArray
#[test]
fn array_list_to_array_fills_a_large_enough_target_and_allocates_a_same_typed_one_otherwise() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["first", "second"]));
    let to_array = |target: &DexValue| {
        call(
            &program,
            &list,
            "toArray",
            &[OBJECT_ARRAY],
            OBJECT_ARRAY,
            std::slice::from_ref(target),
        )
    };

    let large = program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        strings(&["a", "b", "old"]),
    );
    assert_eq!(to_array(&large), large);
    let values = array_values(&program, &large);
    assert_eq!(values[..2], strings(&["first", "second"]));
    assert!(matches!(values[2], DexValue::Null | DexValue::Int(0)));

    let small = program
        .allocate_array("[Ljava/lang/String;".to_owned(), 1)
        .unwrap();
    let result = to_array(&small);
    assert_eq!(value_class_descriptor(&result), Some("[Ljava/lang/String;"));
    assert_eq!(
        array_values(&program, &result),
        strings(&["first", "second"])
    );
}

// cite: libcore HashSet.java#add, isEmpty, size
#[test]
fn hash_set_tracks_added_values() {
    let program = DexProgram::new(Vec::new());
    let set = construct(&program, "Ljava/util/HashSet;", &[], &[]);

    assert_eq!(
        call(&program, &set, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
    assert_eq!(
        add(&program, &set, &string_value("value")),
        DexValue::Int(1)
    );
    assert_eq!(
        call(&program, &set, "isEmpty", &[], "Z", &[]),
        DexValue::Int(0)
    );
    assert_eq!(size(&program, &set), DexValue::Int(1));
}

// cite: libcore ArrayList.java#addAll
#[test]
fn array_list_add_all_at_inserts_the_collection_in_place() {
    let program = DexProgram::new(Vec::new());
    let target = list_of(&program, strings(&["first", "last"]));
    let source = list_of(&program, strings(&["middle-a", "middle-b"]));

    assert_eq!(
        call(
            &program,
            &target,
            "addAll",
            &["I", COLLECTION],
            "Z",
            &[DexValue::Int(1), source]
        ),
        DexValue::Int(1)
    );
    assert_eq!(
        contents(&program, &target),
        strings(&["first", "middle-a", "middle-b", "last"])
    );
}

// cite: libcore ArrayList.java#SubList, clear, removeRange
#[test]
fn array_list_sub_list_clear_removes_parent_range() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["first", "middle", "last"]));
    let slice = call(
        &program,
        &list,
        "subList",
        &["I", "I"],
        LIST,
        &[DexValue::Int(1), DexValue::Int(3)],
    );

    assert_eq!(size(&program, &slice), DexValue::Int(2));
    assert_eq!(get(&program, &slice, 0), string_value("middle"));
    call(&program, &slice, "clear", &[], "V", &[]);
    assert_eq!(size(&program, &slice), DexValue::Int(0));
    assert_eq!(contents(&program, &list), strings(&["first"]));
}

// cite: libcore ArrayList.java#remove, indexOf
#[test]
fn array_list_remove_object_and_index_of_find_equal_values() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["first", "second"]));
    let index_of = |text: &str| {
        call(
            &program,
            &list,
            "indexOf",
            &[OBJECT],
            "I",
            &[string_value(text)],
        )
    };

    assert_eq!(index_of("first"), DexValue::Int(0));
    assert_eq!(index_of("second"), DexValue::Int(1));
    assert_eq!(index_of("missing"), DexValue::Int(-1));
    assert_eq!(
        call(
            &program,
            &list,
            "remove",
            &[OBJECT],
            "Z",
            &[string_value("second")]
        ),
        DexValue::Int(1)
    );
    assert_eq!(size(&program, &list), DexValue::Int(1));
}

// cite: libcore Collections.java#emptyList, EMPTY_LIST, EMPTY_SET, EMPTY_MAP
// R8 inlines Collections.emptyList() to `sget Collections.EMPTY_LIST`; a null there makes
// `new ArrayList<>(emptyList())` and `addAll(emptyList())` fail (androidx FragmentStore.getFragments).
#[test]
fn collections_empty_list_and_static_fields_are_empty_collections() {
    let program = DexProgram::new(Vec::new());
    let vm = program.fw();
    let empty_list = call_static(&program, COLLECTIONS, "emptyList", &[], LIST, &[]);
    let list = vm
        .java_static_field(COLLECTIONS, "EMPTY_LIST", LIST, 0)
        .unwrap();
    let set = vm
        .java_static_field(COLLECTIONS, "EMPTY_SET", "Ljava/util/Set;", 0)
        .unwrap();
    let map = vm
        .java_static_field(COLLECTIONS, "EMPTY_MAP", "Ljava/util/Map;", 0)
        .unwrap();

    assert_ne!(map, DexValue::Null);
    assert_eq!(empty_list, list);
    for collection in [&empty_list, &list, &set] {
        assert_eq!(size(&program, collection), DexValue::Int(0));
    }
    assert_eq!(
        call(&program, &empty_list, "isEmpty", &[], "Z", &[]),
        DexValue::Int(1)
    );
    for source in [&empty_list, &list] {
        let target = construct(
            &program,
            ARRAY_LIST,
            &[COLLECTION],
            std::slice::from_ref(source),
        );
        assert_eq!(contents(&program, &target), Vec::<DexValue>::new());
    }
}

// cite: libcore Collections.java#unmodifiableList, UnmodifiableList
#[test]
fn collections_unmodifiable_list_reads_through_and_rejects_writes() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, strings(&["first"]));
    let view = call_static(
        &program,
        COLLECTIONS,
        "unmodifiableList",
        &[LIST],
        LIST,
        &[list.clone()],
    );

    assert_ne!(view, list);
    assert_eq!(get(&program, &view, 0), string_value("first"));
    add(&program, &list, &string_value("second"));
    assert_eq!(size(&program, &view), DexValue::Int(2));
    let outcome = program.invoke_method(
        &test_method(LIST, "add", "Z", &[OBJECT]),
        Some(&test_invocation(vec![view, string_value("third")])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/lang/UnsupportedOperationException;"
    );
}

// cite: libcore Collections.java#binarySearch, indexedBinarySearch
#[test]
fn collections_binary_search_reports_insertion_points() {
    let program = DexProgram::new(Vec::new());
    let search = |list: &DexValue, key: DexValue| {
        call_static(
            &program,
            COLLECTIONS,
            "binarySearch",
            &[LIST, OBJECT],
            "I",
            &[list.clone(), key],
        )
    };

    let empty = construct(&program, ARRAY_LIST, &[], &[]);
    let preference = program.allocate_object("Landroidx/preference/PreferenceCategory;".to_owned());
    assert_eq!(search(&empty, preference), DexValue::Int(-1));

    let numbers = list_of(
        &program,
        vec![
            number(&program, BIG_DECIMAL, "10"),
            number(&program, BIG_DECIMAL, "30"),
        ],
    );
    assert_eq!(
        search(&numbers, number(&program, BIG_DECIMAL, "20")),
        DexValue::Int(-2)
    );
    assert_eq!(
        search(&numbers, number(&program, BIG_DECIMAL, "30")),
        DexValue::Int(1)
    );
}

// cite: libcore Collections.java#sort, reverse
#[test]
fn collections_sort_and_reverse_reorder_the_list() {
    let program = DexProgram::new(Vec::new());
    let sort = |list: &DexValue| {
        call_static(
            &program,
            COLLECTIONS,
            "sort",
            &[LIST],
            "V",
            std::slice::from_ref(list),
        )
    };

    let words = list_of(&program, strings(&["beta", "alpha"]));
    sort(&words);
    assert_eq!(contents(&program, &words), strings(&["alpha", "beta"]));

    let first = number(&program, BIG_DECIMAL, "10");
    let last = number(&program, BIG_DECIMAL, "30");
    let numbers = list_of(&program, vec![last.clone(), first.clone()]);
    sort(&numbers);
    assert_eq!(contents(&program, &numbers), vec![first, last]);

    let nullable = list_of(&program, strings(&["gamma", "alpha"]));
    call_static(
        &program,
        COLLECTIONS,
        "sort",
        &[LIST, "Ljava/util/Comparator;"],
        "V",
        &[nullable.clone(), DexValue::Null],
    );
    assert_eq!(contents(&program, &nullable), strings(&["alpha", "gamma"]));

    let numbers = list_of(&program, [1, 2, 3].map(DexValue::Int).to_vec());
    call_static(
        &program,
        COLLECTIONS,
        "reverse",
        &[LIST],
        "V",
        &[numbers.clone()],
    );
    assert_eq!(
        contents(&program, &numbers),
        [3, 2, 1].map(DexValue::Int).to_vec()
    );
}

fn preference_children_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroidx/preference/PreferenceGroup;".to_owned(),
        type_descriptor: ARRAY_LIST.to_owned(),
        name: "N".to_owned(),
    }
}

fn preference_field(owner: &str, type_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: format!("Landroidx/preference/{owner};"),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn snapshots_androidx_preference_tree_in_order() {
    let program = DexProgram::new(Vec::new());
    let children_field = preference_children_field();
    let title_field = preference_field("Preference", "Ljava/lang/CharSequence;", "g");
    let summary_field = preference_field("Preference", "Ljava/lang/CharSequence;", "h");
    let key_field = preference_field("Preference", STRING, "k");
    let root = program.allocate_object("Landroidx/preference/PreferenceScreen;".to_owned());
    let category = program.allocate_object("Landroidx/preference/PreferenceCategory;".to_owned());
    let preference = program.allocate_object("Landroidx/preference/Preference;".to_owned());
    let root_children = list_of(&program, vec![category.clone()]);
    let category_children = list_of(&program, vec![preference.clone()]);

    assert!(program.write_stored_instance_field(&root, &children_field, root_children));
    assert!(program.write_stored_instance_field(&category, &children_field, category_children));
    assert!(program.write_stored_instance_field(&category, &title_field, string_value("General")));
    assert!(program.write_stored_instance_field(
        &preference,
        &title_field,
        string_value("Language")
    ));
    assert!(program.write_stored_instance_field(
        &preference,
        &summary_field,
        string_value("English")
    ));
    assert!(program.write_stored_instance_field(
        &preference,
        &key_field,
        string_value("com.example.LANGUAGE"),
    ));

    assert_eq!(
        program.fw().preference_snapshot().unwrap(),
        vec![
            DexPreferenceSnapshot {
                runtime_key: map_identity_key(&category),
                key: None,
                title: "General".to_owned(),
                summary: None,
                icon_resource_id: None,
                class_descriptor: "Landroidx/preference/PreferenceCategory;".to_owned(),
                kind: DexPreferenceKind::Category,
                depth: 0,
            },
            DexPreferenceSnapshot {
                runtime_key: map_identity_key(&preference),
                key: Some("com.example.LANGUAGE".to_owned()),
                title: "Language".to_owned(),
                summary: Some("English".to_owned()),
                icon_resource_id: None,
                class_descriptor: "Landroidx/preference/Preference;".to_owned(),
                kind: DexPreferenceKind::Plain,
                depth: 1,
            },
        ]
    );
}

#[test]
fn snapshots_two_state_preference_checked_state() {
    let program = DexProgram::new(Vec::new());
    let title_field = preference_field("Preference", "Ljava/lang/CharSequence;", "g");
    let checked_field = preference_field("TwoStatePreference", "Z", "M");
    let icon_field = preference_field("Preference", "Landroid/graphics/drawable/Drawable;", "j");
    let root = program.allocate_object("Landroidx/preference/PreferenceScreen;".to_owned());
    let toggle = program.allocate_object("Landroidx/preference/TwoStatePreference;".to_owned());
    let root_children = list_of(&program, vec![toggle.clone()]);

    assert!(program.write_stored_instance_field(
        &root,
        &preference_children_field(),
        root_children
    ));
    assert!(program.write_stored_instance_field(&toggle, &title_field, string_value("Vibrate")));
    assert!(program.write_stored_instance_field(&toggle, &checked_field, DexValue::Int(1)));
    assert!(program.write_stored_instance_field(
        &toggle,
        &icon_field,
        DexValue::Reference(std::rc::Rc::from(
            "Landroid/graphics/drawable/Drawable;:resource:2131230888"
        )),
    ));

    assert_eq!(
        program.fw().preference_snapshot().unwrap(),
        vec![DexPreferenceSnapshot {
            runtime_key: map_identity_key(&toggle),
            key: None,
            title: "Vibrate".to_owned(),
            summary: None,
            icon_resource_id: Some(2131230888),
            class_descriptor: "Landroidx/preference/TwoStatePreference;".to_owned(),
            kind: DexPreferenceKind::Switch { checked: true },
            depth: 0,
        }]
    );
}

#[test]
fn snapshots_list_preference_entries_and_values() {
    let program = DexProgram::new(Vec::new());
    let title_field = preference_field("Preference", "Ljava/lang/CharSequence;", "g");
    let entries_field = preference_field("ListPreference", "[Ljava/lang/CharSequence;", "S");
    let entry_values_field = preference_field("ListPreference", "[Ljava/lang/CharSequence;", "T");
    let value_field = preference_field("ListPreference", STRING, "U");
    let root = program.allocate_object("Landroidx/preference/PreferenceScreen;".to_owned());
    let preference = program.allocate_object("Landroidx/preference/ListPreference;".to_owned());
    let root_children = list_of(&program, vec![preference.clone()]);
    let choices = || {
        program.allocate_filled_array(
            "[Ljava/lang/CharSequence;".to_owned(),
            strings(&["10", "50"]),
        )
    };

    assert!(program.write_stored_instance_field(
        &root,
        &preference_children_field(),
        root_children
    ));
    assert!(program.write_stored_instance_field(
        &preference,
        &title_field,
        string_value("Number of decimal places"),
    ));
    assert!(program.write_stored_instance_field(&preference, &entries_field, choices()));
    assert!(program.write_stored_instance_field(&preference, &entry_values_field, choices()));
    assert!(program.write_stored_instance_field(&preference, &value_field, string_value("50")));

    assert_eq!(
        program.fw().preference_snapshot().unwrap(),
        vec![DexPreferenceSnapshot {
            runtime_key: map_identity_key(&preference),
            key: None,
            title: "Number of decimal places".to_owned(),
            summary: None,
            icon_resource_id: None,
            class_descriptor: "Landroidx/preference/ListPreference;".to_owned(),
            kind: DexPreferenceKind::List {
                value: Some("50".to_owned()),
                entries: vec!["10".to_owned(), "50".to_owned()],
                entry_values: vec!["10".to_owned(), "50".to_owned()],
            },
            depth: 0,
        }]
    );
}

// cite: libcore PriorityQueue.java#PriorityQueue, offer, poll, size, iterator
#[test]
fn priority_queue_orders_by_its_comparator_and_rejects_null() {
    const PRIORITY_QUEUE: &str = "Ljava/util/PriorityQueue;";
    const COMPARATOR: &str = "Ljava/util/Comparator;";
    let program = DexProgram::new(Vec::new());
    let queue = |comparator: DexValue| {
        construct(
            &program,
            PRIORITY_QUEUE,
            &["I", COMPARATOR],
            &[DexValue::Int(11), comparator],
        )
    };

    let natural = queue(DexValue::Null);
    assert_eq!(size(&program, &natural), DexValue::Int(0));
    add(&program, &natural, &string_value("second"));
    add(&program, &natural, &string_value("first"));
    assert_eq!(size(&program, &natural), DexValue::Int(2));
    let iterator = call(
        &program,
        &natural,
        "iterator",
        &[],
        "Ljava/util/Iterator;",
        &[],
    );
    let step =
        |name: &str, return_type: &str| call(&program, &iterator, name, &[], return_type, &[]);
    assert_eq!(step("hasNext", "Z"), DexValue::Int(1));
    assert_eq!(step("next", OBJECT), string_value("first"));
    assert_eq!(step("next", OBJECT), string_value("second"));
    assert_eq!(step("hasNext", "Z"), DexValue::Int(0));
    let outcome = program.invoke_method(
        &test_method(PRIORITY_QUEUE, "add", "Z", &[OBJECT]),
        Some(&test_invocation(vec![natural, DexValue::Null])),
    );
    assert_eq!(thrown_class(outcome), "Ljava/lang/NullPointerException;");

    let reverse = call_static(&program, COLLECTIONS, "reverseOrder", &[], COMPARATOR, &[]);
    let descending = queue(reverse);
    for text in ["a", "c", "b"] {
        add(&program, &descending, &string_value(text));
    }
    for expected in ["c", "b", "a"] {
        assert_eq!(
            call(&program, &descending, "poll", &[], OBJECT, &[]),
            string_value(expected)
        );
    }
}

// cite: libcore AbstractList.java#iterator, hasNext, next
#[test]
fn abstract_list_iterator_walks_a_guest_subclass_through_size_and_get() {
    use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
    let bytes = build_dex(&TestClass {
        descriptor: "Ltest/AppList;",
        superclass: "Ljava/util/AbstractList;",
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
                name: "size",
                return_type: "I",
                parameters: &[],
                constructor: false,
                registers: 2,
                code: vec![Op::Const4(0, 2), Op::Return(0)],
            },
            TestMethod {
                name: "get",
                return_type: OBJECT,
                parameters: &["I"],
                constructor: false,
                registers: 3,
                code: vec![Op::ConstString(0, "item"), Op::ReturnObject(0)],
            },
        ],
    });
    let dex_file = crate::dex::parse_dex_file("app_list.dex", bytes).expect("dex");
    let program = DexProgram::new(vec![dex_file]);
    let list = construct(&program, "Ltest/AppList;", &[], &[]);
    let iterator = call(
        &program,
        &list,
        "iterator",
        &[],
        "Ljava/util/Iterator;",
        &[],
    );
    let step =
        |name: &str, return_type: &str| call(&program, &iterator, name, &[], return_type, &[]);

    assert_eq!(step("hasNext", "Z"), DexValue::Int(1));
    assert_eq!(step("next", OBJECT), string_value("item"));
    assert_eq!(step("next", OBJECT), string_value("item"));
    assert_eq!(step("hasNext", "Z"), DexValue::Int(0));
}

// cite: libcore AbstractCollection.java#toArray
#[test]
fn abstract_collection_to_array_copies_a_set_into_a_new_array() {
    let program = DexProgram::new(Vec::new());
    let set = construct(&program, "Ljava/util/LinkedHashSet;", &[], &[]);
    add(&program, &set, &string_value("first"));
    add(&program, &set, &string_value("second"));
    let target = program.allocate_array(OBJECT_ARRAY.to_owned(), 0).unwrap();

    let result = call(
        &program,
        &set,
        "toArray",
        &[OBJECT_ARRAY],
        OBJECT_ARRAY,
        &[target],
    );

    assert_eq!(
        array_values(&program, &result),
        strings(&["first", "second"])
    );
}

// cite: libcore Arrays.java#sort
// cite: libcore ComparableTimSort.java#countRunAndMakeAscending
#[test]
fn arrays_sort_object_rejects_non_comparable_elements() {
    let program = DexProgram::new(Vec::new());
    let array = program.allocate_filled_array(
        OBJECT_ARRAY.to_owned(),
        vec![
            program.allocate_object("Ljava/lang/Object;".to_owned()),
            program.allocate_object("Ljava/lang/Object;".to_owned()),
        ],
    );
    let outcome = program.invoke_method(
        &test_method(ARRAYS, "sort", "V", &[OBJECT_ARRAY]),
        Some(&test_invocation(vec![array])),
    );

    assert_eq!(thrown_class(outcome), "Ljava/lang/ClassCastException;");
}

// cite: libcore Arrays.java#copyOf
#[test]
fn arrays_copy_of_object_keeps_the_array_type() {
    let program = DexProgram::new(Vec::new());
    let original = program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        strings(&["left", "right"]),
    );
    let copy_of = |length: i32| {
        call_static(
            &program,
            ARRAYS,
            "copyOf",
            &[OBJECT_ARRAY, "I"],
            OBJECT_ARRAY,
            &[original.clone(), DexValue::Int(length)],
        )
    };

    let grown = copy_of(3);
    assert_eq!(value_class_descriptor(&grown), Some("[Ljava/lang/String;"));
    assert_eq!(
        array_values(&program, &grown),
        vec![string_value("left"), string_value("right"), DexValue::Null]
    );
    let truncated = copy_of(1);
    assert_eq!(
        value_class_descriptor(&truncated),
        Some("[Ljava/lang/String;")
    );
    assert_eq!(array_values(&program, &truncated), strings(&["left"]));
}
