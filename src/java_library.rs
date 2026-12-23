use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::dex::{parse_dex_file, DexFile};

const FILE_NAME: &str = "java-library.dex";

fn library_path() -> PathBuf {
    env::var_os("AESOP_FENESTRA_JAVA_LIBRARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::current_exe()
                .expect("the running program should have a path")
                .with_file_name(FILE_NAME)
        })
}

pub(crate) fn dex_file() -> &'static Arc<DexFile> {
    static LIBRARY: OnceLock<Arc<DexFile>> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let path = library_path();
        let data = fs::read(&path).unwrap_or_else(|error| {
            panic!(
                "the Java library {} could not be read: {error}",
                path.display()
            )
        });
        Arc::new(parse_dex_file(FILE_NAME, data).unwrap_or_else(|error| {
            panic!("the Java library {} is not valid: {error}", path.display())
        }))
    })
}

pub(crate) fn has_class(class_descriptor: &str) -> bool {
    dex_file().find_class(class_descriptor).is_some()
}
