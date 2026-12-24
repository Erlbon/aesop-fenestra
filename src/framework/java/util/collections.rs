use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

const ITERATOR_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "hasNext",
        proto: "()Z",
        handler: iterator_has_next,
    },
    MethodSpec {
        name: "next",
        proto: "()Ljava/lang/Object;",
        handler: iterator_next,
    },
    MethodSpec {
        name: "remove",
        proto: "()V",
        handler: iterator_remove,
    },
];

const LIST_ITERATOR_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "hasNext",
        proto: "()Z",
        handler: iterator_has_next,
    },
    MethodSpec {
        name: "next",
        proto: "()Ljava/lang/Object;",
        handler: iterator_next,
    },
    MethodSpec {
        name: "hasPrevious",
        proto: "()Z",
        handler: iterator_has_previous,
    },
    // cite: libcore ArrayList.java#nextIndex
    MethodSpec {
        name: "nextIndex",
        proto: "()I",
        handler: iterator_next_index,
    },
    MethodSpec {
        name: "previous",
        proto: "()Ljava/lang/Object;",
        handler: iterator_previous,
    },
    MethodSpec {
        name: "remove",
        proto: "()V",
        handler: iterator_remove,
    },
];

const COLLECTION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_add,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: collection_is_empty,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: list_size,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: collection_iterator,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_add_all,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "removeAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_remove_all,
    },
    MethodSpec {
        name: "retainAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_retain_all,
    },
    // cite: libcore Collection.java#toArray
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: collection_to_object_array,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const ABSTRACT_COLLECTION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_add,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: collection_is_empty,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: list_size,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: collection_iterator,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const LIST_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_or_snapshot_iterator,
    },
    MethodSpec {
        name: "listIterator",
        proto: "(I)Ljava/util/ListIterator;",
        handler: list_iterator_at,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: list_is_empty,
    },
    // cite: libcore List.java#toArray
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: list_to_object_array,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
    MethodSpec {
        name: "get",
        proto: "(I)Ljava/lang/Object;",
        handler: list_get,
    },
    MethodSpec {
        name: "set",
        proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
        handler: list_set,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "add",
        proto: "(ILjava/lang/Object;)V",
        handler: list_add_at,
    },
    MethodSpec {
        name: "subList",
        proto: "(II)Ljava/util/List;",
        handler: list_sub_list,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_index_of,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_last_index_of,
    },
    MethodSpec {
        name: "remove",
        proto: "(I)Ljava/lang/Object;",
        handler: list_remove_at,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "retainAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_retain_all,
    },
];

const ABSTRACT_LIST_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_or_snapshot_iterator,
    },
    MethodSpec {
        name: "set",
        proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
        handler: list_set,
    },
    MethodSpec {
        name: "subList",
        proto: "(II)Ljava/util/List;",
        handler: list_sub_list,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_index_of,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_last_index_of,
    },
];

const ARRAY_LIST_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_empty_list,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: init_empty_list,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Collection;)V",
        handler: init_array_list_from_collection,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "add",
        proto: "(ILjava/lang/Object;)V",
        handler: list_add_at,
    },
    MethodSpec {
        name: "get",
        proto: "(I)Ljava/lang/Object;",
        handler: list_get,
    },
    MethodSpec {
        name: "set",
        proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
        handler: list_set,
    },
    MethodSpec {
        name: "remove",
        proto: "(I)Ljava/lang/Object;",
        handler: list_remove_at,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    // cite: libcore ArrayList.java#ensureCapacity
    MethodSpec {
        name: "ensureCapacity",
        proto: "(I)V",
        handler: array_list_ensure_capacity,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: concrete_list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: concrete_list_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_index_of,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_iterator,
    },
    MethodSpec {
        name: "listIterator",
        proto: "(I)Ljava/util/ListIterator;",
        handler: list_iterator_at,
    },
    MethodSpec {
        name: "subList",
        proto: "(II)Ljava/util/List;",
        handler: list_sub_list,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const COPY_ON_WRITE_ARRAY_LIST_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_empty_list,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: concrete_list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: concrete_list_is_empty,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_index_of,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_iterator,
    },
];

const SET_METHODS: &[MethodSpec] = &[
    // cite: libcore AbstractCollection.java#containsAll
    MethodSpec {
        name: "containsAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_contains_all,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: set_iterator,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: set_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: set_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: set_add,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: set_add_all,
    },
    MethodSpec {
        name: "removeAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_remove_all,
    },
    MethodSpec {
        name: "retainAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_retain_all,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
    // cite: libcore Set.java#toArray
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: collection_to_object_array,
    },
];

