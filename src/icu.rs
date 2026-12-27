mod collators;
mod currencies;
mod locales;
mod numbers;
mod patterns;

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

pub(crate) use collators::*;
pub(crate) use currencies::*;
pub(crate) use locales::*;
pub(crate) use numbers::*;
pub(crate) use patterns::*;

type Status = i32;
type Handle = *mut c_void;

const STYLE_PATTERN: i32 = -2;
const STYLE_DEFAULT: i32 = 2;
const CALENDAR_GREGORIAN: i32 = 1;
const FIELD_ZONE_OFFSET: i32 = 15;
const FIELD_DST_OFFSET: i32 = 16;
const TRANSITION_NEXT: i32 = 0;
const ATTRIBUTE_FIRST_DAY_OF_WEEK: i32 = 1;
const ATTRIBUTE_MINIMAL_DAYS_IN_FIRST_WEEK: i32 = 2;
const TEXT_CAPACITY: usize = 512;
const BUFFER_OVERFLOW: Status = 15;

#[repr(C)]
#[derive(Default)]
struct ParseError {
    line: i32,
    offset: i32,
    before: [u16; 16],
    after: [u16; 16],
}

macro_rules! icu_functions {
    ($($name:ident: fn($($argument:ty),*) $(-> $result:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Functions {
            $($name: unsafe extern "C" fn($($argument),*) $(-> $result)?,)*
        }

        impl Functions {
            fn load() -> Option<Self> {
                Some(Self {
                    $($name: unsafe {
                        std::mem::transmute::<*const c_void, unsafe extern "C" fn($($argument),*) $(-> $result)?>(
                            find(concat!(stringify!($name), "\0"))?
                        )
                    },)*
                })
            }
        }
    };
}

icu_functions! {
    ucal_openTimeZoneIDEnumeration: fn(i32, *const c_char, *const i32, *mut Status) -> Handle;
    uenum_next: fn(Handle, *mut i32, *mut Status) -> *const c_char;
    uenum_close: fn(Handle);
    ucal_getDefaultTimeZone: fn(*mut u16, i32, *mut Status) -> i32;
    ucal_getTZDataVersion: fn(*mut Status) -> *const c_char;
    ucal_getCanonicalTimeZoneID: fn(*const u16, i32, *mut u16, i32, *mut i8, *mut Status) -> i32;
    ucal_open: fn(*const u16, i32, *const c_char, i32, *mut Status) -> Handle;
    ucal_close: fn(Handle);
    ucal_setMillis: fn(Handle, f64, *mut Status);
    ucal_get: fn(Handle, i32, *mut Status) -> i32;
    ucal_getAttribute: fn(Handle, i32) -> i32;
    ucal_getTimeZoneTransitionDate: fn(Handle, i32, *mut f64, *mut Status) -> i8;
    ucal_getTimeZoneDisplayName: fn(Handle, i32, *const c_char, *mut u16, i32, *mut Status) -> i32;
    ucal_getTimeZoneID: fn(Handle, *mut u16, i32, *mut Status) -> i32;
    udat_parseCalendar: fn(Handle, Handle, *const u16, i32, *mut i32, *mut Status);
    udat_open: fn(i32, i32, *const c_char, *const u16, i32, *const u16, i32, *mut Status) -> Handle;
    udat_close: fn(Handle);
    udat_countSymbols: fn(Handle, i32) -> i32;
    udat_getSymbols: fn(Handle, i32, i32, *mut u16, i32, *mut Status) -> i32;
    udat_toPattern: fn(Handle, i8, *mut u16, i32, *mut Status) -> i32;
    udat_format: fn(Handle, f64, *mut u16, i32, *mut c_void, *mut Status) -> i32;
    udatpg_open: fn(*const c_char, *mut Status) -> Handle;
    udatpg_close: fn(Handle);
    udatpg_getAppendItemName: fn(Handle, i32, *mut i32) -> *const u16;
    udatpg_getBestPattern: fn(Handle, *const u16, i32, *mut u16, i32, *mut Status) -> i32;
    uloc_addLikelySubtags: fn(*const c_char, *mut c_char, i32, *mut Status) -> i32;
    uloc_toLegacyType: fn(*const c_char, *const c_char) -> *const c_char;
    uldn_open: fn(*const c_char, i32, *mut Status) -> Handle;
    uldn_close: fn(Handle);
    uldn_keyValueDisplayName: fn(Handle, *const c_char, *const c_char, *mut u16, i32, *mut Status) -> i32;
    unum_open: fn(i32, *const u16, i32, *const c_char, *mut c_void, *mut Status) -> Handle;
    unum_clone: fn(Handle, *mut Status) -> Handle;
    unum_close: fn(Handle);
    unum_getAttribute: fn(Handle, i32) -> i32;
    unum_setAttribute: fn(Handle, i32, i32);
    unum_getDoubleAttribute: fn(Handle, i32) -> f64;
    unum_getTextAttribute: fn(Handle, i32, *mut u16, i32, *mut Status) -> i32;
    unum_setTextAttribute: fn(Handle, i32, *const u16, i32, *mut Status);
    unum_getSymbol: fn(Handle, i32, *mut u16, i32, *mut Status) -> i32;
    unum_setSymbol: fn(Handle, i32, *const u16, i32, *mut Status);
    unum_toPattern: fn(Handle, i8, *mut u16, i32, *mut Status) -> i32;
    unum_applyPattern: fn(Handle, i8, *const u16, i32, *mut c_void, *mut Status);
    unum_formatDecimal: fn(Handle, *const c_char, i32, *mut u16, i32, *mut FieldPosition, *mut Status) -> i32;
    unum_parseDecimal: fn(Handle, *const u16, i32, *mut i32, *mut c_char, i32, *mut Status) -> i32;
    unum_parseDouble: fn(Handle, *const u16, i32, *mut i32, *mut Status) -> f64;
    unumsys_open: fn(*const c_char, *mut Status) -> Handle;
    unumsys_close: fn(Handle);
    unumsys_isAlgorithmic: fn(Handle) -> i8;
    unumsys_getRadix: fn(Handle) -> i32;
    ucurr_forLocale: fn(*const c_char, *mut u16, i32, *mut Status) -> i32;
    ucurr_openISOCurrencies: fn(u32, *mut Status) -> Handle;
    ucurr_getName: fn(*const u16, *const c_char, i32, *mut i8, *mut i32, *mut Status) -> *const u16;
    ucurr_getDefaultFractionDigits: fn(*const u16, *mut Status) -> i32;
    ucurr_getNumericCode: fn(*const u16) -> i32;
    uregex_open: fn(*const u16, i32, u32, *mut ParseError, *mut Status) -> Handle;
    uregex_close: fn(Handle);
    ucol_open: fn(*const c_char, *mut Status) -> Handle;
    ucol_openRules: fn(*const u16, i32, i32, i32, *mut ParseError, *mut Status) -> Handle;
    ucol_close: fn(Handle);
    ucol_strcoll: fn(Handle, *const u16, i32, *const u16, i32) -> i32;
    ucol_getSortKey: fn(Handle, *const u16, i32, *mut u8, i32) -> i32;
    ucol_setAttribute: fn(Handle, i32, i32, *mut Status);
    ucol_getAttribute: fn(Handle, i32, *mut Status) -> i32;
    ucol_openElements: fn(Handle, *const u16, i32, *mut Status) -> Handle;
    ucol_closeElements: fn(Handle);
    ucol_next: fn(Handle, *mut Status) -> i32;
    ucol_getOffset: fn(Handle) -> i32;
    ucol_getMaxExpansion: fn(Handle, i32) -> i32;
    ucol_countAvailable: fn() -> i32;
    ucol_getAvailable: fn(i32) -> *const c_char;
    uloc_countAvailable: fn() -> i32;
    uloc_getAvailable: fn(i32) -> *const c_char;
    uloc_getISOLanguages: fn() -> *const *const c_char;
    uloc_getISOCountries: fn() -> *const *const c_char;
    uloc_getISO3Language: fn(*const c_char) -> *const c_char;
    uloc_getISO3Country: fn(*const c_char) -> *const c_char;
    uloc_getDefault: fn() -> *const c_char;
    uloc_getDisplayLanguage: fn(*const c_char, *const c_char, *mut u16, i32, *mut Status) -> i32;
    uloc_getDisplayScript: fn(*const c_char, *const c_char, *mut u16, i32, *mut Status) -> i32;
    uloc_getDisplayCountry: fn(*const c_char, *const c_char, *mut u16, i32, *mut Status) -> i32;
    uloc_getDisplayVariant: fn(*const c_char, *const c_char, *mut u16, i32, *mut Status) -> i32;
    u_charType: fn(i32) -> i8;
    u_charDirection: fn(i32) -> i32;
    u_getNumericValue: fn(i32) -> f64;
    u_isMirrored: fn(i32) -> i8;
    u_totitle: fn(i32) -> i32;
    u_getVersion: fn(*mut u8);
    u_getUnicodeVersion: fn(*mut u8);
    ulocdata_getCLDRVersion: fn(*mut u8, *mut Status);
}

#[cfg(windows)]
fn find(name: &str) -> Option<*const c_void> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };

    ["icu.dll", "icuin.dll", "icuuc.dll"]
        .into_iter()
        .find_map(|library| unsafe {
            let library = LoadLibraryExW(
                wide(library).as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if library.is_null() {
                return None;
            }
            GetProcAddress(library, name.as_ptr())
        })
        .map(|function| function as *const c_void)
}

#[cfg(not(windows))]
fn find(_name: &str) -> Option<*const c_void> {
    None
}

fn functions() -> Option<&'static Functions> {
    static FUNCTIONS: OnceLock<Option<Functions>> = OnceLock::new();
    FUNCTIONS.get_or_init(Functions::load).as_ref()
}

