use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{EMPTY_LIST_REFERENCE, EMPTY_MAP_REFERENCE, EMPTY_SET_REFERENCE};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
};

fn collections_empty_list_field(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(EMPTY_LIST_REFERENCE)))
}

fn collections_empty_set_field(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(EMPTY_SET_REFERENCE)))
}

fn collections_empty_map_field(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(EMPTY_MAP_REFERENCE)))
}

const ARRAYS_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "asList",
        proto: "([Ljava/lang/Object;)Ljava/util/List;",
        handler: arrays_as_list,
    },
    // cite: libcore Arrays.java#fill
    MethodSpec {
        name: "fill",
        proto: "([II)V",
        handler: arrays_fill_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([FF)V",
        handler: arrays_fill_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([BB)V",
        handler: arrays_fill_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([ZZ)V",
        handler: arrays_fill_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([SS)V",
        handler: arrays_fill_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([JJ)V",
        handler: arrays_fill_long_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([Ljava/lang/Object;Ljava/lang/Object;)V",
        handler: arrays_fill_all,
    },
    MethodSpec {
        name: "fill",
        proto: "([JIIJ)V",
        handler: arrays_fill_long_range,
    },
    MethodSpec {
        name: "fill",
        proto: "([IIII)V",
        handler: arrays_fill_int_range,
    },
    MethodSpec {
        name: "fill",
        proto: "([Ljava/lang/Object;IILjava/lang/Object;)V",
        handler: arrays_fill_object_range,
    },
    MethodSpec {
        name: "equals",
        proto: "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
        handler: arrays_equals_object,
    },
    // cite: libcore Arrays.java#equals
    MethodSpec {
        name: "equals",
        proto: "([B[B)Z",
        handler: arrays_equals_primitive,
    },
    // cite: libcore Arrays.java#binarySearch, binarySearch0
    MethodSpec {
        name: "binarySearch",
        proto: "([II)I",
        handler: arrays_binary_search_integral,
    },
    MethodSpec {
        name: "binarySearch",
        proto: "([JJ)I",
        handler: arrays_binary_search_integral,
    },
    // cite: libcore Arrays.java#sort
    MethodSpec {
        name: "sort",
        proto: "([I)V",
        handler: arrays_sort_int,
    },
    MethodSpec {
        name: "sort",
        proto: "([J)V",
        handler: arrays_sort_int,
    },
    // cite: libcore Arrays.java#sort
    MethodSpec {
        name: "sort",
        proto: "([III)V",
        handler: arrays_sort_int_range,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([Ljava/lang/Object;I)[Ljava/lang/Object;",
        handler: arrays_copy_of_object,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([Ljava/lang/Object;ILjava/lang/Class;)[Ljava/lang/Object;",
        handler: arrays_copy_of_object,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([CI)[C",
        handler: arrays_copy_of_char,
    },
    MethodSpec {
        name: "copyOfRange",
        proto: "([BII)[B",
        handler: arrays_copy_of_range_byte,
    },
    MethodSpec {
        name: "copyOfRange",
        proto: "([Ljava/lang/Object;II)[Ljava/lang/Object;",
        handler: arrays_copy_of_range_object,
    },
    MethodSpec {
        name: "copyOfRange",
        proto: "([Ljava/lang/Object;IILjava/lang/Class;)[Ljava/lang/Object;",
        handler: arrays_copy_of_range_object,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([II)[I",
        handler: arrays_copy_of_int,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([JI)[J",
        handler: arrays_copy_of_long,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([FI)[F",
        handler: arrays_copy_of_float,
    },
    MethodSpec {
        name: "copyOf",
        proto: "([BI)[B",
        handler: arrays_copy_of_byte,
    },
    // cite: libcore Arrays.java#toString
    MethodSpec {
        name: "toString",
        proto: "([Ljava/lang/Object;)Ljava/lang/String;",
        handler: arrays_to_string_object,
    },
    // cite: libcore Arrays.java#hashCode
    MethodSpec {
        name: "hashCode",
        proto: "([Ljava/lang/Object;)I",
        handler: arrays_hash_code_object,
    },
    // cite: libcore Arrays.java#stream
    MethodSpec {
        name: "stream",
        proto: "([Ljava/lang/Object;)Ljava/util/stream/Stream;",
        handler: arrays_stream_object,
    },
    // cite: libcore Arrays.java#stream
    MethodSpec {
        name: "stream",
        proto: "([Ljava/lang/Object;II)Ljava/util/stream/Stream;",
        handler: arrays_stream_object_range,
    },
];

const COLLECTIONS_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "singletonList",
        proto: "(Ljava/lang/Object;)Ljava/util/List;",
        handler: collections_singleton_list,
    },
    MethodSpec {
        name: "singletonMap",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
        handler: collections_singleton_map,
    },
    MethodSpec {
        name: "emptyList",
        proto: "()Ljava/util/List;",
        handler: collections_empty_list,
    },
    MethodSpec {
        name: "reverse",
        proto: "(Ljava/util/List;)V",
        handler: collections_reverse,
    },
    MethodSpec {
        name: "shuffle",
        proto: "(Ljava/util/List;)V",
        handler: collections_shuffle,
    },
    MethodSpec {
        name: "sort",
        proto: "(Ljava/util/List;)V",
        handler: collections_sort,
    },
    // cite: libcore Collections.java#max
    MethodSpec {
        name: "max",
        proto: "(Ljava/util/Collection;Ljava/util/Comparator;)Ljava/lang/Object;",
        handler: collections_max_with_comparator,
    },
    MethodSpec {
        name: "unmodifiableList",
        proto: "(Ljava/util/List;)Ljava/util/List;",
        handler: collections_identity,
    },
    // cite: libcore Collections.java#unmodifiableSet, unmodifiableCollection, emptySet, addAll
    MethodSpec {
        name: "unmodifiableSet",
        proto: "(Ljava/util/Set;)Ljava/util/Set;",
        handler: collections_identity,
    },
    MethodSpec {
        name: "unmodifiableCollection",
        proto: "(Ljava/util/Collection;)Ljava/util/Collection;",
        handler: collections_identity,
    },
    MethodSpec {
        name: "emptySet",
        proto: "()Ljava/util/Set;",
        handler: collections_empty_set,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;[Ljava/lang/Object;)Z",
        handler: collections_add_all,
    },
    MethodSpec {
        name: "binarySearch",
        proto: "(Ljava/util/List;Ljava/lang/Object;)I",
        handler: collections_binary_search,
    },
    MethodSpec {
        name: "singleton",
        proto: "(Ljava/lang/Object;)Ljava/util/Set;",
        handler: collections_singleton,
    },
    MethodSpec {
        name: "newSetFromMap",
        proto: "(Ljava/util/Map;)Ljava/util/Set;",
        handler: collections_new_set_from_map,
    },
    MethodSpec {
        name: "emptyMap",
        proto: "()Ljava/util/Map;",
        handler: collections_empty_map,
    },
    MethodSpec {
        name: "unmodifiableMap",
        proto: "(Ljava/util/Map;)Ljava/util/Map;",
        handler: collections_identity,
    },
    MethodSpec {
        name: "synchronizedMap",
        proto: "(Ljava/util/Map;)Ljava/util/Map;",
        handler: collections_synchronized_map,
    },
    // cite: libcore Collections.java#synchronizedList, synchronizedSet
    MethodSpec {
        name: "synchronizedList",
        proto: "(Ljava/util/List;)Ljava/util/List;",
        handler: collections_synchronized_map,
    },
    MethodSpec {
        name: "synchronizedSet",
        proto: "(Ljava/util/Set;)Ljava/util/Set;",
        handler: collections_synchronized_map,
    },
];

const UUID_METHODS: &[MethodSpec] = &[
    // cite: libcore UUID.java#UUID
    MethodSpec {
        name: "<init>",
        proto: "(JJ)V",
        handler: uuid_init,
    },
    MethodSpec {
        name: "randomUUID",
        proto: "()Ljava/util/UUID;",
        handler: uuid_random,
    },
    // cite: libcore UUID.java#fromString
    MethodSpec {
        name: "fromString",
        proto: "(Ljava/lang/String;)Ljava/util/UUID;",
        handler: uuid_from_string,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: uuid_to_string,
    },
    // cite: libcore UUID.java#getMostSignificantBits, getLeastSignificantBits
    MethodSpec {
        name: "getMostSignificantBits",
        proto: "()J",
        handler: uuid_most_sig_bits,
    },
    MethodSpec {
        name: "getLeastSignificantBits",
        proto: "()J",
        handler: uuid_least_sig_bits,
    },
    // cite: libcore UUID.java#equals, hashCode, compareTo
    MethodSpec {
        name: "equals",
        proto: "(Ljava/lang/Object;)Z",
        handler: uuid_equals,
    },
    MethodSpec {
        name: "hashCode",
        proto: "()I",
        handler: uuid_hash_code,
    },
    MethodSpec {
        name: "compareTo",
        proto: "(Ljava/util/UUID;)I",
        handler: uuid_compare_to,
    },
    MethodSpec {
        name: "compareTo",
        proto: "(Ljava/lang/Object;)I",
        handler: uuid_compare_to,
    },
];

// cite: libcore Arrays.java#Arrays
// cite: libcore Collections.java#Collections
// cite: libcore UUID.java#UUID
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/Arrays;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ARRAYS_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Collections;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        // cite: libcore Collections.java#EMPTY_LIST, EMPTY_SET, EMPTY_MAP
        static_fields: &[
            StaticFieldSpec {
                name: "EMPTY_LIST",
                type_descriptor: "Ljava/util/List;",
                value: StaticFieldValue::Dynamic(collections_empty_list_field),
            },
            StaticFieldSpec {
                name: "EMPTY_SET",
                type_descriptor: "Ljava/util/Set;",
                value: StaticFieldValue::Dynamic(collections_empty_set_field),
            },
            StaticFieldSpec {
                name: "EMPTY_MAP",
                type_descriptor: "Ljava/util/Map;",
                value: StaticFieldValue::Dynamic(collections_empty_map_field),
            },
        ],
        instance_fields: &[],
        methods: COLLECTIONS_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/UUID;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: UUID_METHODS,
    },
];

fn arrays_as_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_as_list(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore Arrays.java#stream
fn arrays_stream_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let array = array.clone();
    if matches!(array, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(len) = call.vm().array_len(&array) else {
        return Ok(None);
    };
    let stream = super::stream::create_array_stream_object(call, array, 0, len);
    Ok(Some(DexExecutionResult::Value(stream)))
}

// cite: libcore Arrays.java#stream
fn arrays_stream_object_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(start), DexValue::Int(end)]) = call.args() else {
        return Ok(None);
    };
    let array = array.clone();
    let start = *start;
    let end = *end;
    if matches!(array, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(len) = call.vm().array_len(&array) else {
        return Ok(None);
    };
    let len_i32 = i32::try_from(len).unwrap_or(i32::MAX);
    if start < 0 || end > len_i32 || start > end {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;"),
        )));
    }
    let stream =
        super::stream::create_array_stream_object(call, array, start as usize, end as usize);
    Ok(Some(DexExecutionResult::Value(stream)))
}

// cite: libcore Arrays.java#fill
fn arrays_fill_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, value]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    for i in 0..len {
        call.vm().array_set(array, i, value.clone());
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Arrays.java#fill
fn arrays_fill_long_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (array, val) = match args {
        [array, DexValue::Long(v)] => (array, *v),
        [array, DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => (array, *lo),
        _ => return Ok(None),
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    for i in 0..len {
        call.vm().array_set(array, i, DexValue::Long(val));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn arrays_fill_long_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().arrays_fill_long_range(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn arrays_fill_int_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().arrays_fill_int_range(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn arrays_fill_object_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().arrays_fill_object_range(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn arrays_equals_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_equals_object(invocation)
        .map(DexExecutionResult::Int))
}

fn arrays_binary_search_integral(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let integral = |value: &DexValue| match value {
        DexValue::Int(value) => Some(i64::from(*value)),
        DexValue::Long(value) => Some(*value),
        _ => None,
    };
    let Some([array, key, ..]) = call.args() else {
        return Ok(None);
    };
    let Some(key) = integral(key) else {
        return Ok(None);
    };
    let Some(values) = call.vm().array_to_vec(array) else {
        return Ok(None);
    };
    let Some(values) = values.iter().map(integral).collect::<Option<Vec<_>>>() else {
        return Ok(None);
    };
    let found = match values.binary_search(&key) {
        Ok(index) => i32::try_from(index).ok(),
        Err(insertion) => i32::try_from(insertion).ok().map(|index| -index - 1),
    };
    Ok(found.map(DexExecutionResult::Int))
}

fn arrays_equals_primitive(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([left, right]) = call.args() else {
        return Ok(None);
    };
    let is_null = |value: &DexValue| matches!(value, DexValue::Null | DexValue::Int(0));
    let equal = match (is_null(left), is_null(right)) {
        (true, true) => true,
        (false, false) => {
            let (Some(left), Some(right)) =
                (call.vm().array_to_vec(left), call.vm().array_to_vec(right))
            else {
                return Ok(None);
            };
            left == right
        }
        _ => false,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

fn arrays_sort_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(length) = invocation
        .arguments
        .first()
        .and_then(|array| call.vm().array_to_vec(array))
        .and_then(|values| i32::try_from(values.len()).ok())
    else {
        return Ok(None);
    };
    let mut range = invocation.clone();
    range.arguments.push(DexValue::Int(0));
    range.arguments.push(DexValue::Int(length));
    Ok(call
        .vm()
        .arrays_sort_int_range(&range)
        .map(|()| DexExecutionResult::Void))
}

fn arrays_sort_int_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().arrays_sort_int_range(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn arrays_copy_of_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_copy_of_object(invocation)
        .map(DexExecutionResult::Value))
}

fn arrays_copy_of_range_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_copy_of_range_object(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore Arrays.java#copyOfRange, copyOf
fn arrays_copy_of_range_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(from), DexValue::Int(to)]) = call.args() else {
        return Ok(None);
    };
    let (from, to) = (*from, *to);
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    let len_i32 = i32::try_from(len).unwrap_or(i32::MAX);
    if from > to {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    if from < 0 || from > len_i32 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;"),
        )));
    }
    let source = call.vm().array_to_vec(array).unwrap_or_default();
    let copied: Vec<DexValue> = (from..to)
        .map(|index| {
            source
                .get(index as usize)
                .cloned()
                .unwrap_or(DexValue::Int(0))
        })
        .collect();
    let result = call.vm().allocate_filled_array("[B".to_owned(), copied);
    Ok(Some(DexExecutionResult::Value(result)))
}

fn arrays_copy_of_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_copy_of_char(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore Arrays.java#copyOf
fn arrays_copy_of_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    arrays_copy_of_primitive(call, "[F", DexValue::Float(0.0))
}

// cite: libcore Arrays.java#copyOf
fn arrays_copy_of_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    arrays_copy_of_primitive(call, "[B", DexValue::Int(0))
}

fn arrays_copy_of_primitive(
    call: &mut FrameworkCall<'_>,
    array_type: &str,
    zero: DexValue,
) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(new_length)]) = call.args() else {
        return Ok(None);
    };
    let Ok(new_len) = usize::try_from(*new_length) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NegativeArraySizeException;"),
        )));
    };
    let Some(mut values) = call.vm().array_to_vec(array) else {
        return Ok(None);
    };
    values.resize(new_len, zero);
    let result = call
        .vm()
        .allocate_filled_array(array_type.to_owned(), values);
    Ok(Some(DexExecutionResult::Value(result)))
}

