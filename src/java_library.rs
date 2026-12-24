use std::sync::{Arc, OnceLock};

use crate::dex::{parse_dex_file, DexFile};

const LIBRARY: &[u8] = include_bytes!("../java-library/classes.dex");

pub(crate) fn dex_file() -> &'static Arc<DexFile> {
    static PARSED: OnceLock<Arc<DexFile>> = OnceLock::new();
    PARSED.get_or_init(|| {
        Arc::new(
            parse_dex_file("java-library.dex", LIBRARY.to_vec())
                .unwrap_or_else(|error| panic!("the built-in Java library is not valid: {error}")),
        )
    })
}

pub(crate) fn has_class(class_descriptor: &str) -> bool {
    dex_file().find_class(class_descriptor).is_some()
}