pub(crate) fn is_available() -> bool {
    functions().is_some()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn text(mut fill: impl FnMut(*mut u16, i32, *mut Status) -> i32) -> Option<String> {
    let mut buffer = [0u16; TEXT_CAPACITY];
    let mut status = 0;
    let length = fill(buffer.as_mut_ptr(), TEXT_CAPACITY as i32, &mut status);
    if status != BUFFER_OVERFLOW {
        return (status <= 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]));
    }
    let mut buffer = vec![0u16; length as usize + 1];
    let mut status = 0;
    fill(buffer.as_mut_ptr(), length + 1, &mut status);
    (status <= 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

fn texts(
    list: &Object,
    next: unsafe extern "C" fn(Handle, *mut i32, *mut Status) -> *const c_char,
) -> Option<Vec<String>> {
    let mut result = Vec::new();
    loop {
        let mut status = 0;
        let text = unsafe { next(list.handle, std::ptr::null_mut(), &mut status) };
        if text.is_null() {
            return Some(result);
        }
        result.push(unsafe { CStr::from_ptr(text) }.to_str().ok()?.to_owned());
    }
}

struct Object {
    handle: Handle,
    close: unsafe extern "C" fn(Handle),
}

impl Object {
    fn open(
        close: unsafe extern "C" fn(Handle),
        open: impl FnOnce(*mut Status) -> Handle,
    ) -> Option<Self> {
        let mut status = 0;
        let handle = open(&mut status);
        (status <= 0 && !handle.is_null()).then_some(Self { handle, close })
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        unsafe { (self.close)(self.handle) }
    }
}

fn calendar(functions: &Functions, zone_id: Option<&str>, locale: &str) -> Option<Object> {
    let zone = zone_id.map(wide);
    let locale = CString::new(locale).ok()?;
    Object::open(functions.ucal_close, |status| unsafe {
        (functions.ucal_open)(
            zone.as_ref().map_or(std::ptr::null(), |zone| zone.as_ptr()),
            if zone.is_some() { -1 } else { 0 },
            locale.as_ptr(),
            CALENDAR_GREGORIAN,
            status,
        )
    })
}

fn date_format(
    functions: &Functions,
    locale: &str,
    styles: (i32, i32),
    zone_id: &str,
    pattern: &str,
) -> Option<Object> {
    let locale = CString::new(locale).ok()?;
    let (zone, pattern) = (wide(zone_id), wide(pattern));
    let (date_style, time_style) = styles;
    Object::open(functions.udat_close, |status| unsafe {
        (functions.udat_open)(
            time_style,
            date_style,
            locale.as_ptr(),
            zone.as_ptr(),
            -1,
            pattern.as_ptr(),
            -1,
            status,
        )
    })
}

pub(crate) fn zone_ids() -> Option<Vec<String>> {
    let functions = functions()?;
    let ids = Object::open(functions.uenum_close, |status| unsafe {
        (functions.ucal_openTimeZoneIDEnumeration)(0, std::ptr::null(), std::ptr::null(), status)
    })?;
    texts(&ids, functions.uenum_next)
}

pub(crate) fn zone_data_version() -> Option<String> {
    let mut status = 0;
    let version = unsafe { (functions()?.ucal_getTZDataVersion)(&mut status) };
    (status <= 0).then(|| {
        unsafe { CStr::from_ptr(version) }
            .to_string_lossy()
            .into_owned()
    })
}

pub(crate) fn default_zone_id() -> Option<String> {
    let functions = functions()?;
    text(|buffer, capacity, status| unsafe {
        (functions.ucal_getDefaultTimeZone)(buffer, capacity, status)
    })
}

pub(crate) fn canonical_zone_id(zone_id: &str) -> Option<(String, bool)> {
    let functions = functions()?;
    let zone = wide(zone_id);
    let mut is_system = 0;
    let canonical = text(|buffer, capacity, status| unsafe {
        (functions.ucal_getCanonicalTimeZoneID)(
            zone.as_ptr(),
            -1,
            buffer,
            capacity,
            &mut is_system,
            status,
        )
    })?;
    Some((canonical, is_system != 0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ZoneOffsets {
    pub(crate) standard_millis: i32,
    pub(crate) daylight_millis: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ZoneTransition {
    pub(crate) epoch_millis: i64,
    pub(crate) after: ZoneOffsets,
}

pub(crate) fn zone_transitions(
    zone_id: &str,
    from_millis: i64,
    to_millis: i64,
) -> Option<(ZoneOffsets, Vec<ZoneTransition>)> {
    let functions = functions()?;
    let calendar = calendar(functions, Some(zone_id), "en_US")?;
    let mut status = 0;
    let mut offsets_at = |millis: f64| unsafe {
        (functions.ucal_setMillis)(calendar.handle, millis, &mut status);
        let offsets = ZoneOffsets {
            standard_millis: (functions.ucal_get)(calendar.handle, FIELD_ZONE_OFFSET, &mut status),
            daylight_millis: (functions.ucal_get)(calendar.handle, FIELD_DST_OFFSET, &mut status),
        };
        (status <= 0).then_some(offsets)
    };
    let first = offsets_at(from_millis as f64)?;
    let mut transitions = Vec::new();
    loop {
        let mut next = 0.0;
        let mut status = 0;
        let found = unsafe {
            (functions.ucal_getTimeZoneTransitionDate)(
                calendar.handle,
                TRANSITION_NEXT,
                &mut next,
                &mut status,
            )
        };
        if status > 0 {
            return None;
        }
        if found == 0 || next as i64 > to_millis {
            return Some((first, transitions));
        }
        transitions.push(ZoneTransition {
            epoch_millis: next as i64,
            after: offsets_at(next)?,
        });
    }
}

pub(crate) fn zone_named_at_start(locale: &str, source: &str) -> Option<String> {
    let functions = functions()?;
    let source = wide(source);
    let styles = (STYLE_PATTERN, STYLE_PATTERN);
    ["zzzz", "z"].into_iter().find_map(|pattern| {
        let format = date_format(functions, locale, styles, "GMT", pattern)?;
        let calendar = calendar(functions, Some("GMT"), locale)?;
        let (mut position, mut status) = (0, 0);
        unsafe {
            (functions.udat_parseCalendar)(
                format.handle,
                calendar.handle,
                source.as_ptr(),
                -1,
                &mut position,
                &mut status,
            );
        }
        if status > 0 {
            return None;
        }
        text(|buffer, capacity, status| unsafe {
            (functions.ucal_getTimeZoneID)(calendar.handle, buffer, capacity, status)
        })
    })
}

// cite: libcore TimeZone.java#getDisplayName
pub(crate) fn zone_display_name(zone_id: &str, kind: i32, locale: &str) -> Option<String> {
    let functions = functions()?;
    let calendar = calendar(functions, Some(zone_id), locale)?;
    let locale = CString::new(locale).ok()?;
    text(|buffer, capacity, status| unsafe {
        (functions.ucal_getTimeZoneDisplayName)(
            calendar.handle,
            kind,
            locale.as_ptr(),
            buffer,
            capacity,
            status,
        )
    })
    .filter(|name| !name.chars().any(char::is_numeric))
}

pub(crate) fn week_data(locale: &str) -> Option<(i32, i32)> {
    let functions = functions()?;
    let calendar = calendar(functions, None, locale)?;
    let attribute = |name| unsafe { (functions.ucal_getAttribute)(calendar.handle, name) };
    Some((
        attribute(ATTRIBUTE_FIRST_DAY_OF_WEEK),
        attribute(ATTRIBUTE_MINIMAL_DAYS_IN_FIRST_WEEK),
    ))
}

pub(crate) fn date_symbols(locale: &str, kind: i32) -> Option<Vec<String>> {
    let functions = functions()?;
    let format = date_format(functions, locale, (STYLE_DEFAULT, STYLE_DEFAULT), "GMT", "")?;
    let count = unsafe { (functions.udat_countSymbols)(format.handle, kind) };
    (0..count)
        .map(|index| {
            text(|buffer, capacity, status| unsafe {
                (functions.udat_getSymbols)(format.handle, kind, index, buffer, capacity, status)
            })
        })
        .collect()
}

pub(crate) fn date_time_pattern(locale: &str, date_style: i32, time_style: i32) -> Option<String> {
    let functions = functions()?;
    let format = date_format(functions, locale, (date_style, time_style), "GMT", "")?;
    text(|buffer, capacity, status| unsafe {
        (functions.udat_toPattern)(format.handle, 0, buffer, capacity, status)
    })
}

pub(crate) fn format_date(
    locale: &str,
    zone_id: &str,
    pattern: &str,
    epoch_millis: i64,
) -> Option<String> {
    let functions = functions()?;
    let styles = (STYLE_PATTERN, STYLE_PATTERN);
    let format = date_format(functions, locale, styles, zone_id, pattern)?;
    text(|buffer, capacity, status| unsafe {
        (functions.udat_format)(
            format.handle,
            epoch_millis as f64,
            buffer,
            capacity,
            std::ptr::null_mut(),
            status,
        )
    })
}

fn pattern_generator(functions: &Functions, locale: &str) -> Option<Object> {
    let locale = CString::new(locale).ok()?;
    Object::open(functions.udatpg_close, |status| unsafe {
        (functions.udatpg_open)(locale.as_ptr(), status)
    })
}

pub(crate) fn best_date_time_pattern(locale: &str, skeleton: &str) -> Option<String> {
    let functions = functions()?;
    let generator = pattern_generator(functions, locale)?;
    let skeleton = wide(skeleton);
    text(|buffer, capacity, status| unsafe {
        (functions.udatpg_getBestPattern)(
            generator.handle,
            skeleton.as_ptr(),
            -1,
            buffer,
            capacity,
            status,
        )
    })
}

pub(crate) fn field_name(locale: &str, field: i32) -> Option<String> {
    let functions = functions()?;
    let generator = pattern_generator(functions, locale)?;
    let mut length = 0;
    let name =
        unsafe { (functions.udatpg_getAppendItemName)(generator.handle, field, &mut length) };
    let name = unsafe { std::slice::from_raw_parts(name, length as usize) };
    Some(String::from_utf16_lossy(name))
}

pub(crate) fn script_of(locale: &str) -> &str {
    locale
        .split('@')
        .next()
        .unwrap_or_default()
        .split(['-', '_'])
        .skip(1)
        .find(|part| part.len() == 4 && part.bytes().all(|letter| letter.is_ascii_alphabetic()))
        .unwrap_or_default()
}

pub(crate) fn add_likely_subtags(locale: &str) -> Option<String> {
    let functions = functions()?;
    let locale = CString::new(locale).ok()?;
    let mut buffer = [0u8; TEXT_CAPACITY];
    let mut status = 0;
    let length = unsafe {
        (functions.uloc_addLikelySubtags)(
            locale.as_ptr(),
            buffer.as_mut_ptr().cast(),
            TEXT_CAPACITY as i32,
            &mut status,
        )
    };
    (status <= 0).then(|| String::from_utf8_lossy(&buffer[..length as usize]).into_owned())
}

pub(crate) fn char_type(code_point: i32) -> Option<i32> {
    functions().map(|functions| unsafe { (functions.u_charType)(code_point) }.into())
}

pub(crate) fn char_direction(code_point: i32) -> Option<i32> {
    functions().map(|functions| unsafe { (functions.u_charDirection)(code_point) })
}

pub(crate) fn numeric_value(code_point: i32) -> Option<f64> {
    functions().map(|functions| unsafe { (functions.u_getNumericValue)(code_point) })
}

pub(crate) fn is_mirrored(code_point: i32) -> Option<i32> {
    functions().map(|functions| unsafe { (functions.u_isMirrored)(code_point) }.into())
}

pub(crate) fn title_case(code_point: i32) -> Option<i32> {
    functions().map(|functions| unsafe { (functions.u_totitle)(code_point) })
}

pub(crate) fn legacy_type(keyword: &str, value: &str) -> Option<String> {
    let functions = functions()?;
    let (keyword, value) = (CString::new(keyword).ok()?, CString::new(value).ok()?);
    let result = unsafe { (functions.uloc_toLegacyType)(keyword.as_ptr(), value.as_ptr()) };
    (!result.is_null()).then(|| {
        unsafe { CStr::from_ptr(result) }
            .to_string_lossy()
            .into_owned()
    })
}

pub(crate) fn key_value_display_name(locale: &str, key: &str, value: &str) -> Option<String> {
    let functions = functions()?;
    let locale = CString::new(locale).ok()?;
    let (key, value) = (CString::new(key).ok()?, CString::new(value).ok()?);
    let names = Object::open(functions.uldn_close, |status| unsafe {
        (functions.uldn_open)(locale.as_ptr(), 0, status)
    })?;
    text(|buffer, capacity, status| unsafe {
        (functions.uldn_keyValueDisplayName)(
            names.handle,
            key.as_ptr(),
            value.as_ptr(),
            buffer,
            capacity,
            status,
        )
    })
}