fn arrays_copy_of_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_copy_of_int(invocation)
        .map(DexExecutionResult::Value))
}

fn arrays_copy_of_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .arrays_copy_of_long(invocation)
        .map(DexExecutionResult::Value))
}

fn collections_singleton_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .collections_singleton_list(invocation)
        .map(DexExecutionResult::Value))
}

fn collections_singleton_map(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Collections.java#singletonMap
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .collections_singleton_map(invocation)
        .map(DexExecutionResult::Value))
}

fn collections_empty_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().collections_empty_list(),
    )))
}

fn collections_reverse(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().collections_reverse_list(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn collections_shuffle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().collections_shuffle_list(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn collections_max_with_comparator(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(collection), Some(comparator)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if matches!(comparator, DexValue::Null | DexValue::Int(0)) {
        return Ok(None);
    }
    let largest =
        call.vm()
            .collections_max_with_comparator(collection, comparator, call.depth())?;
    Ok(Some(match largest {
        Some(value) => DexExecutionResult::Value(value),
        None => DexExecutionResult::Throw(call.alloc_object("Ljava/util/NoSuchElementException;")),
    }))
}

fn collections_sort(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .collections_sort_list(invocation, call.depth())?
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn collections_identity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(
        crate::framework::java::util::impls::collections_identity(invocation)
            .map(DexExecutionResult::Value),
    )
}

fn collections_binary_search(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .collections_binary_search(invocation, call.depth())?
        .map(DexExecutionResult::Int))
}

fn collections_singleton(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .collections_singleton_set(invocation)
        .map(DexExecutionResult::Value))
}

fn collections_new_set_from_map(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .collections_new_set_from_map(invocation)
        .map(DexExecutionResult::Value))
}