const ABSTRACT_SET_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const HASH_SET_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_empty_set,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: init_empty_set_with_capacity,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: set_iterator,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: set_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: set_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: set_add,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: set_add_all,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const TREE_SET_METHODS: &[MethodSpec] = &[
    // cite: libcore TreeSet.java#descendingSet
    MethodSpec {
        name: "descendingSet",
        proto: "()Ljava/util/NavigableSet;",
        handler: tree_set_descending_set,
    },
    // cite: libcore TreeSet.java#TreeSet
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Collection;)V",
        handler: init_tree_set_from,
    },
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_tree_set,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Comparator;)V",
        handler: init_tree_set,
    },
    MethodSpec {
        name: "first",
        proto: "()Ljava/lang/Object;",
        handler: tree_set_first,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: set_iterator,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: set_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: set_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: set_add_all,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const COPY_ON_WRITE_ARRAY_SET_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_empty_set,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: set_iterator,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: set_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: set_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: set_add,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: set_add_all,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

const ARRAY_DEQUE_METHODS: &[MethodSpec] = &[
    // cite: libcore ArrayDeque.java#addAll
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_add_all,
    },
    // cite: libcore ArrayDeque.java#ArrayDeque
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_array_deque,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: init_array_deque,
    },
    // cite: libcore ArrayDeque.java#offer, offerLast, add, addLast
    MethodSpec {
        name: "offer",
        proto: "(Ljava/lang/Object;)Z",
        handler: array_deque_offer_last,
    },
    MethodSpec {
        name: "offerFirst",
        proto: "(Ljava/lang/Object;)Z",
        handler: deque_offer_first,
    },
    MethodSpec {
        name: "offerLast",
        proto: "(Ljava/lang/Object;)Z",
        handler: array_deque_offer_last,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: array_deque_offer_last,
    },
    MethodSpec {
        name: "addFirst",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_first,
    },
    MethodSpec {
        name: "addLast",
        proto: "(Ljava/lang/Object;)V",
        handler: array_deque_add_last,
    },
    MethodSpec {
        name: "push",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_first,
    },
    MethodSpec {
        name: "getFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "getLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_last,
    },
    MethodSpec {
        name: "peek",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_first,
    },
    MethodSpec {
        name: "peekFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_first,
    },
    MethodSpec {
        name: "peekLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_last,
    },
    MethodSpec {
        name: "element",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "poll",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_first,
    },
    MethodSpec {
        name: "pollFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_first,
    },
    MethodSpec {
        name: "pollLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_last,
    },
    MethodSpec {
        name: "pop",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "remove",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "removeFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "removeLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_last,
    },
    // cite: libcore ArrayDeque.java#iterator, descendingIterator
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_iterator,
    },
    MethodSpec {
        name: "descendingIterator",
        proto: "()Ljava/util/Iterator;",
        handler: array_deque_descending_iterator,
    },
    // cite: libcore ArrayDeque.java#size, isEmpty, clear, remove
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: list_is_empty,
    },
    // cite: libcore List.java#toArray
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: list_to_object_array,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
];

// cite: libcore PriorityQueue.java#PriorityQueue, add, offer, poll, peek, remove, size, isEmpty, clear, iterator
const PRIORITY_QUEUE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_priority_queue,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: init_priority_queue,
    },
    MethodSpec {
        name: "<init>",
        proto: "(ILjava/util/Comparator;)V",
        handler: init_priority_queue,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Collection;)V",
        handler: init_priority_queue,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: list_is_empty,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: priority_queue_add,
    },
    MethodSpec {
        name: "offer",
        proto: "(Ljava/lang/Object;)Z",
        handler: priority_queue_add,
    },
    MethodSpec {
        name: "poll",
        proto: "()Ljava/lang/Object;",
        handler: priority_queue_poll,
    },
    MethodSpec {
        name: "peek",
        proto: "()Ljava/lang/Object;",
        handler: priority_queue_peek,
    },
    MethodSpec {
        name: "remove",
        proto: "()Ljava/lang/Object;",
        handler: abstract_queue_remove,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: priority_queue_iterator,
    },
];

// cite: libcore Vector.java#Vector, add, addElement, get, elementAt, firstElement, lastElement, set, setElementAt, size, isEmpty, contains, indexOf, lastIndexOf, copyInto, remove, removeElement, removeElementAt, removeAllElements, clear, iterator, toArray
const VECTOR_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_empty_list,
    },
    MethodSpec {
        name: "<init>",
        proto: "(I)V",
        handler: init_empty_list,
    },
    MethodSpec {
        name: "<init>",
        proto: "(II)V",
        handler: init_vector_with_capacity_increment,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Collection;)V",
        handler: init_array_list_from_collection,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "add",
        proto: "(ILjava/lang/Object;)V",
        handler: list_add_at,
    },
    MethodSpec {
        name: "addElement",
        proto: "(Ljava/lang/Object;)V",
        handler: vector_add_element,
    },
    MethodSpec {
        name: "get",
        proto: "(I)Ljava/lang/Object;",
        handler: list_get,
    },
    MethodSpec {
        name: "elementAt",
        proto: "(I)Ljava/lang/Object;",
        handler: list_get,
    },
    MethodSpec {
        name: "firstElement",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "lastElement",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_last,
    },
    MethodSpec {
        name: "set",
        proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
        handler: list_set,
    },
    MethodSpec {
        name: "setElementAt",
        proto: "(Ljava/lang/Object;I)V",
        handler: vector_set_element_at,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: concrete_list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: concrete_list_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_index_of,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_last_index_of,
    },
    MethodSpec {
        name: "copyInto",
        proto: "([Ljava/lang/Object;)V",
        handler: vector_copy_into,
    },
    MethodSpec {
        name: "remove",
        proto: "(I)Ljava/lang/Object;",
        handler: list_remove_at,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "removeElement",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "removeElementAt",
        proto: "(I)V",
        handler: vector_remove_element_at,
    },
    MethodSpec {
        name: "removeAllElements",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_iterator,
    },
    MethodSpec {
        name: "listIterator",
        proto: "(I)Ljava/util/ListIterator;",
        handler: list_iterator_at,
    },
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: list_to_object_array,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

