use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC, ACC_STATIC,
};

const MAP_ENTRY_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getKey",
        proto: "()Ljava/lang/Object;",
        handler: map_entry_get_key,
    },
    MethodSpec {
        name: "getValue",
        proto: "()Ljava/lang/Object;",
        handler: map_entry_get_value,
    },
];

const MAP_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "get",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get,
    },
    MethodSpec {
        name: "containsKey",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_key,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "putAll",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: map_clear,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: map_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: map_is_empty,
    },
    MethodSpec {
        name: "entrySet",
        proto: "()Ljava/util/Set;",
        handler: map_entry_set,
    },
    MethodSpec {
        name: "values",
        proto: "()Ljava/util/Collection;",
        handler: map_values,
    },
    MethodSpec {
        name: "keySet",
        proto: "()Ljava/util/Set;",
        handler: map_key_set,
    },
    MethodSpec {
        name: "putIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put_if_absent,
    },
    MethodSpec {
        name: "getOrDefault",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get_or_default,
    },
    MethodSpec {
        name: "computeIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        handler: map_compute_if_absent,
    },
    MethodSpec {
        name: "computeIfPresent",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute_if_present,
    },
    MethodSpec {
        name: "compute",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute,
    },
    MethodSpec {
        name: "merge",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_merge,
    },
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_replace,
    },
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/BiConsumer;)V",
        handler: map_for_each,
    },
];

const ABSTRACT_MAP_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "get",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get,
    },
    MethodSpec {
        name: "containsKey",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_key,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "putAll",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: map_clear,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: map_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: map_is_empty,
    },
    MethodSpec {
        name: "entrySet",
        proto: "()Ljava/util/Set;",
        handler: map_entry_set,
    },
    MethodSpec {
        name: "values",
        proto: "()Ljava/util/Collection;",
        handler: map_values,
    },
    MethodSpec {
        name: "keySet",
        proto: "()Ljava/util/Set;",
        handler: map_key_set,
    },
    MethodSpec {
        name: "putIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put_if_absent,
    },
    MethodSpec {
        name: "getOrDefault",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get_or_default,
    },
    MethodSpec {
        name: "computeIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        handler: map_compute_if_absent,
    },
    MethodSpec {
        name: "computeIfPresent",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute_if_present,
    },
    MethodSpec {
        name: "compute",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute,
    },
    MethodSpec {
        name: "merge",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_merge,
    },
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_replace,
    },
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/BiConsumer;)V",
        handler: map_for_each,
    },
];

const HASH_MAP_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(IF)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(IFI)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(IFZ)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "containsValue",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_value,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "get",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get,
    },
    MethodSpec {
        name: "containsKey",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_key,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "putAll",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: map_clear,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: map_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: map_is_empty,
    },
    MethodSpec {
        name: "entrySet",
        proto: "()Ljava/util/Set;",
        handler: map_entry_set,
    },
    MethodSpec {
        name: "values",
        proto: "()Ljava/util/Collection;",
        handler: map_values,
    },
    MethodSpec {
        name: "keySet",
        proto: "()Ljava/util/Set;",
        handler: map_key_set,
    },
    MethodSpec {
        name: "putIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put_if_absent,
    },
    MethodSpec {
        name: "getOrDefault",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get_or_default,
    },
    MethodSpec {
        name: "computeIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        handler: map_compute_if_absent,
    },
    MethodSpec {
        name: "computeIfPresent",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute_if_present,
    },
    MethodSpec {
        name: "compute",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute,
    },
    MethodSpec {
        name: "merge",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_merge,
    },
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_replace,
    },
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/BiConsumer;)V",
        handler: map_for_each,
    },
];

const SIMPLE_MAP_IMPL_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(IF)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(IFI)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "get",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get,
    },
    MethodSpec {
        name: "containsKey",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_key,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "putAll",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: map_clear,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: map_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: map_is_empty,
    },
    MethodSpec {
        name: "entrySet",
        proto: "()Ljava/util/Set;",
        handler: map_entry_set,
    },
    MethodSpec {
        name: "values",
        proto: "()Ljava/util/Collection;",
        handler: map_values,
    },
    MethodSpec {
        name: "keySet",
        proto: "()Ljava/util/Set;",
        handler: map_key_set,
    },
    MethodSpec {
        name: "putIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put_if_absent,
    },
    MethodSpec {
        name: "getOrDefault",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get_or_default,
    },
    MethodSpec {
        name: "computeIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        handler: map_compute_if_absent,
    },
    MethodSpec {
        name: "computeIfPresent",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute_if_present,
    },
    MethodSpec {
        name: "compute",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute,
    },
    MethodSpec {
        name: "merge",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_merge,
    },
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_replace,
    },
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/BiConsumer;)V",
        handler: map_for_each,
    },
];

