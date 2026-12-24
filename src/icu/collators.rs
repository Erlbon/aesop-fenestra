use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;

use super::locales::owned;
use super::{functions, wide, Functions, Handle, Object, ParseError};

const CACHE_LIMIT: usize = 16;
const DEFAULT_VALUE: i32 = -1;
const ATTRIBUTE_NORMALIZATION_MODE: i32 = 4;
const ATTRIBUTE_STRENGTH: i32 = 5;
const STRENGTH_TERTIARY: i32 = 2;
const NULL_ORDER: i32 = -1;

pub(crate) struct CollatorSettings<'a> {
    pub(crate) locale: &'a str,
    pub(crate) rules: &'a str,
    pub(crate) strength: i32,
    pub(crate) decomposition: i32,
}

type CacheKey = (String, String, i32, i32);

thread_local! {
    static OPENED: RefCell<HashMap<CacheKey, Object>> = RefCell::new(HashMap::new());
}

fn open(
    functions: &Functions,
    settings: &CollatorSettings,
    error: &mut ParseError,
) -> Option<Object> {
    let collator = if settings.rules.is_empty() {
        let locale = CString::new(settings.locale).ok()?;
        Object::open(functions.ucol_close, |status| unsafe {
            (functions.ucol_open)(locale.as_ptr(), status)
        })?
    } else {
        let rules = wide(settings.rules);
        Object::open(functions.ucol_close, |status| unsafe {
            (functions.ucol_openRules)(
                rules.as_ptr(),
                rules.len() as i32 - 1,
                DEFAULT_VALUE,
                STRENGTH_TERTIARY,
                error,
                status,
            )
        })?
    };
    set_attribute(functions, &collator, ATTRIBUTE_STRENGTH, settings.strength)?;
    set_attribute(
        functions,
        &collator,
        ATTRIBUTE_NORMALIZATION_MODE,
        settings.decomposition,
    )?;
    Some(collator)
}

fn set_attribute(
    functions: &Functions,
    collator: &Object,
    attribute: i32,
    value: i32,
) -> Option<()> {
    if value == DEFAULT_VALUE {
        return Some(());
    }
    let mut status = 0;
    unsafe { (functions.ucol_setAttribute)(collator.handle, attribute, value, &mut status) };
    (status <= 0).then_some(())
}

fn with_collator<T>(
    settings: &CollatorSettings,
    operate: impl FnOnce(&Functions, Handle) -> Option<T>,
) -> Option<T> {
    let functions = functions()?;
    let key = (
        settings.locale.to_owned(),
        settings.rules.to_owned(),
        settings.strength,
        settings.decomposition,
    );
    OPENED.with_borrow_mut(|opened| {
        if !opened.contains_key(&key) {
            if opened.len() >= CACHE_LIMIT {
                opened.clear();
            }
            opened.insert(
                key.clone(),
                open(functions, settings, &mut ParseError::default())?,
            );
        }
        operate(functions, opened[&key].handle)
    })
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn compare_strings(
    settings: &CollatorSettings,
    source: &str,
    target: &str,
) -> Option<i32> {
    let (source, target) = (utf16(source), utf16(target));
    with_collator(settings, |functions, handle| {
        Some(unsafe {
            (functions.ucol_strcoll)(
                handle,
                source.as_ptr(),
                source.len() as i32,
                target.as_ptr(),
                target.len() as i32,
            )
        })
    })
}

pub(crate) fn collation_key(settings: &CollatorSettings, source: &str) -> Option<Vec<u8>> {
    let source = utf16(source);
    with_collator(settings, |functions, handle| {
        let length = unsafe {
            (functions.ucol_getSortKey)(
                handle,
                source.as_ptr(),
                source.len() as i32,
                std::ptr::null_mut(),
                0,
            )
        };
        let mut key = vec![0u8; usize::try_from(length).ok().filter(|length| *length > 0)?];
        unsafe {
            (functions.ucol_getSortKey)(
                handle,
                source.as_ptr(),
                source.len() as i32,
                key.as_mut_ptr(),
                length,
            )
        };
        Some(key)
    })
}

pub(crate) fn collator_attribute(locale: &str, rules: &str, attribute: i32) -> Option<i32> {
    let settings = CollatorSettings {
        locale,
        rules,
        strength: DEFAULT_VALUE,
        decomposition: DEFAULT_VALUE,
    };
    with_collator(&settings, |functions, handle| {
        let mut status = 0;
        let value = unsafe { (functions.ucol_getAttribute)(handle, attribute, &mut status) };
        (status <= 0).then_some(value)
    })
}

pub(crate) fn collation_rules_error(rules: &str) -> Option<Option<i32>> {
    let settings = CollatorSettings {
        locale: "",
        rules,
        strength: DEFAULT_VALUE,
        decomposition: DEFAULT_VALUE,
    };
    let mut error = ParseError::default();
    let opened = open(functions()?, &settings, &mut error);
    Some(opened.is_none().then_some(error.offset))
}

pub(crate) fn collation_elements(settings: &CollatorSettings, source: &str) -> Option<Vec<i32>> {
    let source = utf16(source);
    with_collator(settings, |functions, handle| {
        let elements = elements_of(functions, handle, &source)?;
        let mut pairs = Vec::new();
        loop {
            let before = unsafe { (functions.ucol_getOffset)(elements.handle) };
            let mut status = 0;
            let order = unsafe { (functions.ucol_next)(elements.handle, &mut status) };
            if status > 0 {
                return None;
            }
            if order == NULL_ORDER {
                return Some(pairs);
            }
            pairs.extend([order, before]);
        }
    })
}

pub(crate) fn collation_max_expansion(settings: &CollatorSettings, order: i32) -> Option<i32> {
    with_collator(settings, |functions, handle| {
        let elements = elements_of(functions, handle, &[])?;
        Some(unsafe { (functions.ucol_getMaxExpansion)(elements.handle, order) })
    })
}

fn elements_of(functions: &Functions, collator: Handle, text: &[u16]) -> Option<Object> {
    Object::open(functions.ucol_closeElements, |status| unsafe {
        (functions.ucol_openElements)(collator, text.as_ptr(), text.len() as i32, status)
    })
}

pub(crate) fn available_collators() -> Option<Vec<String>> {
    let functions = functions()?;
    let count = unsafe { (functions.ucol_countAvailable)() };
    Some(
        (0..count)
            .map(|index| owned(unsafe { (functions.ucol_getAvailable)(index) }))
            .collect(),
    )
}