// cite: libcore LinkedList.java#LinkedList, add, addFirst, addLast, offer, offerFirst, offerLast, push, get, getFirst, getLast, peek, peekFirst, peekLast, element, set, poll, pollFirst, pollLast, pop, remove, removeFirst, removeLast, size, contains, indexOf, lastIndexOf, clear, iterator, listIterator, toArray
const LINKED_LIST_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: init_empty_list,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Collection;)V",
        handler: init_array_list_from_collection,
    },
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "add",
        proto: "(ILjava/lang/Object;)V",
        handler: list_add_at,
    },
    MethodSpec {
        name: "addFirst",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_first,
    },
    MethodSpec {
        name: "addLast",
        proto: "(Ljava/lang/Object;)V",
        handler: vector_add_element,
    },
    MethodSpec {
        name: "offer",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "offerFirst",
        proto: "(Ljava/lang/Object;)Z",
        handler: deque_offer_first,
    },
    MethodSpec {
        name: "offerLast",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_add,
    },
    MethodSpec {
        name: "push",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_first,
    },
    MethodSpec {
        name: "get",
        proto: "(I)Ljava/lang/Object;",
        handler: list_get,
    },
    MethodSpec {
        name: "getFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "getLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_last,
    },
    MethodSpec {
        name: "peek",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_first,
    },
    MethodSpec {
        name: "peekFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_first,
    },
    MethodSpec {
        name: "peekLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_last,
    },
    MethodSpec {
        name: "element",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "set",
        proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
        handler: list_set,
    },
    MethodSpec {
        name: "poll",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_first,
    },
    MethodSpec {
        name: "pollFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_first,
    },
    MethodSpec {
        name: "pollLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_last,
    },
    MethodSpec {
        name: "pop",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "remove",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "removeFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "removeLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_last,
    },
    MethodSpec {
        name: "remove",
        proto: "(I)Ljava/lang/Object;",
        handler: list_remove_at,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: concrete_list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: concrete_list_is_empty,
    },
    MethodSpec {
        name: "contains",
        proto: "(Ljava/lang/Object;)Z",
        handler: list_contains,
    },
    MethodSpec {
        name: "indexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_index_of,
    },
    MethodSpec {
        name: "lastIndexOf",
        proto: "(Ljava/lang/Object;)I",
        handler: list_last_index_of,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_iterator,
    },
    MethodSpec {
        name: "listIterator",
        proto: "(I)Ljava/util/ListIterator;",
        handler: list_iterator_at,
    },
    MethodSpec {
        name: "toArray",
        proto: "()[Ljava/lang/Object;",
        handler: list_to_object_array,
    },
    MethodSpec {
        name: "toArray",
        proto: "([Ljava/lang/Object;)[Ljava/lang/Object;",
        handler: collection_to_array,
    },
];

// cite: libcore RandomAccess.java#RandomAccess
// cite: libcore Iterator.java#Iterator
// cite: libcore ListIterator.java#ListIterator
// cite: libcore Collection.java#Collection
// cite: libcore AbstractCollection.java#AbstractCollection
// cite: libcore List.java#List
// cite: libcore AbstractList.java#AbstractList
// cite: libcore ArrayList.java#ArrayList
// cite: libcore Vector.java#Vector
// cite: libcore AbstractSequentialList.java#AbstractSequentialList
// cite: libcore LinkedList.java#LinkedList
// cite: libcore Arrays.java#ArrayList
// cite: libcore CopyOnWriteArrayList.java#CopyOnWriteArrayList
// cite: libcore Set.java#Set
// cite: libcore AbstractSet.java#AbstractSet
// cite: libcore SortedSet.java#SortedSet
// cite: libcore NavigableSet.java#NavigableSet
// cite: libcore HashSet.java#HashSet
// cite: libcore LinkedHashSet.java#LinkedHashSet
// cite: libcore TreeSet.java#TreeSet
// cite: libcore CopyOnWriteArraySet.java#CopyOnWriteArraySet
// cite: libcore Queue.java#Queue
// cite: libcore AbstractQueue.java#AbstractQueue
// cite: libcore Deque.java#Deque
const DEQUE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "add",
        proto: "(Ljava/lang/Object;)Z",
        handler: deque_offer_last,
    },
    MethodSpec {
        name: "addAll",
        proto: "(Ljava/util/Collection;)Z",
        handler: collection_add_all,
    },
    MethodSpec {
        name: "addFirst",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_first,
    },
    MethodSpec {
        name: "addLast",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_last,
    },
    MethodSpec {
        name: "offer",
        proto: "(Ljava/lang/Object;)Z",
        handler: deque_offer_last,
    },
    MethodSpec {
        name: "offerFirst",
        proto: "(Ljava/lang/Object;)Z",
        handler: deque_offer_first,
    },
    MethodSpec {
        name: "offerLast",
        proto: "(Ljava/lang/Object;)Z",
        handler: deque_offer_last,
    },
    MethodSpec {
        name: "push",
        proto: "(Ljava/lang/Object;)V",
        handler: deque_add_first,
    },
    MethodSpec {
        name: "getFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "getLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_last,
    },
    MethodSpec {
        name: "peek",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_first,
    },
    MethodSpec {
        name: "peekFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_first,
    },
    MethodSpec {
        name: "peekLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_peek_last,
    },
    MethodSpec {
        name: "element",
        proto: "()Ljava/lang/Object;",
        handler: deque_get_first,
    },
    MethodSpec {
        name: "poll",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_first,
    },
    MethodSpec {
        name: "pollFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_first,
    },
    MethodSpec {
        name: "pollLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_poll_last,
    },
    MethodSpec {
        name: "pop",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "remove",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "removeFirst",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_first,
    },
    MethodSpec {
        name: "removeLast",
        proto: "()Ljava/lang/Object;",
        handler: deque_remove_last,
    },
    MethodSpec {
        name: "remove",
        proto: "(Ljava/lang/Object;)Z",
        handler: collection_remove,
    },
    MethodSpec {
        name: "size",
        proto: "()I",
        handler: list_size,
    },
    MethodSpec {
        name: "isEmpty",
        proto: "()Z",
        handler: list_is_empty,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: list_clear,
    },
    MethodSpec {
        name: "iterator",
        proto: "()Ljava/util/Iterator;",
        handler: list_iterator,
    },
    MethodSpec {
        name: "descendingIterator",
        proto: "()Ljava/util/Iterator;",
        handler: array_deque_descending_iterator,
    },
];