// cite: libcore EnumMap.java#EnumMap, put
const ENUM_MAP_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Enum;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/Class;)V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/EnumMap;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "get",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get,
    },
    MethodSpec {
        name: "containsKey",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_key,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "putAll",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: map_clear,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: map_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: map_is_empty,
    },
    MethodSpec {
        name: "entrySet",
        proto: "()Ljava/util/Set;",
        handler: map_entry_set,
    },
    MethodSpec {
        name: "values",
        proto: "()Ljava/util/Collection;",
        handler: map_values,
    },
    MethodSpec {
        name: "keySet",
        proto: "()Ljava/util/Set;",
        handler: map_key_set,
    },
    MethodSpec {
        name: "putIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put_if_absent,
    },
    MethodSpec {
        name: "getOrDefault",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get_or_default,
    },
    MethodSpec {
        name: "computeIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        handler: map_compute_if_absent,
    },
    MethodSpec {
        name: "computeIfPresent",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute_if_present,
    },
    MethodSpec {
        name: "compute",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute,
    },
    MethodSpec {
        name: "merge",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_merge,
    },
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_replace,
    },
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/BiConsumer;)V",
        handler: map_for_each,
    },
];

const TREE_MAP_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Comparator;)V",
        handler: tree_map_init_comparator,
    },
    MethodSpec {
        name: "get",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get,
    },
    MethodSpec {
        name: "containsKey",
        proto: "(Ljava/lang/Object;)Z",
        handler: map_contains_key,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put,
    },
    MethodSpec {
        name: "putAll",
        proto: "(Ljava/util/Map;)V",
        handler: map_put_all,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: map_clear,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: map_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: map_is_empty,
    },
    MethodSpec {
        name: "entrySet",
        proto: "()Ljava/util/Set;",
        handler: map_entry_set,
    },
    MethodSpec {
        name: "values",
        proto: "()Ljava/util/Collection;",
        handler: map_values,
    },
    MethodSpec {
        name: "keySet",
        proto: "()Ljava/util/Set;",
        handler: map_key_set,
    },
    MethodSpec {
        name: "putIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_put_if_absent,
    },
    MethodSpec {
        name: "getOrDefault",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_get_or_default,
    },
    MethodSpec {
        name: "computeIfAbsent",
        proto: "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        handler: map_compute_if_absent,
    },
    MethodSpec {
        name: "computeIfPresent",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute_if_present,
    },
    MethodSpec {
        name: "compute",
        proto: "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_compute,
    },
    MethodSpec {
        name: "merge",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        handler: map_merge,
    },
    MethodSpec {
        name: "replace",
        proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        handler: map_replace,
    },
    MethodSpec {
        name: "forEach",
        proto: "(Ljava/util/function/BiConsumer;)V",
        handler: map_for_each,
    },
    // cite: libcore TreeMap.java#ceilingEntry, floorEntry, higherEntry, lowerEntry, firstEntry, lastEntry, ceilingKey, floorKey, higherKey, lowerKey
    MethodSpec {
        name: "ceilingEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_ceiling_entry,
    },
    MethodSpec {
        name: "floorEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_floor_entry,
    },
    MethodSpec {
        name: "higherEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_higher_entry,
    },
    MethodSpec {
        name: "lowerEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_lower_entry,
    },
    MethodSpec {
        name: "firstEntry",
        proto: "()Ljava/util/Map$Entry;",
        handler: tree_map_first_entry,
    },
    MethodSpec {
        name: "lastEntry",
        proto: "()Ljava/util/Map$Entry;",
        handler: tree_map_last_entry,
    },
    MethodSpec {
        name: "ceilingKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_ceiling_key,
    },
    MethodSpec {
        name: "floorKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_floor_key,
    },
    MethodSpec {
        name: "higherKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_higher_key,
    },
    MethodSpec {
        name: "lowerKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_lower_key,
    },
];

