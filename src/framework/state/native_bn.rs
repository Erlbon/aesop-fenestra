use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct NativeBnState {
    pub(crate) last_handle: i64,
    pub(crate) numbers: HashMap<i64, Vec<u32>>,
}
