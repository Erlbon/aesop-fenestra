use std::ffi::CString;

use super::{functions, text, texts, wide, Object};

const ALL_CURRENCIES: u32 = i32::MAX as u32;

pub(crate) fn currency_of(locale: &str) -> Option<String> {
    let functions = functions()?;
    let locale = CString::new(locale).ok()?;
    text(|buffer, capacity, status| unsafe {
        (functions.ucurr_forLocale)(locale.as_ptr(), buffer, capacity, status)
    })
}

pub(crate) fn all_currencies() -> Option<Vec<String>> {
    let functions = functions()?;
    let codes = Object::open(functions.uenum_close, |status| unsafe {
        (functions.ucurr_openISOCurrencies)(ALL_CURRENCIES, status)
    })?;
    texts(&codes, functions.uenum_next)
}

pub(crate) fn currency_name(code: &str, locale: &str, style: i32) -> Option<String> {
    let functions = functions()?;
    let code = wide(code);
    let locale = CString::new(locale).ok()?;
    let (mut is_choice, mut length, mut status) = (0, 0, 0);
    let name = unsafe {
        (functions.ucurr_getName)(
            code.as_ptr(),
            locale.as_ptr(),
            style,
            &mut is_choice,
            &mut length,
            &mut status,
        )
    };
    (status <= 0).then(|| {
        let name = unsafe { std::slice::from_raw_parts(name, length as usize) };
        String::from_utf16_lossy(name)
    })
}

pub(crate) fn currency_fraction_digits(code: &str) -> Option<i32> {
    let functions = functions()?;
    let mut status = 0;
    let digits =
        unsafe { (functions.ucurr_getDefaultFractionDigits)(wide(code).as_ptr(), &mut status) };
    (status <= 0).then_some(digits)
}

pub(crate) fn currency_numeric_code(code: &str) -> Option<i32> {
    Some(unsafe { (functions()?.ucurr_getNumericCode)(wide(code).as_ptr()) })
}
