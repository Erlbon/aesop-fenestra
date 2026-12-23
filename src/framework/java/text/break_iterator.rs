use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::java::util::misc::locale_writes_numbers_in_english;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: libcore BreakIterator.java#BreakIterator
// cite: libcore DecimalFormatSymbols.java#DecimalFormatSymbols
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/text/BreakIterator;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getLineInstance",
                proto: "(Ljava/util/Locale;)Ljava/text/BreakIterator;",
                handler: break_iterator_get_line_instance,
            },
            MethodSpec {
                name: "setText",
                proto: "(Ljava/text/CharacterIterator;)V",
                handler: break_iterator_set_text,
            },
            MethodSpec {
                name: "next",
                proto: "()I",
                handler: break_iterator_next,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/text/DecimalFormatSymbols;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getInstance",
                proto: "()Ljava/text/DecimalFormatSymbols;",
                handler: decimal_format_symbols_get_instance,
            },
            // cite: libcore DecimalFormatSymbols.java#getInstance, getAvailableLocales, getZeroDigit, getMinusSign, getInfinity, getNaN
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/util/Locale;)Ljava/text/DecimalFormatSymbols;",
                handler: decimal_format_symbols_of_locale,
            },
            MethodSpec {
                name: "getAvailableLocales",
                proto: "()[Ljava/util/Locale;",
                handler: decimal_format_symbols_available_locales,
            },
            MethodSpec {
                name: "getZeroDigit",
                proto: "()C",
                handler: decimal_format_symbols_zero_digit,
            },
            MethodSpec {
                name: "getMinusSign",
                proto: "()C",
                handler: decimal_format_symbols_minus_sign,
            },
            MethodSpec {
                name: "getInfinity",
                proto: "()Ljava/lang/String;",
                handler: decimal_format_symbols_infinity,
            },
            MethodSpec {
                name: "getNaN",
                proto: "()Ljava/lang/String;",
                handler: decimal_format_symbols_nan,
            },
            MethodSpec {
                name: "getDecimalSeparator",
                proto: "()C",
                handler: decimal_format_symbols_decimal_separator,
            },
            MethodSpec {
                name: "getGroupingSeparator",
                proto: "()C",
                handler: decimal_format_symbols_grouping_separator,
            },
        ],
    },
];

fn break_iterator_get_line_instance(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .break_iterator_get_line_instance(invocation)
        .map(DexExecutionResult::Value))
}

fn break_iterator_set_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .break_iterator_set_character_iterator_text(invocation)
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn break_iterator_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .break_iterator_next(invocation)
        .map(DexExecutionResult::Int))
}

fn decimal_format_symbols_get_instance(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from("Ljava/text/DecimalFormatSymbols;:root"),
    ))))
}

// cite: libcore DecimalFormatSymbols.java#getInstance, initialize
fn decimal_format_symbols_of_locale(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    match call.arg(0) {
        Some(DexValue::Null | DexValue::Int(0)) => Ok(Some(errors::throw(
            call,
            "Ljava/lang/NullPointerException;",
            "locale",
        ))),
        Some(locale) if locale_writes_numbers_in_english(call, locale) => {
            decimal_format_symbols_get_instance(call)
        }
        _ => Ok(None),
    }
}

// cite: libcore DecimalFormatSymbols.java#getAvailableLocales
fn decimal_format_symbols_available_locales(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let locales = [
        "en", "en-AU", "en-CA", "en-GB", "en-IE", "en-IN", "en-NZ", "en-US",
    ]
    .iter()
    .map(|tag| DexValue::Reference(std::rc::Rc::from(format!("Ljava/util/Locale;:{tag}"))))
    .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[Ljava/util/Locale;", locales),
    )))
}

fn decimal_format_symbols_zero_digit(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int('0' as i32)))
}

fn decimal_format_symbols_minus_sign(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int('-' as i32)))
}

fn decimal_format_symbols_infinity(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from("\u{221e}"),
    ))))
}

fn decimal_format_symbols_nan(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from("NaN"),
    ))))
}

fn decimal_format_symbols_decimal_separator(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int('.' as i32)))
}

fn decimal_format_symbols_grouping_separator(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(',' as i32)))
}