fn collections_empty_map(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from("Ljava/util/Map;:collections:emptyMap"),
    ))))
}

// cite: libcore Collections.java#emptySet
fn collections_empty_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let set = call.alloc_object("Ljava/util/HashSet;");
    let key = call.value_identity_key(&set);
    call.collections_mut().list_entries.insert(key, Vec::new());
    Ok(Some(DexExecutionResult::Value(set)))
}

// cite: libcore Collections.java#addAll
fn collections_add_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([collection, elements]) = call.args() else {
        return Ok(None);
    };
    let collection = collection.clone();
    let Some(values) = call.vm().array_to_vec(elements) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let mut changed = false;
    let is_set = call
        .value_class_descriptor(&collection)
        .is_some_and(|d| d.contains("Set"));
    let col_key = call.value_identity_key(&collection);
    let mut collections = call.collections_mut();
    let entries = collections.list_entries.entry(col_key).or_default();
    for val in values {
        if is_set && entries.contains(&val) {
            continue;
        }
        entries.push(val);
        changed = true;
    }
    Ok(Some(DexExecutionResult::Int(i32::from(changed))))
}

// cite: libcore Arrays.java#toString
fn arrays_to_string_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(arg, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("null"),
        ))));
    }
    let Some(values) = call.vm().array_to_vec(arg) else {
        return Ok(None);
    };
    let mut out = String::from("[");
    for (idx, val) in values.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        match val {
            DexValue::Null => out.push_str("null"),
            DexValue::String(s) => out.push_str(s),
            other => {
                if let Some(s) = call.vm().string_text(other) {
                    out.push_str(&s);
                } else {
                    out.push_str(&other.to_string());
                }
            }
        }
    }
    out.push(']');
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(out),
    ))))
}

