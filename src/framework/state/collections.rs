use crate::framework::reachability::{holds, holds_nothing, Holds, Pass};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

#[derive(Debug, Clone)]
pub(crate) enum StreamSource {
    ArraySlice {
        array: DexValue,
        start: usize,
        end: usize,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum StreamStageOp {
    Map(DexValue),
    Filter(DexValue),
}

#[derive(Debug, Clone)]
pub(crate) struct StreamPipelineShared {
    pub(crate) source: StreamSource,
    pub(crate) consumed_or_closed: Rc<Cell<bool>>,
}

#[derive(Debug, Clone)]
pub(crate) struct StreamStageState {
    pub(crate) shared: StreamPipelineShared,
    pub(crate) ops: Vec<StreamStageOp>,
    pub(crate) linked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeSubList {
    pub(crate) parent_key: String,
    pub(crate) from_index: usize,
    pub(crate) to_index: usize,
}

pub(crate) struct InflaterState {
    pub(crate) decompress: flate2::Decompress,
    pub(crate) input: Vec<u8>,
    pub(crate) consumed: usize,
    pub(crate) finished: bool,
    pub(crate) output_pending: bool,
}

pub(crate) struct CollectionState {
    pub(crate) map_entries: ObjectMap<super::OrderedEntries>,
    pub(crate) map_entry_objects: HashMap<String, (DexValue, DexValue)>,
    pub(crate) list_entries: ObjectMap<Vec<DexValue>>,
    pub(crate) list_sub_lists: ObjectMap<RuntimeSubList>,
    pub(crate) tree_set_comparators: HashMap<String, DexValue>,
    pub(crate) iterator_entries: HashMap<String, Vec<DexValue>>,
    pub(crate) iterator_positions: HashMap<String, usize>,
    pub(crate) iterator_sources: HashMap<String, String>,
    pub(crate) iterator_last_returned_indices: HashMap<String, usize>,
    pub(crate) sparse_array_entries: ObjectMap<Vec<(i32, DexValue)>>,
    pub(crate) long_sparse_array_entries: ObjectMap<Vec<(i64, DexValue)>>,
    pub(crate) json_entries: HashMap<(String, String), DexValue>,
    pub(crate) bundle_entries: HashMap<(String, String), DexValue>,
    pub(crate) content_values_entries: HashMap<(String, String), DexValue>,
    pub(crate) random_seeds: HashMap<String, i64>,
    pub(crate) inflaters: HashMap<String, InflaterState>,
    pub(crate) digest_buffers: HashMap<String, Vec<u8>>,
    pub(crate) atomic_boolean_values: ObjectMap<i32>,
    pub(crate) atomic_integer_values: ObjectMap<i32>,
    pub(crate) atomic_reference_values: ObjectMap<DexValue>,
    pub(crate) weak_reference_values: ObjectMap<DexValue>,
    pub(crate) condition_waiters: HashMap<String, Vec<DexValue>>,
    pub(crate) stream_entries: ObjectMap<StreamStageState>,
}

pub(crate) const EMPTY_LIST_REFERENCE: &str = "Ljava/util/List;:collections:emptyList";
pub(crate) const EMPTY_SET_REFERENCE: &str = "Ljava/util/Set;:collections:emptySet";
pub(crate) const EMPTY_MAP_REFERENCE: &str = "Ljava/util/Map;:collections:emptyMap";

impl CollectionState {
    pub(crate) fn new() -> Self {
        let mut state = Self::empty();
        // cite: libcore Collections.java#EMPTY_LIST, EMPTY_SET, emptyList, emptySet
        // The canonical immutable empty List/Set that `Collections.EMPTY_LIST` and
        // `EMPTY_SET` (inlined by R8 from emptyList()/emptySet()) read as static fields.
        for reference in [EMPTY_LIST_REFERENCE, EMPTY_SET_REFERENCE] {
            let value = DexValue::Reference(std::rc::Rc::from(reference));
            state.list_entries.insert_value(&value, Vec::new());
        }
        state
    }

    fn empty() -> Self {
        Self {
            map_entries: ObjectMap::default(),
            map_entry_objects: HashMap::new(),
            list_entries: ObjectMap::default(),
            list_sub_lists: ObjectMap::default(),
            tree_set_comparators: HashMap::new(),
            iterator_entries: HashMap::new(),
            iterator_positions: HashMap::new(),
            iterator_sources: HashMap::new(),
            iterator_last_returned_indices: HashMap::new(),
            sparse_array_entries: ObjectMap::default(),
            long_sparse_array_entries: ObjectMap::default(),
            json_entries: HashMap::new(),
            bundle_entries: HashMap::new(),
            content_values_entries: HashMap::new(),
            random_seeds: HashMap::new(),
            inflaters: HashMap::new(),
            digest_buffers: HashMap::new(),
            atomic_boolean_values: ObjectMap::default(),
            atomic_integer_values: ObjectMap::default(),
            atomic_reference_values: ObjectMap::default(),
            weak_reference_values: ObjectMap::default(),
            condition_waiters: HashMap::new(),
            stream_entries: ObjectMap::default(),
        }
    }
}

holds!(StreamPipelineShared { source, consumed_or_closed; });
holds!(StreamStageState { shared, ops; linked });
holds!(RuntimeSubList { parent_key; from_index, to_index });
holds_nothing!(Rc<Cell<bool>>);

impl Holds for StreamSource {
    fn held(&self, numbers: &mut Vec<u64>) {
        let Self::ArraySlice {
            array,
            start: _,
            end: _,
        } = self;
        array.held(numbers);
    }
}

impl Holds for StreamStageOp {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::Map(function) | Self::Filter(function) => function.held(numbers),
        }
    }
}

impl CollectionState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            map_entries,
            map_entry_objects,
            list_entries,
            list_sub_lists,
            tree_set_comparators,
            iterator_entries,
            iterator_positions,
            iterator_sources,
            iterator_last_returned_indices,
            sparse_array_entries,
            long_sparse_array_entries,
            json_entries,
            bundle_entries,
            content_values_entries,
            random_seeds,
            inflaters,
            digest_buffers,
            atomic_boolean_values,
            atomic_integer_values,
            atomic_reference_values,
            weak_reference_values,
            condition_waiters,
            stream_entries,
        } = self;
        pass.owned_objects(map_entries);
        pass.owned(map_entry_objects);
        pass.owned_objects(list_entries);
        pass.owned_objects(list_sub_lists);
        pass.owned(tree_set_comparators);
        pass.owned(iterator_entries);
        pass.owned_plain(iterator_positions);
        pass.owned(iterator_sources);
        pass.owned_plain(iterator_last_returned_indices);
        pass.owned_objects(sparse_array_entries);
        pass.owned_objects(long_sparse_array_entries);
        pass.owned(json_entries);
        pass.owned(bundle_entries);
        pass.owned(content_values_entries);
        pass.owned_plain(random_seeds);
        pass.owned_plain(inflaters);
        pass.owned_plain(digest_buffers);
        pass.owned_plain_objects(atomic_boolean_values);
        pass.owned_plain_objects(atomic_integer_values);
        pass.owned_objects(atomic_reference_values);
        pass.weak_references(weak_reference_values);
        pass.owned(condition_waiters);
        pass.owned_objects(stream_entries);
    }
}
