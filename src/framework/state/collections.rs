use std::collections::HashMap;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

pub(crate) struct InflaterState {
    pub(crate) decompress: flate2::Decompress,
    pub(crate) input: Vec<u8>,
    pub(crate) consumed: usize,
    pub(crate) finished: bool,
    pub(crate) output_pending: bool,
}

pub(crate) struct CollectionState {
    pub(crate) sparse_array_entries: ObjectMap<Vec<(i32, DexValue)>>,
    pub(crate) json_entries: HashMap<(String, String), DexValue>,
    pub(crate) json_array_entries: ObjectMap<Vec<DexValue>>,
    pub(crate) bundle_entries: HashMap<(String, String), DexValue>,
    pub(crate) content_values_entries: HashMap<(String, String), DexValue>,
    pub(crate) inflaters: HashMap<String, InflaterState>,
    pub(crate) digest_buffers: HashMap<String, Vec<u8>>,
    pub(crate) weak_reference_values: ObjectMap<DexValue>,
    pub(crate) condition_waiters: HashMap<String, Vec<DexValue>>,
}

impl CollectionState {
    pub(crate) fn new() -> Self {
        Self {
            sparse_array_entries: ObjectMap::default(),
            json_entries: HashMap::new(),
            json_array_entries: ObjectMap::default(),
            bundle_entries: HashMap::new(),
            content_values_entries: HashMap::new(),
            inflaters: HashMap::new(),
            digest_buffers: HashMap::new(),
            weak_reference_values: ObjectMap::default(),
            condition_waiters: HashMap::new(),
        }
    }
}