// cite: libcore Arrays.java#hashCode
fn arrays_hash_code_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(arg, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let Some(values) = call.vm().array_to_vec(arg) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let mut hash: i32 = 1;
    for val in values {
        let elem = match val {
            DexValue::Null => 0,
            DexValue::Int(v) => v,
            DexValue::Long(v) => (v ^ (v >> 32)) as i32,
            DexValue::Float(v) => v.to_bits() as i32,
            DexValue::String(s) => {
                let mut h = 0i32;
                for u in s.encode_utf16() {
                    h = h.wrapping_mul(31).wrapping_add(i32::from(u));
                }
                h
            }
            DexValue::Object(o) => o.id as i32,
            DexValue::Reference(r) => {
                let mut h = 0i32;
                for b in r.as_bytes() {
                    h = h.wrapping_mul(31).wrapping_add(i32::from(*b));
                }
                h
            }
            DexValue::Uninitialized => 0,
        };
        hash = hash.wrapping_mul(31).wrapping_add(elem);
    }
    Ok(Some(DexExecutionResult::Int(hash)))
}

fn uuid_bits_field(name: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Ljava/util/UUID;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: name.to_owned(),
    }
}

fn alloc_uuid_object(call: &mut FrameworkCall<'_>, msb: i64, lsb: i64) -> DexValue {
    let uuid = call.alloc_object("Ljava/util/UUID;");
    call.write_field(&uuid, &uuid_bits_field("mostSigBits"), DexValue::Long(msb));
    call.write_field(&uuid, &uuid_bits_field("leastSigBits"), DexValue::Long(lsb));
    uuid
}

