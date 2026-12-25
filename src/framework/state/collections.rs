use crate::framework::reachability::Pass;
use std::collections::HashMap;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

pub(crate) struct Inflating {
    pub(crate) stream: flate2::Decompress,
    pub(crate) zlib_header: bool,
    pub(crate) adler: u32,
    pub(crate) first_byte: u8,
    pub(crate) dictionary: InflatingDictionary,
}

pub(crate) enum InflatingDictionary {
    Unused,
    ReadingId(Vec<u8>),
    Wanted,
    Given,
    ReadingChecksum(Vec<u8>),
    Finished,
}

pub(crate) struct Deflating {
    pub(crate) stream: flate2::Compress,
    pub(crate) level: flate2::Compression,
    pub(crate) zlib_header: bool,
    pub(crate) adler: u32,
    pub(crate) dictionary: Vec<u8>,
    pub(crate) own_header: bool,
    pub(crate) waiting: Vec<u8>,
    pub(crate) ended: bool,
}

pub(crate) struct ZipContents {
    pub(crate) bytes: Vec<u8>,
    pub(crate) comment: Vec<u8>,
    pub(crate) members: Vec<ZipMember>,
    pub(crate) by_name: HashMap<Vec<u8>, usize>,
}

pub(crate) struct ZipMember {
    pub(crate) header: usize,
    pub(crate) data: usize,
    pub(crate) size: u64,
    pub(crate) compressed_size: u64,
}

pub(crate) struct CollectionState {
    pub(crate) sparse_array_entries: ObjectMap<Vec<(i32, DexValue)>>,
    pub(crate) long_sparse_array_entries: ObjectMap<Vec<(i64, DexValue)>>,
    pub(crate) json_entries: HashMap<(String, String), DexValue>,
    pub(crate) json_array_entries: ObjectMap<Vec<DexValue>>,
    pub(crate) bundle_entries: HashMap<(String, String), DexValue>,
    pub(crate) content_values_entries: HashMap<(String, String), DexValue>,
    pub(crate) inflaters: HashMap<i64, Inflating>,
    pub(crate) deflaters: HashMap<i64, Deflating>,
    pub(crate) zip_files: HashMap<i64, ZipContents>,
    pub(crate) zip_entries: HashMap<i64, (i64, usize)>,
    pub(crate) digest_buffers: HashMap<String, Vec<u8>>,
    pub(crate) weak_reference_values: ObjectMap<DexValue>,
    pub(crate) condition_waiters: HashMap<String, Vec<DexValue>>,
}

impl CollectionState {
    pub(crate) fn new() -> Self {
        Self {
            sparse_array_entries: ObjectMap::default(),
            long_sparse_array_entries: ObjectMap::default(),
            json_entries: HashMap::new(),
            json_array_entries: ObjectMap::default(),
            bundle_entries: HashMap::new(),
            content_values_entries: HashMap::new(),
            inflaters: HashMap::new(),
            deflaters: HashMap::new(),
            zip_files: HashMap::new(),
            zip_entries: HashMap::new(),
            digest_buffers: HashMap::new(),
            weak_reference_values: ObjectMap::default(),
            condition_waiters: HashMap::new(),
        }
    }
}

impl CollectionState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            sparse_array_entries,
            long_sparse_array_entries,
            json_entries,
            json_array_entries,
            bundle_entries,
            content_values_entries,
            inflaters: _,
            deflaters: _,
            zip_files: _,
            zip_entries: _,
            digest_buffers,
            weak_reference_values,
            condition_waiters,
        } = self;
        pass.owned_objects(sparse_array_entries);
        pass.owned_objects(long_sparse_array_entries);
        pass.owned(json_entries);
        pass.owned_objects(json_array_entries);
        pass.owned(bundle_entries);
        pass.owned(content_values_entries);
        pass.owned_plain(digest_buffers);
        pass.weak_references(weak_reference_values);
        pass.owned(condition_waiters);
    }
}