// cite: libcore Deque.java#Deque
// cite: libcore ArrayDeque.java#ArrayDeque
// cite: libcore PriorityQueue.java#PriorityQueue
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/RandomAccess;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Iterator;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ITERATOR_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/ListIterator;",
        superclass: None,
        interfaces: &["Ljava/util/Iterator;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LIST_ITERATOR_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Collection;",
        superclass: None,
        interfaces: &["Ljava/lang/Iterable;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: COLLECTION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/AbstractCollection;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/Collection;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ABSTRACT_COLLECTION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/List;",
        superclass: None,
        interfaces: &["Ljava/util/Collection;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LIST_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/AbstractList;",
        superclass: Some("Ljava/util/AbstractCollection;"),
        interfaces: &["Ljava/util/List;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ABSTRACT_LIST_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/ArrayList;",
        superclass: Some("Ljava/util/AbstractList;"),
        interfaces: &[
            "Ljava/util/List;",
            "Ljava/util/RandomAccess;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ARRAY_LIST_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Vector;",
        superclass: Some("Ljava/util/AbstractList;"),
        interfaces: &[
            "Ljava/util/List;",
            "Ljava/util/RandomAccess;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: VECTOR_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/AbstractSequentialList;",
        superclass: Some("Ljava/util/AbstractList;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/LinkedList;",
        superclass: Some("Ljava/util/AbstractSequentialList;"),
        interfaces: &[
            "Ljava/util/List;",
            "Ljava/util/Deque;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LINKED_LIST_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Arrays$ArrayList;",
        superclass: Some("Ljava/util/AbstractList;"),
        interfaces: &[
            "Ljava/util/List;",
            "Ljava/util/RandomAccess;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/CopyOnWriteArrayList;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/util/List;",
            "Ljava/util/RandomAccess;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: COPY_ON_WRITE_ARRAY_LIST_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Set;",
        superclass: None,
        interfaces: &["Ljava/util/Collection;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/AbstractSet;",
        superclass: Some("Ljava/util/AbstractCollection;"),
        interfaces: &["Ljava/util/Set;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ABSTRACT_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/SortedSet;",
        superclass: None,
        interfaces: &["Ljava/util/Set;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/NavigableSet;",
        superclass: None,
        interfaces: &["Ljava/util/SortedSet;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/HashSet;",
        superclass: Some("Ljava/util/AbstractSet;"),
        interfaces: &[
            "Ljava/util/Set;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: HASH_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/LinkedHashSet;",
        superclass: Some("Ljava/util/HashSet;"),
        interfaces: &[
            "Ljava/util/Set;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: HASH_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/EnumSet;",
        superclass: Some("Ljava/util/AbstractSet;"),
        interfaces: &["Ljava/lang/Cloneable;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ENUM_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/RegularEnumSet;",
        superclass: Some("Ljava/util/EnumSet;"),
        interfaces: &[],
        modifiers: 0,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: HASH_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/TreeSet;",
        superclass: Some("Ljava/util/AbstractSet;"),
        interfaces: &[
            "Ljava/util/NavigableSet;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: TREE_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/CopyOnWriteArraySet;",
        superclass: Some("Ljava/util/AbstractSet;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: COPY_ON_WRITE_ARRAY_SET_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Queue;",
        superclass: None,
        interfaces: &["Ljava/util/Collection;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Queue.java#add, offer, poll, peek, remove
            MethodSpec {
                name: "add",
                proto: "(Ljava/lang/Object;)Z",
                handler: list_add,
            },
            MethodSpec {
                name: "offer",
                proto: "(Ljava/lang/Object;)Z",
                handler: list_add,
            },
            MethodSpec {
                name: "poll",
                proto: "()Ljava/lang/Object;",
                handler: queue_poll_dispatch,
            },
            MethodSpec {
                name: "remove",
                proto: "()Ljava/lang/Object;",
                handler: abstract_queue_remove,
            },
            MethodSpec {
                name: "peek",
                proto: "()Ljava/lang/Object;",
                handler: queue_peek_dispatch,
            },
            MethodSpec {
                name: "element",
                proto: "()Ljava/lang/Object;",
                handler: abstract_queue_element,
            },
            MethodSpec {
                name: "isEmpty",
                proto: "()Z",
                handler: list_is_empty,
            },
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: list_size,
            },
            MethodSpec {
                name: "iterator",
                proto: "()Ljava/util/Iterator;",
                handler: list_iterator,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/AbstractQueue;",
        superclass: Some("Ljava/util/AbstractCollection;"),
        interfaces: &["Ljava/util/Queue;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AbstractQueue.java#remove, element
            MethodSpec {
                name: "remove",
                proto: "()Ljava/lang/Object;",
                handler: abstract_queue_remove,
            },
            MethodSpec {
                name: "element",
                proto: "()Ljava/lang/Object;",
                handler: abstract_queue_element,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/Deque;",
        superclass: None,
        interfaces: &["Ljava/util/Queue;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: DEQUE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/ArrayDeque;",
        superclass: Some("Ljava/util/AbstractCollection;"),
        interfaces: &[
            "Ljava/util/Deque;",
            "Ljava/lang/Cloneable;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ARRAY_DEQUE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/PriorityQueue;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: PRIORITY_QUEUE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: DESCENDING_SET,
        superclass: Some("Ljava/util/AbstractSet;"),
        interfaces: &["Ljava/util/NavigableSet;"],
        modifiers: 0,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore TreeMap.java#DescendingSubMap, descendingKeyIterator
            MethodSpec {
                name: "iterator",
                proto: "()Ljava/util/Iterator;",
                handler: descending_set_iterator,
            },
        ],
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn empty_iterator() -> DexValue {
    DexValue::Reference(std::rc::Rc::from("Ljava/util/Iterator;.empty"))
}

fn iterator_has_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .iterator_has_next(call.invocation())
        .map(DexExecutionResult::Int))
}

fn iterator_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .iterator_next(invocation)
        .map(DexExecutionResult::Value))
}

fn iterator_has_previous(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .iterator_has_previous(call.invocation())
        .map(DexExecutionResult::Int))
}

fn iterator_next_index(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .iterator_next_index(call.invocation())
        .map(DexExecutionResult::Int))
}

fn iterator_previous(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .iterator_previous(invocation)
        .map(DexExecutionResult::Value))
}

fn iterator_remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().iterator_remove(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn collection_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().add_collection_value(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn collection_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractCollection.java#isEmpty
    call.vm()
        .collection_is_empty_result(call.invocation(), call.depth())
}

fn collection_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractList.java#iterator, Itr
    let Some(invocation) = call.invocation() else {
        return Ok(Some(DexExecutionResult::Value(empty_iterator())));
    };
    Ok(call
        .vm()
        .collection_iterator(&invocation.arguments[0])
        .or_else(|| call.vm().abstract_list_snapshot_iterator(invocation))
        .map(DexExecutionResult::Value))
}

fn collection_remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_collection_value(invocation)
        .map(DexExecutionResult::Int))
}

fn collection_remove_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_all_collection_values(invocation)
        .map(DexExecutionResult::Int))
}

fn collection_retain_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractCollection.java#retainAll
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .retain_all_collection_values(invocation)
        .map(DexExecutionResult::Int))
}

fn collection_contains_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [_, other] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    for value in call
        .vm()
        .collection_values_by_contract(other, call.depth() + 1)?
    {
        let mut contains = invocation.clone();
        contains.arguments[1] = value;
        if call
            .vm()
            .java_collection_contains_value(&contains, call.depth() + 1)?
            == 0
        {
            return Ok(Some(DexExecutionResult::Int(0)));
        }
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn collection_to_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .array_list_to_array(invocation)
        .map(DexExecutionResult::Value))
}

fn init_empty_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_empty_list(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn init_array_list_from_collection(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .initialize_array_list_from_collection(invocation)
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn list_or_snapshot_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractList.java#iterator, Itr
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_iterator(invocation)
        .or_else(|| call.vm().abstract_list_snapshot_iterator(invocation))
        .map(DexExecutionResult::Value))
}

fn list_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_iterator(invocation)
        .map(DexExecutionResult::Value))
}

fn list_iterator_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_iterator_at(invocation)
        .map(DexExecutionResult::Value))
}

fn list_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .list_size(call.invocation())
        .map(DexExecutionResult::Int))
}

fn list_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .list_is_empty(call.invocation())
        .map(DexExecutionResult::Int))
}

