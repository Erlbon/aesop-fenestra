use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use crate::fxhash::FxHashMap;

thread_local! {
    static COLLECTED: RefCell<FxHashMap<u64, Rc<str>>> = RefCell::new(FxHashMap::default());
}

#[inline]
pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("AESOP_FENESTRA_GC_CHECK").is_some())
}

pub(crate) fn first_generation() -> u32 {
    static PROGRAMS: AtomicU32 = AtomicU32::new(0);
    if enabled() {
        PROGRAMS.fetch_add(1, Ordering::Relaxed)
    } else {
        0
    }
}

#[inline]
pub(crate) fn assert_not_collected(number: u64) {
    if enabled() {
        assert_not_recorded(number);
    }
}

#[cold]
#[track_caller]
fn assert_not_recorded(number: u64) {
    COLLECTED.with_borrow(|collected| {
        if let Some(class_descriptor) = collected.get(&number) {
            panic!("object {number} of class {class_descriptor} was used after it was collected");
        }
    });
}

pub(crate) fn record_collected(number: u64, class_descriptor: Option<Rc<str>>) {
    COLLECTED.with_borrow_mut(|collected| {
        collected.insert(
            number,
            class_descriptor.unwrap_or_else(|| Rc::from("unknown")),
        );
    });
}