// cite: libcore NavigableMap.java#ceilingEntry, floorEntry, higherEntry, lowerEntry, firstEntry, lastEntry, ceilingKey, floorKey, higherKey, lowerKey
const NAVIGABLE_MAP_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "ceilingEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_ceiling_entry,
    },
    MethodSpec {
        name: "floorEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_floor_entry,
    },
    MethodSpec {
        name: "higherEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_higher_entry,
    },
    MethodSpec {
        name: "lowerEntry",
        proto: "(Ljava/lang/Object;)Ljava/util/Map$Entry;",
        handler: tree_map_lower_entry,
    },
    MethodSpec {
        name: "firstEntry",
        proto: "()Ljava/util/Map$Entry;",
        handler: tree_map_first_entry,
    },
    MethodSpec {
        name: "lastEntry",
        proto: "()Ljava/util/Map$Entry;",
        handler: tree_map_last_entry,
    },
    MethodSpec {
        name: "ceilingKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_ceiling_key,
    },
    MethodSpec {
        name: "floorKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_floor_key,
    },
    MethodSpec {
        name: "higherKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_higher_key,
    },
    MethodSpec {
        name: "lowerKey",
        proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
        handler: tree_map_lower_key,
    },
];

// cite: libcore Map.java#Map, Entry
// cite: libcore AbstractMap.java#AbstractMap
// cite: libcore SortedMap.java#SortedMap
// cite: libcore NavigableMap.java#NavigableMap
// cite: libcore HashMap.java#HashMap
// cite: libcore LinkedHashMap.java#LinkedHashMap
// cite: libcore IdentityHashMap.java#IdentityHashMap
// cite: libcore WeakHashMap.java#WeakHashMap
// cite: libcore TreeMap.java#TreeMap
// cite: libcore ConcurrentMap.java#ConcurrentMap
// cite: libcore ConcurrentHashMap.java#ConcurrentHashMap
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/Map;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Map$Entry;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: MAP_ENTRY_METHODS,
    },
    // cite: libcore AbstractMap.java#SimpleImmutableEntry
    FrameworkClassSpec {
        descriptor: SIMPLE_IMMUTABLE_ENTRY,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/Map$Entry;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)V",
                handler: simple_immutable_entry_init,
            },
            MethodSpec {
                name: "getKey",
                proto: "()Ljava/lang/Object;",
                handler: simple_immutable_entry_get_key,
            },
            MethodSpec {
                name: "getValue",
                proto: "()Ljava/lang/Object;",
                handler: simple_immutable_entry_get_value,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/AbstractMap;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/Map;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ABSTRACT_MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/SortedMap;",
        superclass: None,
        interfaces: &["Ljava/util/Map;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/NavigableMap;",
        superclass: None,
        interfaces: &["Ljava/util/SortedMap;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: NAVIGABLE_MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/HashMap;",
        superclass: Some("Ljava/util/AbstractMap;"),
        interfaces: &[
            "Ljava/util/Map;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: HASH_MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/LinkedHashMap;",
        superclass: Some("Ljava/util/HashMap;"),
        interfaces: &["Ljava/util/Map;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: HASH_MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/IdentityHashMap;",
        superclass: Some("Ljava/util/AbstractMap;"),
        interfaces: &[
            "Ljava/util/Map;",
            "Ljava/io/Serializable;",
            "Ljava/lang/Cloneable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SIMPLE_MAP_IMPL_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/EnumMap;",
        superclass: Some("Ljava/util/AbstractMap;"),
        interfaces: &[
            "Ljava/util/Map;",
            "Ljava/io/Serializable;",
            "Ljava/lang/Cloneable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ENUM_MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/WeakHashMap;",
        superclass: Some("Ljava/util/AbstractMap;"),
        interfaces: &["Ljava/util/Map;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SIMPLE_MAP_IMPL_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/TreeMap;",
        superclass: Some("Ljava/util/AbstractMap;"),
        interfaces: &[
            "Ljava/util/NavigableMap;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: TREE_MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ConcurrentMap;",
        superclass: None,
        interfaces: &["Ljava/util/Map;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: MAP_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ConcurrentHashMap;",
        superclass: Some("Ljava/util/AbstractMap;"),
        interfaces: &[
            "Ljava/util/concurrent/ConcurrentMap;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SIMPLE_MAP_IMPL_METHODS,
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn tree_map_init_comparator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_tree_map_comparator(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn map_entry_get_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .map_entry_key(invocation)
        .map(DexExecutionResult::Value))
}

fn map_entry_get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .map_entry_value(invocation)
        .map(DexExecutionResult::Value))
}

const SIMPLE_IMMUTABLE_ENTRY: &str = "Ljava/util/AbstractMap$SimpleImmutableEntry;";

fn simple_immutable_entry_field(name: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: SIMPLE_IMMUTABLE_ENTRY.to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: name.to_owned(),
    }
}

// cite: libcore AbstractMap.java#SimpleImmutableEntry
fn simple_immutable_entry_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(entry), Some(key), Some(value)) = (
        call.arg(0).cloned(),
        call.arg(1).cloned(),
        call.arg(2).cloned(),
    ) else {
        return Ok(None);
    };
    call.write_field(&entry, &simple_immutable_entry_field("key"), key);
    call.write_field(&entry, &simple_immutable_entry_field("value"), value);
    Ok(Some(DexExecutionResult::Void))
}

fn simple_immutable_entry_get_key(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(entry) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(call
        .read_field(&entry, &simple_immutable_entry_field("key"))
        .map(DexExecutionResult::Value))
}

fn simple_immutable_entry_get_value(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(entry) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(call
        .read_field(&entry, &simple_immutable_entry_field("value"))
        .map(DexExecutionResult::Value))
}

// cite: libcore HashMap.java#get, getNode
fn map_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(comparator) = call.vm().tree_map_comparator(&invocation.arguments[0]) {
        return Ok(Some(DexExecutionResult::Value(
            call.vm()
                .comparator_map_get(invocation, &comparator, call.depth() + 1)?,
        )));
    }
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), invocation)
    {
        return Ok(Some(DexExecutionResult::Value(
            call.vm()
                .java_read_hash_map_value(invocation, call.depth() + 1)?,
        )));
    }
    Ok(call
        .vm()
        .read_hash_map_value(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore HashMap.java#containsKey, getNode
fn map_contains_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(comparator) = call.vm().tree_map_comparator(&invocation.arguments[0]) {
        return Ok(Some(DexExecutionResult::Int(
            call.vm()
                .comparator_map_contains_key(invocation, &comparator, call.depth() + 1)?,
        )));
    }
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), invocation)
    {
        return Ok(Some(DexExecutionResult::Int(
            call.vm()
                .java_hash_map_contains_key(invocation, call.depth() + 1)?,
        )));
    }
    Ok(call
        .vm()
        .hash_map_contains_key(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore HashMap.java#containsValue
fn map_contains_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        call.vm()
            .java_hash_map_contains_value(invocation, call.depth() + 1)?,
    )))
}

// cite: libcore HashMap.java#put, putVal
fn map_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(comparator) = call.vm().tree_map_comparator(&invocation.arguments[0]) {
        return Ok(Some(DexExecutionResult::Value(
            call.vm()
                .comparator_map_put(invocation, &comparator, call.depth() + 1)?,
        )));
    }
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), invocation)
    {
        return Ok(Some(DexExecutionResult::Value(
            call.vm()
                .java_write_hash_map_value(invocation, call.depth() + 1)?,
        )));
    }
    Ok(call
        .vm()
        .write_hash_map_value(invocation)
        .map(DexExecutionResult::Value))
}