fn read_uuid_halves(call: &FrameworkCall<'_>, value: &DexValue) -> Option<(i64, i64)> {
    match value {
        DexValue::Object(obj) if obj.class_descriptor.as_ref() == "Ljava/util/UUID;" => {
            let msb = match call.read_field(value, &uuid_bits_field("mostSigBits")) {
                Some(DexValue::Long(v)) => v,
                _ => 0,
            };
            let lsb = match call.read_field(value, &uuid_bits_field("leastSigBits")) {
                Some(DexValue::Long(v)) => v,
                _ => 0,
            };
            Some((msb, lsb))
        }
        _ => None,
    }
}

fn format_uuid_halves(msb: i64, lsb: i64) -> String {
    let msb = msb as u64;
    let lsb = lsb as u64;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (msb >> 32) as u32,
        ((msb >> 16) & 0xffff) as u16,
        (msb & 0xffff) as u16,
        ((lsb >> 48) & 0xffff) as u16,
        lsb & 0xffff_ffff_ffff,
    )
}

// cite: libcore UUID.java#UUID
fn uuid_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, msb, lsb) = match args {
        [receiver, DexValue::Long(msb), _, DexValue::Long(lsb), _] => {
            (receiver.clone(), *msb, *lsb)
        }
        [receiver, DexValue::Long(msb), DexValue::Long(lsb)] => (receiver.clone(), *msb, *lsb),
        _ => return Ok(None),
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.write_field(
        &receiver,
        &uuid_bits_field("mostSigBits"),
        DexValue::Long(msb),
    );
    call.write_field(
        &receiver,
        &uuid_bits_field("leastSigBits"),
        DexValue::Long(lsb),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore UUID.java#getMostSignificantBits
fn uuid_most_sig_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some((msb, _)) = read_uuid_halves(call, receiver) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(msb))))
}