fn concrete_list_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .concrete_list_size(call.invocation())
        .map(DexExecutionResult::Int))
}

fn concrete_list_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .concrete_list_is_empty(call.invocation())
        .map(DexExecutionResult::Int))
}

fn list_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_array_list_value(invocation)
        .map(DexExecutionResult::Value))
}

fn list_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .set_array_list_value(invocation)
        .map(DexExecutionResult::Value))
}

fn list_contains(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_contains(invocation)
        .map(DexExecutionResult::Int))
}

fn list_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().add_array_list_value(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn list_add_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().add_array_list_value_at(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn list_sub_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .array_list_sub_list(invocation)
        .map(DexExecutionResult::Value))
}

fn list_index_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_index_of(invocation)
        .map(DexExecutionResult::Int))
}

fn list_last_index_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractList.java#lastIndexOf
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .list_last_index_of(invocation)
        .map(DexExecutionResult::Int))
}

fn list_remove_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_array_list_value(invocation)
        .map(DexExecutionResult::Value))
}

fn array_list_ensure_capacity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn list_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().clear_list(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Collection.java#addAll
// cite: libcore Deque.java#addAll
fn collection_add_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let changed = call
        .vm()
        .add_all_collection_values(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Int(changed)))
}

// cite: libcore EnumSet.java#noneOf, of
const ENUM_SET_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "noneOf",
        proto: "(Ljava/lang/Class;)Ljava/util/EnumSet;",
        handler: enum_set_none_of,
    },
    MethodSpec {
        name: "of",
        proto: "(Ljava/lang/Enum;)Ljava/util/EnumSet;",
        handler: enum_set_of,
    },
];

