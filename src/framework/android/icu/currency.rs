use super::*;
use crate::framework::java::net::errors;

const CURRENCY: &str = "Landroid/icu/util/Currency;";
const SYMBOL_NAME: i32 = 0;
const LONG_NAME: i32 = 1;
const DAY_MILLIS: u64 = 86_400_000;

// cite: libcore Currency.java#getInstance, getAvailableCurrencies, getSymbol, getDisplayName, getDefaultFractionDigits, getNumericCode
// cite: libcore ICU.java#getCurrencyCode
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[class!(
    CURRENCY,
    0,
    methods![
        "getInstance" "(Ljava/lang/String;)Landroid/icu/util/Currency;" => currency_for_code,
        "getInstance" "(Ljava/util/Locale;)Landroid/icu/util/Currency;" => currency_for_locale,
        "getAvailableCurrencies" "()Ljava/util/Set;" => available_currencies,
        "getAvailableCurrencyCodes" "(Landroid/icu/util/ULocale;Ljava/util/Date;)[Ljava/lang/String;" => currency_codes_today,
        "getCurrencyCode" "()Ljava/lang/String;" => |call| Ok(id_of(call, 0).map(text)),
        "getSymbol" "(Ljava/util/Locale;)Ljava/lang/String;" => |call| currency_name(call, SYMBOL_NAME),
        "getDisplayName" "(Ljava/util/Locale;)Ljava/lang/String;" => |call| currency_name(call, LONG_NAME),
        "getDefaultFractionDigits" "()I" => |call| Ok(id_of(call, 0).and_then(|code| icu::currency_fraction_digits(&code)).map(DexExecutionResult::Int)),
        "getNumericCode" "()I" => |call| Ok(id_of(call, 0).and_then(|code| icu::currency_numeric_code(&code)).map(DexExecutionResult::Int)),
    ]
)];

pub(super) fn new_currency(call: &FrameworkCall<'_>, code: &str) -> DexValue {
    let currency = call.alloc_object(CURRENCY);
    call.write_field(&currency, &id_field(), DexValue::String(code.into()));
    currency
}

pub(super) fn code_of(call: &FrameworkCall<'_>, currency: &DexValue) -> Option<String> {
    match call.read_field(currency, &id_field())? {
        DexValue::String(code) => Some(code.to_string()),
        _ => None,
    }
}

fn currency_for_code(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let code = match call.arg(0) {
        Some(DexValue::String(code)) => code,
        Some(DexValue::Null | DexValue::Int(0)) => {
            return Ok(Some(errors::throw(
                call,
                "Ljava/lang/NullPointerException;",
                "The input currency code is null.",
            )))
        }
        _ => return Ok(None),
    };
    if code.len() != 3 || !code.bytes().all(|letter| letter.is_ascii_alphabetic()) {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "The input currency code is not 3-letter alphabetic code.",
        )));
    }
    Ok(Some(DexExecutionResult::Value(new_currency(
        call,
        &code.to_ascii_uppercase(),
    ))))
}

fn currency_for_locale(call: &mut FrameworkCall<'_>) -> HandlerResult {
    if !icu::is_available() {
        return Ok(None);
    }
    Ok(locale_id(call, 0)?.map(|locale| {
        let currency = icu::currency_of(&locale);
        DexExecutionResult::Value(currency.map_or(DexValue::Null, |code| new_currency(call, &code)))
    }))
}

fn available_currencies(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(codes) = icu::all_currencies() else {
        return Ok(None);
    };
    let currencies = codes.iter().map(|code| new_currency(call, code)).collect();
    call.vm()
        .new_java_collection("Ljava/util/HashSet;", currencies, call.depth())
        .map(|set| Some(DexExecutionResult::Value(set)))
}

fn currency_codes_today(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(locale), Some(date)) = (id_of(call, 0), call.arg(1)) else {
        return Ok(None);
    };
    let time = call
        .vm()
        .call_java_method(date, "getTime", &[], "J", &[], call.depth())?;
    let DexValue::Long(millis) = time else {
        return Ok(None);
    };
    if millis.abs_diff(call.vm().current_wall_clock_millis()) > DAY_MILLIS {
        return Ok(None);
    }
    Ok(icu::currency_of(&locale).map(|code| string_array(call, vec![code])))
}

fn currency_name(call: &FrameworkCall<'_>, style: i32) -> HandlerResult {
    let (Some(code), Some(locale)) = (id_of(call, 0), locale_id(call, 1)?) else {
        return Ok(None);
    };
    Ok(icu::currency_name(&code, &locale, style).map(text))
}