// cite: libcore UUID.java#getLeastSignificantBits
fn uuid_least_sig_bits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some((_, lsb)) = read_uuid_halves(call, receiver) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(lsb))))
}

// cite: libcore UUID.java#equals
fn uuid_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some((lhs_msb, lhs_lsb)) = read_uuid_halves(call, receiver) else {
        return Ok(None);
    };
    let equal = read_uuid_halves(call, other)
        .is_some_and(|(rhs_msb, rhs_lsb)| lhs_msb == rhs_msb && lhs_lsb == rhs_lsb);
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

// cite: libcore UUID.java#hashCode
fn uuid_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some((msb, lsb)) = read_uuid_halves(call, receiver) else {
        return Ok(None);
    };
    let hilo = msb ^ lsb;
    let hash = ((hilo >> 32) as i32) ^ (hilo as i32);
    Ok(Some(DexExecutionResult::Int(hash)))
}

// cite: libcore UUID.java#compareTo
fn uuid_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0))
        || matches!(other, DexValue::Null | DexValue::Int(0))
    {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some((lhs_msb, lhs_lsb)) = read_uuid_halves(call, receiver) else {
        return Ok(None);
    };
    let Some((rhs_msb, rhs_lsb)) = read_uuid_halves(call, other) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        )));
    };
    let order = if lhs_msb < rhs_msb {
        -1
    } else if lhs_msb > rhs_msb {
        1
    } else if lhs_lsb < rhs_lsb {
        -1
    } else if lhs_lsb > rhs_lsb {
        1
    } else {
        0
    };
    Ok(Some(DexExecutionResult::Int(order)))
}

