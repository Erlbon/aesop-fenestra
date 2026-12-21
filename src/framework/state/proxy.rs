use std::collections::HashMap;

#[derive(Debug, Default)]
pub(crate) struct ProxyState {
    pub(crate) interfaces_by_class: HashMap<String, Vec<String>>,
    pub(crate) class_by_interfaces: HashMap<Vec<String>, String>,
}

impl ProxyState {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}