fn enum_set_none_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let set = call.alloc_object("Ljava/util/RegularEnumSet;");
    let key = call.value_identity_key(&set);
    call.collections_mut().list_entries.insert(key, Vec::new());
    Ok(Some(DexExecutionResult::Value(set)))
}

fn enum_set_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(element) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if matches!(element, DexValue::Null) {
        return Ok(None);
    }
    let set = call.alloc_object("Ljava/util/RegularEnumSet;");
    let key = call.value_identity_key(&set);
    call.collections_mut()
        .list_entries
        .insert(key, vec![element]);
    Ok(Some(DexExecutionResult::Value(set)))
}

fn init_empty_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_empty_set(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn init_empty_set_with_capacity(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call
            .vm()
            .initialize_empty_set_with_capacity(invocation)
            .is_none()
        {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn init_tree_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_tree_set(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore TreeSet.java#TreeSet
fn init_tree_set_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [set, _] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let mut empty = invocation.clone();
    empty.arguments = std::iter::once(set.clone()).collect();
    if call.vm().initialize_tree_set(&empty).is_none() {
        return Ok(None);
    }
    Ok(call
        .vm()
        .java_add_all_set_values(invocation, 0)
        .ok()
        .map(|_| DexExecutionResult::Void))
}

const DESCENDING_SET: &str = "Ljava/util/TreeSet$DescendingSet;";

pub(crate) fn descending_source_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: DESCENDING_SET.to_owned(),
        type_descriptor: "Ljava/util/TreeSet;".to_owned(),
        name: "source".to_owned(),
    }
}

// cite: libcore TreeSet.java#descendingSet
fn tree_set_descending_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(source) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let view = call.alloc_object(DESCENDING_SET);
    call.write_field(&view, &descending_source_field(), source);
    Ok(Some(DexExecutionResult::Value(view)))
}

// cite: libcore TreeMap.java#descendingKeyIterator
fn descending_set_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(view) = call.arg(0) else {
        return Ok(None);
    };
    let Some(source) = call.read_field(view, &descending_source_field()) else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    let mut values = call.vm().collection_values_by_contract(&source, depth)?;
    values.reverse();
    let list = call.alloc_object("Ljava/util/ArrayList;");
    call.collections_mut()
        .list_entries
        .insert_value(&list, values);
    let invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: Default::default(),
        arguments: smallvec::smallvec![list],
    };
    Ok(call
        .vm()
        .set_iterator(Some(&invocation))
        .map(DexExecutionResult::Value))
}

fn tree_set_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .tree_set_first(invocation)
        .map(DexExecutionResult::Value))
}

fn set_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .set_iterator(call.invocation())
        .map(DexExecutionResult::Value))
}

fn set_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .set_size(call.invocation())
        .map(DexExecutionResult::Int))
}

fn set_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .set_size(call.invocation())
        .map(|size| DexExecutionResult::Int(i32::from(size == 0))))
}

fn set_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_set_value(invocation)
        .map(DexExecutionResult::Int))
}

fn set_add_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .java_add_all_set_values(invocation, 0)
        .ok()
        .map(DexExecutionResult::Int))
}

fn init_array_deque(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_empty_list(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn array_deque_offer_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ArrayDeque.java#offer, offerLast, add, addLast
    deque_offer_last(call)
}

fn array_deque_add_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ArrayDeque.java#addLast
    deque_add_last(call)
}