fn map_put_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_hash_map_from_map(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore HashMap.java#remove, removeNode
fn map_remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(comparator) = call.vm().tree_map_comparator(&invocation.arguments[0]) {
        return Ok(Some(DexExecutionResult::Value(
            call.vm()
                .comparator_map_remove(invocation, &comparator, call.depth() + 1)?,
        )));
    }
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), invocation)
    {
        return Ok(Some(DexExecutionResult::Value(
            call.vm()
                .java_remove_hash_map_value(invocation, call.depth() + 1)?,
        )));
    }
    Ok(call
        .vm()
        .remove_hash_map_value(invocation)
        .map(DexExecutionResult::Value))
}

fn map_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().clear_hash_map(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn map_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .hash_map_size(invocation)
        .map(DexExecutionResult::Int))
}

fn map_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .hash_map_is_empty(invocation)
        .map(DexExecutionResult::Int))
}

fn map_entry_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .map_entry_set(invocation)
        .map(DexExecutionResult::Value))
}

fn map_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .map_values(invocation)
        .map(DexExecutionResult::Value))
}

fn map_key_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .map_key_set(invocation)
        .map(DexExecutionResult::Value))
}

#[derive(Clone, Copy)]
enum TreeLookupKind {
    Ceiling,
    Floor,
    Higher,
    Lower,
    First,
    Last,
}