fn collections_synchronized_map(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(
        <dyn crate::framework::vm::FrameworkVm>::collections_synchronized_map(invocation)
            .map(DexExecutionResult::Value),
    )
}

fn uuid_random(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore UUID.java#randomUUID
    let Some((msb, lsb)) = random_uuid_halves() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(alloc_uuid_object(
        call, msb, lsb,
    ))))
}

// cite: libcore UUID.java#fromString, fromStringJava8, toString
fn uuid_from_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    let name = match arg {
        DexValue::Null | DexValue::Int(0) => {
            let ex = call.alloc_object("Ljava/lang/NullPointerException;");
            return Ok(Some(DexExecutionResult::Throw(ex)));
        }
        DexValue::String(s) => s.as_ref(),
        _ => return Ok(None),
    };
    let parts: Vec<&str> = name.split('-').collect();
    if parts.len() != 5
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let parsed: Option<[u64; 5]> = (|| {
        Some([
            u64::from_str_radix(parts[0], 16).ok()?,
            u64::from_str_radix(parts[1], 16).ok()?,
            u64::from_str_radix(parts[2], 16).ok()?,
            u64::from_str_radix(parts[3], 16).ok()?,
            u64::from_str_radix(parts[4], 16).ok()?,
        ])
    })();
    let Some([p0, p1, p2, p3, p4]) = parsed else {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let msb = (((p0 & 0xffff_ffff) << 32) | ((p1 & 0xffff) << 16) | (p2 & 0xffff)) as i64;
    let lsb = (((p3 & 0xffff) << 48) | (p4 & 0xffff_ffff_ffff)) as i64;
    Ok(Some(DexExecutionResult::Value(alloc_uuid_object(
        call, msb, lsb,
    ))))
}

fn uuid_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore UUID.java#toString
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some((msb, lsb)) = read_uuid_halves(call, receiver) else {
        return Ok(None);
    };
    let value = format_uuid_halves(msb, lsb);
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(value),
    ))))
}

// cite: libcore UUID.java#randomUUID
fn random_uuid_halves() -> Option<(i64, i64)> {
    let mut bytes = [0u8; 16];
    fill_host_random(&mut bytes)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    let msb = i64::from_be_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]);
    let lsb = i64::from_be_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ]);
    Some((msb, lsb))
}

#[cfg(unix)]
fn fill_host_random(bytes: &mut [u8]) -> Option<()> {
    use std::io::Read;

    std::fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(bytes)
        .ok()
}

#[cfg(windows)]
fn fill_host_random(bytes: &mut [u8]) -> Option<()> {
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };

    let length = u32::try_from(bytes.len()).ok()?;
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            length,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    (status >= 0).then_some(())
}