fn array_deque_descending_iterator(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ArrayDeque.java#descendingIterator
    let Some(invocation) = call.invocation() else {
        return Ok(Some(DexExecutionResult::Value(empty_iterator())));
    };
    Ok(call
        .vm()
        .collection_descending_iterator(&invocation.arguments[0])
        .map(DexExecutionResult::Value))
}

fn init_priority_queue(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_priority_queue(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn priority_queue_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(
        invocation.arguments.get(1),
        Some(DexValue::Null | DexValue::Int(0))
    ) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    Ok(call
        .vm()
        .priority_queue_add(invocation)
        .map(DexExecutionResult::Int))
}

// cite: libcore PriorityQueue.java#poll
fn priority_queue_poll(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let depth = call.depth() + 1;
    let value = call.vm().priority_queue_poll(&receiver, depth)?;
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: libcore PriorityQueue.java#peek
fn priority_queue_peek(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let depth = call.depth() + 1;
    let value = call.vm().priority_queue_peek(&receiver, depth)?;
    Ok(Some(DexExecutionResult::Value(value)))
}

fn invoke_queue_noarg_method(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    method_name: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some(class_descriptor) = call.value_class_descriptor(receiver).map(str::to_owned) else {
        return Ok(None);
    };
    let proto = crate::dex::DexProto {
        shorty: "L".to_owned(),
        return_type: "Ljava/lang/Object;".to_owned(),
        parameters: Vec::new(),
    };
    let method = crate::dex::DexMethodId {
        class_descriptor: class_descriptor.clone(),
        name: method_name.to_owned(),
        proto: proto.clone(),
    };
    let resolved = match call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&class_descriptor, &method)?
    {
        Some(resolved) => Some(resolved),
        None => call
            .vm()
            .resolve_interface_method_in_class_hierarchy(&class_descriptor, &method)?,
    };
    let depth = call.depth() + 1;
    if let Some(resolved) = resolved {
        let result = call
            .vm()
            .execute_method(None, &resolved, Some(&[receiver.clone()]), depth)?;
        return Ok(Some(result));
    }
    if let Some((owner, _)) = crate::framework::FrameworkRegistry::global().resolve_method_owner(
        &class_descriptor,
        method_name,
        "()Ljava/lang/Object;",
    ) {
        if owner != "Ljava/util/Queue;" && owner != "Ljava/util/AbstractQueue;" {
            let target = crate::dex::DexMethodId {
                class_descriptor: owner.to_owned(),
                name: method_name.to_owned(),
                proto,
            };
            let invocation = crate::dex_interpreter::DexInvocation {
                kind: crate::dex_interpreter::DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: smallvec::SmallVec::new(),
                arguments: smallvec::smallvec![receiver.clone()],
            };
            if let Some(result) = call.vm().invoke_registered_framework_method(
                &target,
                Some(&invocation),
                depth,
                None,
            )? {
                return Ok(Some(result));
            }
        }
    }
    Ok(None)
}

// cite: libcore Queue.java#poll
fn queue_poll_dispatch(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if let Some(result) = invoke_queue_noarg_method(call, &receiver, "poll")? {
        return Ok(Some(result));
    }
    deque_poll_first(call)
}

// cite: libcore Queue.java#peek
fn queue_peek_dispatch(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if let Some(result) = invoke_queue_noarg_method(call, &receiver, "peek")? {
        return Ok(Some(result));
    }
    deque_peek_first(call)
}

// cite: libcore AbstractQueue.java#remove
fn abstract_queue_remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let result = match invoke_queue_noarg_method(call, &receiver, "poll")? {
        Some(result) => result,
        None => match deque_poll_first(call)? {
            Some(result) => result,
            None => return Ok(None),
        },
    };
    match result {
        DexExecutionResult::Value(DexValue::Null | DexValue::Int(0)) => {
            let ex = call.alloc_object("Ljava/util/NoSuchElementException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
        other => Ok(Some(other)),
    }
}

// cite: libcore AbstractQueue.java#element
fn abstract_queue_element(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if matches!(receiver, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let result = match invoke_queue_noarg_method(call, &receiver, "peek")? {
        Some(result) => result,
        None => match deque_peek_first(call)? {
            Some(result) => result,
            None => return Ok(None),
        },
    };
    match result {
        DexExecutionResult::Value(DexValue::Null | DexValue::Int(0)) => {
            let ex = call.alloc_object("Ljava/util/NoSuchElementException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
        other => Ok(Some(other)),
    }
}

fn priority_queue_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(Some(DexExecutionResult::Value(empty_iterator())));
    };
    Ok(call
        .vm()
        .collection_iterator(&invocation.arguments[0])
        .map(DexExecutionResult::Value))
}

// cite: libcore Vector.java#Vector
fn init_vector_with_capacity_increment(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(initial_capacity), DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if *initial_capacity < 0 {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let key = call.value_identity_key(receiver);
    call.collections_mut().list_entries.insert(key, Vec::new());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Vector.java#addElement
// cite: libcore LinkedList.java#addLast
fn vector_add_element(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .push(value.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Vector.java#setElementAt
fn vector_set_element_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let entries = collections.list_entries.entry(key).or_default();
    let Ok(idx) = usize::try_from(*index) else {
        drop(collections);
        let ex = call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    if idx >= entries.len() {
        drop(collections);
        let ex = call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    entries[idx] = value.clone();
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Vector.java#removeElementAt
fn vector_remove_element_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let entries = collections.list_entries.entry(key).or_default();
    let Ok(idx) = usize::try_from(*index) else {
        drop(collections);
        let ex = call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    if idx >= entries.len() {
        drop(collections);
        let ex = call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    entries.remove(idx);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Vector.java#copyInto
fn vector_copy_into(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dest_array]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(dest_array, DexValue::Null) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some(dest_len) = call.vm().array_len(dest_array) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let values = call
        .collections()
        .list_entries
        .get(&key)
        .cloned()
        .unwrap_or_default();
    if values.len() > dest_len {
        let ex = call.alloc_object("Ljava/lang/IndexOutOfBoundsException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    for (idx, value) in values.into_iter().enumerate() {
        call.vm().array_set(dest_array, idx, value);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Vector.java#toArray
// cite: libcore LinkedList.java#toArray
fn collection_to_object_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    let values = call.vm().collection_values_by_contract(receiver, depth)?;
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[Ljava/lang/Object;", values),
    )))
}

fn list_to_object_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let values = call
        .collections()
        .list_entries
        .get(&key)
        .cloned()
        .unwrap_or_default();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[Ljava/lang/Object;", values),
    )))
}

fn deque_forbids_null(call: &FrameworkCall<'_>, receiver: &DexValue) -> bool {
    call.value_class_descriptor(receiver).is_some_and(|desc| {
        call.vm()
            .descriptor_matches_type(desc, "Ljava/util/ArrayDeque;")
    })
}

// cite: libcore LinkedList.java#addFirst, push
// cite: libcore ArrayDeque.java#addFirst, push
fn deque_add_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(value, DexValue::Null) && deque_forbids_null(call, receiver) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let key = call.value_identity_key(receiver);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .insert(0, value.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore LinkedList.java#offerFirst
// cite: libcore ArrayDeque.java#offerFirst
fn deque_offer_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(value, DexValue::Null) && deque_forbids_null(call, receiver) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let key = call.value_identity_key(receiver);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .insert(0, value.clone());
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: libcore LinkedList.java#addLast
// cite: libcore ArrayDeque.java#addLast
fn deque_add_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(value, DexValue::Null) && deque_forbids_null(call, receiver) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let key = call.value_identity_key(receiver);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .push(value.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore LinkedList.java#offer, offerLast
// cite: libcore ArrayDeque.java#offer, offerLast
fn deque_offer_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(value, DexValue::Null) && deque_forbids_null(call, receiver) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let key = call.value_identity_key(receiver);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .push(value.clone());
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: libcore LinkedList.java#getFirst, element
// cite: libcore Vector.java#firstElement
fn deque_get_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let first = call
        .collections()
        .list_entries
        .get(&key)
        .and_then(|v| v.first().cloned());
    match first {
        Some(value) => Ok(Some(DexExecutionResult::Value(value))),
        None => {
            let ex = call.alloc_object("Ljava/util/NoSuchElementException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
    }
}

// cite: libcore LinkedList.java#getLast
// cite: libcore Vector.java#lastElement
fn deque_get_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let last = call
        .collections()
        .list_entries
        .get(&key)
        .and_then(|v| v.last().cloned());
    match last {
        Some(value) => Ok(Some(DexExecutionResult::Value(value))),
        None => {
            let ex = call.alloc_object("Ljava/util/NoSuchElementException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
    }
}

// cite: libcore LinkedList.java#peek, peekFirst
fn deque_peek_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let first = call
        .collections()
        .list_entries
        .get(&key)
        .and_then(|v| v.first().cloned())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(first)))
}

// cite: libcore LinkedList.java#peekLast
fn deque_peek_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let last = call
        .collections()
        .list_entries
        .get(&key)
        .and_then(|v| v.last().cloned())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(last)))
}

// cite: libcore LinkedList.java#poll, pollFirst
fn deque_poll_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let value = collections
        .list_entries
        .get_mut(&key)
        .and_then(|v| (!v.is_empty()).then(|| v.remove(0)))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: libcore LinkedList.java#pollLast
fn deque_poll_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let value = collections
        .list_entries
        .get_mut(&key)
        .and_then(Vec::pop)
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: libcore LinkedList.java#remove, removeFirst, pop
fn deque_remove_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let value = call
        .collections_mut()
        .list_entries
        .get_mut(&key)
        .and_then(|v| (!v.is_empty()).then(|| v.remove(0)));
    match value {
        Some(item) => Ok(Some(DexExecutionResult::Value(item))),
        None => {
            let ex = call.alloc_object("Ljava/util/NoSuchElementException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
    }
}

// cite: libcore LinkedList.java#removeLast
fn deque_remove_last(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let value = call
        .collections_mut()
        .list_entries
        .get_mut(&key)
        .and_then(Vec::pop);
    match value {
        Some(item) => Ok(Some(DexExecutionResult::Value(item))),
        None => {
            let ex = call.alloc_object("Ljava/util/NoSuchElementException;");
            Ok(Some(DexExecutionResult::Throw(ex)))
        }
    }
}