enum TreeKeyCompare {
    Ordered(i32),
    Thrown(DexValue),
    Unsupported,
}

fn compare_tree_map_keys(
    call: &mut FrameworkCall<'_>,
    left: &DexValue,
    right: &DexValue,
) -> Result<TreeKeyCompare> {
    let cmp_invocation = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Interface,
        range: false,
        method_index: 0,
        argument_registers: Default::default(),
        arguments: smallvec::smallvec![left.clone(), right.clone()],
    };
    if let Some(order) = call.vm().comparable_compare_to(&cmp_invocation) {
        return Ok(TreeKeyCompare::Ordered(order));
    }
    let Some(desc) = call.value_class_descriptor(left).map(str::to_owned) else {
        return Ok(TreeKeyCompare::Unsupported);
    };
    let obj_method = crate::dex::DexMethodId {
        class_descriptor: desc.clone(),
        name: "compareTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    if let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&desc, &obj_method)?
    {
        return match call.vm().execute_method(
            None,
            &resolved,
            Some(&[left.clone(), right.clone()]),
            call.depth() + 1,
        )? {
            DexExecutionResult::Int(order) => Ok(TreeKeyCompare::Ordered(order)),
            DexExecutionResult::Throw(ex) => Ok(TreeKeyCompare::Thrown(ex)),
            DexExecutionResult::Parked(execution) => {
                call.vm().discard_parked_execution(&execution);
                Ok(TreeKeyCompare::Unsupported)
            }
            _ => Ok(TreeKeyCompare::Unsupported),
        };
    }
    let typed_method = crate::dex::DexMethodId {
        class_descriptor: desc.clone(),
        name: "compareTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![desc.clone()],
        },
    };
    for candidate in [&typed_method, &obj_method] {
        if let Some(result) = call
            .vm()
            .invoke_builtin_method(candidate, Some(&cmp_invocation))
        {
            return match result {
                DexExecutionResult::Int(order) => Ok(TreeKeyCompare::Ordered(order)),
                DexExecutionResult::Throw(ex) => Ok(TreeKeyCompare::Thrown(ex)),
                DexExecutionResult::Parked(execution) => {
                    call.vm().discard_parked_execution(&execution);
                    Ok(TreeKeyCompare::Unsupported)
                }
                _ => Ok(TreeKeyCompare::Unsupported),
            };
        }
    }
    Ok(TreeKeyCompare::Unsupported)
}

// cite: libcore TreeMap.java#getCeilingEntry, getFloorEntry, getHigherEntry, getLowerEntry, getFirstEntry, getLastEntry
fn tree_map_lookup(
    call: &mut FrameworkCall<'_>,
    kind: TreeLookupKind,
    return_entry: bool,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let target = match kind {
        TreeLookupKind::First | TreeLookupKind::Last => None,
        _ => {
            let Some(key) = call.arg(1).cloned() else {
                return Ok(None);
            };
            if matches!(key, DexValue::Null) {
                let ex = call.alloc_object("Ljava/lang/NullPointerException;");
                return Ok(Some(DexExecutionResult::Throw(ex)));
            }
            Some(key)
        }
    };
    let map_key = call.value_identity_key(&receiver);
    let entries: Vec<(DexValue, DexValue)> = call
        .collections()
        .map_entries
        .get(&map_key)
        .map(|m| m.values().cloned().collect())
        .unwrap_or_default();

    let mut best: Option<(DexValue, DexValue)> = None;
    for (k, v) in entries {
        let matches = match (kind, &target) {
            (TreeLookupKind::First | TreeLookupKind::Last, _) => true,
            (TreeLookupKind::Ceiling, Some(t)) => match compare_tree_map_keys(call, &k, t)? {
                TreeKeyCompare::Ordered(ord) => ord >= 0,
                TreeKeyCompare::Thrown(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
                TreeKeyCompare::Unsupported => return Ok(None),
            },
            (TreeLookupKind::Higher, Some(t)) => match compare_tree_map_keys(call, &k, t)? {
                TreeKeyCompare::Ordered(ord) => ord > 0,
                TreeKeyCompare::Thrown(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
                TreeKeyCompare::Unsupported => return Ok(None),
            },
            (TreeLookupKind::Floor, Some(t)) => match compare_tree_map_keys(call, &k, t)? {
                TreeKeyCompare::Ordered(ord) => ord <= 0,
                TreeKeyCompare::Thrown(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
                TreeKeyCompare::Unsupported => return Ok(None),
            },
            (TreeLookupKind::Lower, Some(t)) => match compare_tree_map_keys(call, &k, t)? {
                TreeKeyCompare::Ordered(ord) => ord < 0,
                TreeKeyCompare::Thrown(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
                TreeKeyCompare::Unsupported => return Ok(None),
            },
            _ => false,
        };
        if !matches {
            continue;
        }
        let better = match &best {
            None => true,
            Some((best_k, _)) => match compare_tree_map_keys(call, &k, best_k)? {
                TreeKeyCompare::Ordered(ord) => match kind {
                    TreeLookupKind::Ceiling | TreeLookupKind::Higher | TreeLookupKind::First => {
                        ord < 0
                    }
                    TreeLookupKind::Floor | TreeLookupKind::Lower | TreeLookupKind::Last => ord > 0,
                },
                TreeKeyCompare::Thrown(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
                TreeKeyCompare::Unsupported => return Ok(None),
            },
        };
        if better {
            best = Some((k, v));
        }
    }

    let Some((key, value)) = best else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    if !return_entry {
        return Ok(Some(DexExecutionResult::Value(key)));
    }
    let entry_id = call.vm().alloc_object_id();
    let entry_ref = format!("Ljava/util/Map$Entry;:tree/{entry_id}");
    call.collections_mut()
        .map_entry_objects
        .insert(entry_ref.clone(), (key, value));
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(entry_ref),
    ))))
}

fn tree_map_ceiling_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Ceiling, true)
}

