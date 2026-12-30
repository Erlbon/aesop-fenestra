use std::collections::BTreeMap;
use std::fs::File;
use std::sync::{Mutex, MutexGuard, PoisonError};

const FIRST_DESCRIPTOR: i32 = 3;

static DESCRIPTORS: Mutex<BTreeMap<i32, File>> = Mutex::new(BTreeMap::new());

fn descriptors() -> MutexGuard<'static, BTreeMap<i32, File>> {
    DESCRIPTORS.lock().unwrap_or_else(PoisonError::into_inner)
}

// cite: frameworks-base ParcelFileDescriptor.java#getFd
pub(crate) fn add(file: File) -> i32 {
    let mut open = descriptors();
    let descriptor = (FIRST_DESCRIPTOR..)
        .find(|candidate| !open.contains_key(candidate))
        .unwrap_or(FIRST_DESCRIPTOR);
    open.insert(descriptor, file);
    descriptor
}

// cite: frameworks-base ParcelFileDescriptor.java#close
pub(crate) fn close(descriptor: i32) {
    descriptors().remove(&descriptor);
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) fn with<T>(descriptor: i32, use_file: impl FnOnce(&File) -> T) -> Option<T> {
    descriptors().get(&descriptor).map(use_file)
}
