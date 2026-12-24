use std::ffi::{c_char, CStr, CString};

use super::{functions, text};

pub(super) fn owned(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

fn list(mut texts: *const *const c_char) -> Vec<String> {
    let mut result = Vec::new();
    while let Some(text) = unsafe { texts.read().as_ref() } {
        result.push(owned(text));
        texts = unsafe { texts.add(1) };
    }
    result
}

fn version(parts: [u8; 4]) -> String {
    let used = parts
        .iter()
        .rposition(|part| *part != 0)
        .unwrap_or(0)
        .max(1);
    parts[..=used]
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

pub(crate) fn available_locales() -> Option<Vec<String>> {
    let functions = functions()?;
    let count = unsafe { (functions.uloc_countAvailable)() };
    Some(
        (0..count)
            .map(|index| owned(unsafe { (functions.uloc_getAvailable)(index) }))
            .collect(),
    )
}

pub(crate) fn iso_languages() -> Option<Vec<String>> {
    Some(list(unsafe { (functions()?.uloc_getISOLanguages)() }))
}

pub(crate) fn iso_countries() -> Option<Vec<String>> {
    Some(list(unsafe { (functions()?.uloc_getISOCountries)() }))
}

pub(crate) fn iso3_language(locale: &str) -> Option<String> {
    let locale = CString::new(locale).ok()?;
    Some(owned(unsafe {
        (functions()?.uloc_getISO3Language)(locale.as_ptr())
    }))
}

pub(crate) fn iso3_country(locale: &str) -> Option<String> {
    let locale = CString::new(locale).ok()?;
    Some(owned(unsafe {
        (functions()?.uloc_getISO3Country)(locale.as_ptr())
    }))
}

// cite: libcore ICU.java#getDefaultLocale
pub(crate) fn default_locale_tag() -> Option<String> {
    let id = owned(unsafe { (functions()?.uloc_getDefault)() });
    let base = id.split('@').next().unwrap_or_default();
    Some(base.replace('_', "-"))
}

#[derive(Clone, Copy)]
pub(crate) enum NamePart {
    Language,
    Script,
    Country,
    Variant,
}

// cite: libcore Locale.java#getDisplayLanguage, getDisplayScript, getDisplayCountry, getDisplayVariant
pub(crate) fn display_name(part: NamePart, locale: &str, display_locale: &str) -> Option<String> {
    let functions = functions()?;
    let function = match part {
        NamePart::Language => functions.uloc_getDisplayLanguage,
        NamePart::Script => functions.uloc_getDisplayScript,
        NamePart::Country => functions.uloc_getDisplayCountry,
        NamePart::Variant => functions.uloc_getDisplayVariant,
    };
    let (locale, display_locale) = (
        CString::new(locale).ok()?,
        CString::new(display_locale).ok()?,
    );
    text(|buffer, capacity, status| unsafe {
        function(
            locale.as_ptr(),
            display_locale.as_ptr(),
            buffer,
            capacity,
            status,
        )
    })
}

pub(crate) fn icu_version() -> Option<String> {
    let mut parts = [0; 4];
    unsafe { (functions()?.u_getVersion)(parts.as_mut_ptr()) };
    Some(version(parts))
}

pub(crate) fn unicode_version() -> Option<String> {
    let mut parts = [0; 4];
    unsafe { (functions()?.u_getUnicodeVersion)(parts.as_mut_ptr()) };
    Some(version(parts))
}

pub(crate) fn cldr_version() -> Option<String> {
    let (mut parts, mut status) = ([0; 4], 0);
    unsafe { (functions()?.ulocdata_getCLDRVersion)(parts.as_mut_ptr(), &mut status) };
    (status <= 0).then(|| version(parts))
}