fn tree_map_floor_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Floor, true)
}

fn tree_map_higher_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Higher, true)
}

fn tree_map_lower_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Lower, true)
}

fn tree_map_first_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::First, true)
}

fn tree_map_last_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Last, true)
}

fn tree_map_ceiling_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Ceiling, false)
}

fn tree_map_floor_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Floor, false)
}

fn tree_map_higher_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Higher, false)
}

fn tree_map_lower_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    tree_map_lookup(call, TreeLookupKind::Lower, false)
}

fn map_value_is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

fn map_call_with(call: &FrameworkCall<'_>, arguments: Vec<DexValue>) -> Option<DexInvocation> {
    let template = call.invocation()?;
    Some(DexInvocation {
        arguments: smallvec::SmallVec::from_vec(arguments),
        ..template.clone()
    })
}

fn map_lookup(
    call: &FrameworkCall<'_>,
    map: &DexValue,
    key: &DexValue,
) -> Result<Option<DexValue>> {
    let Some(get) = map_call_with(call, vec![map.clone(), key.clone()]) else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), &get)
    {
        if call.vm().java_hash_map_contains_key(&get, depth)? == 0 {
            return Ok(None);
        }
        return Ok(Some(call.vm().java_read_hash_map_value(&get, depth)?));
    }
    if call.vm().hash_map_contains_key(&get).unwrap_or(0) == 0 {
        return Ok(None);
    }
    Ok(Some(
        call.vm()
            .read_hash_map_value(&get)
            .unwrap_or(DexValue::Null),
    ))
}

fn map_store(
    call: &FrameworkCall<'_>,
    map: &DexValue,
    key: &DexValue,
    value: DexValue,
) -> Result<DexValue> {
    let Some(put) = map_call_with(call, vec![map.clone(), key.clone(), value]) else {
        return Ok(DexValue::Null);
    };
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), &put)
    {
        return call.vm().java_write_hash_map_value(&put, call.depth() + 1);
    }
    Ok(call
        .vm()
        .write_hash_map_value(&put)
        .unwrap_or(DexValue::Null))
}

fn map_delete(call: &FrameworkCall<'_>, map: &DexValue, key: &DexValue) -> Result<DexValue> {
    let Some(remove) = map_call_with(call, vec![map.clone(), key.clone()]) else {
        return Ok(DexValue::Null);
    };
    if call
        .vm()
        .map_invocation_uses_java_key_equality(call.method(), &remove)
    {
        return call
            .vm()
            .java_remove_hash_map_value(&remove, call.depth() + 1);
    }
    Ok(call
        .vm()
        .remove_hash_map_value(&remove)
        .unwrap_or(DexValue::Null))
}

fn map_functional_proto(arguments: usize, return_type: &str) -> crate::dex::DexProto {
    crate::dex::DexProto {
        shorty: String::new(),
        return_type: return_type.to_owned(),
        parameters: vec!["Ljava/lang/Object;".to_owned(); arguments],
    }
}

fn map_apply(
    call: &FrameworkCall<'_>,
    function: &DexValue,
    method_name: &str,
    arguments: Vec<DexValue>,
    return_type: &str,
) -> Result<DexValue> {
    call.vm().dispatch_object_value_method(
        function,
        method_name,
        map_functional_proto(arguments.len(), return_type),
        arguments,
        "Map default method callback",
        call.depth() + 1,
    )
}

// cite: libcore HashMap.java#putIfAbsent, putVal
fn map_put_if_absent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, value] = arguments else {
        return Ok(None);
    };
    let current = map_lookup(call, map, key)?.unwrap_or(DexValue::Null);
    if !map_value_is_null(&current) {
        return Ok(Some(DexExecutionResult::Value(current)));
    }
    map_store(call, map, key, value.clone())?;
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: libcore HashMap.java#getOrDefault
fn map_get_or_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, default] = arguments else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        map_lookup(call, map, key)?.unwrap_or_else(|| default.clone()),
    )))
}

// cite: libcore HashMap.java#computeIfAbsent
fn map_compute_if_absent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, function] = arguments else {
        return Ok(None);
    };
    let current = map_lookup(call, map, key)?.unwrap_or(DexValue::Null);
    if !map_value_is_null(&current) {
        return Ok(Some(DexExecutionResult::Value(current)));
    }
    let created = map_apply(
        call,
        function,
        "apply",
        vec![key.clone()],
        "Ljava/lang/Object;",
    )?;
    if map_value_is_null(&created) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    map_store(call, map, key, created.clone())?;
    Ok(Some(DexExecutionResult::Value(created)))
}

// cite: libcore HashMap.java#computeIfPresent
fn map_compute_if_present(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, function] = arguments else {
        return Ok(None);
    };
    let current = map_lookup(call, map, key)?.unwrap_or(DexValue::Null);
    if map_value_is_null(&current) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let updated = map_apply(
        call,
        function,
        "apply",
        vec![key.clone(), current],
        "Ljava/lang/Object;",
    )?;
    if map_value_is_null(&updated) {
        map_delete(call, map, key)?;
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    map_store(call, map, key, updated.clone())?;
    Ok(Some(DexExecutionResult::Value(updated)))
}

// cite: libcore HashMap.java#compute
fn map_compute(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, function] = arguments else {
        return Ok(None);
    };
    let present = map_lookup(call, map, key)?;
    let current = present.clone().unwrap_or(DexValue::Null);
    let updated = map_apply(
        call,
        function,
        "apply",
        vec![key.clone(), current],
        "Ljava/lang/Object;",
    )?;
    if map_value_is_null(&updated) {
        if present.is_some() {
            map_delete(call, map, key)?;
        }
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    map_store(call, map, key, updated.clone())?;
    Ok(Some(DexExecutionResult::Value(updated)))
}

// cite: libcore HashMap.java#merge
fn map_merge(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, value, function] = arguments else {
        return Ok(None);
    };
    let current = map_lookup(call, map, key)?.unwrap_or(DexValue::Null);
    let merged = if map_value_is_null(&current) {
        value.clone()
    } else {
        map_apply(
            call,
            function,
            "apply",
            vec![current, value.clone()],
            "Ljava/lang/Object;",
        )?
    };
    if map_value_is_null(&merged) {
        map_delete(call, map, key)?;
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    map_store(call, map, key, merged.clone())?;
    Ok(Some(DexExecutionResult::Value(merged)))
}

// cite: libcore HashMap.java#replace
fn map_replace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, key, value] = arguments else {
        return Ok(None);
    };
    let Some(previous) = map_lookup(call, map, key)? else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    map_store(call, map, key, value.clone())?;
    Ok(Some(DexExecutionResult::Value(previous)))
}

// cite: libcore HashMap.java#forEach
fn map_for_each(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let [map, action] = arguments else {
        return Ok(None);
    };
    for (key, value) in call.vm().map_entry_snapshot(map) {
        map_apply(call, action, "accept", vec![key, value], "V")?;
    }
    Ok(Some(DexExecutionResult::Void))
}
