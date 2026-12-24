use super::*;
use crate::framework::java::net::errors;
use crate::framework::state::{NumberFormatState, NumberSymbols};
use crate::icu::{Affix, Attribute, NumberFormat, ParsedNumber};

const SYMBOLS: &str = "Landroid/icu/text/DecimalFormatSymbols;";
const DECIMAL_FORMAT: &str = "Landroid/icu/text/DecimalFormat;";
const NUMBER_FORMAT: &str = "Landroid/icu/text/NumberFormat;";
const NUMBER_FIELD: &str = "Landroid/icu/text/NumberFormat$Field;";
const NUMBERING_SYSTEM: &str = "Landroid/icu/text/NumberingSystem;";
const EXTENDED_NUMBER_SYMBOLS: &str = "Lcom/android/icu/text/ExtendedDecimalFormatSymbols;";
const BIG_DECIMAL: &str = "Landroid/icu/math/BigDecimal;";
const JAVA_BIG_DECIMAL: &str = "Ljava/math/BigDecimal;";
const LOCALE: &str = "Ljava/util/Locale;";
const STRING: &str = "Ljava/lang/String;";
const ATTRIBUTED_STRING: &str = "Ljava/text/AttributedString;";
const TEXT_ATTRIBUTE: &str = "Ljava/text/AttributedCharacterIterator$Attribute;";
const FIELD_POSITION: &str = "Ljava/text/FieldPosition;";
const PARSE_POSITION: &str = "Ljava/text/ParsePosition;";

const DECIMAL_SEPARATOR: usize = 0;
const GROUPING_SEPARATOR: usize = 1;
const PATTERN_SEPARATOR: usize = 2;
const PERCENT: usize = 3;
const ZERO_DIGIT: usize = 4;
const DIGIT: usize = 5;
const MINUS_SIGN: usize = 6;
const PLUS_SIGN: usize = 7;
const CURRENCY_SYMBOL: usize = 8;
const CURRENCY_CODE: usize = 9;
const MONETARY_SEPARATOR: usize = 10;
const EXPONENT_SEPARATOR: usize = 11;
const PER_MILL: usize = 12;
const INFINITY: usize = 14;
const NOT_A_NUMBER: usize = 15;
const MONETARY_GROUPING_SEPARATOR: usize = 17;
const ONE_DIGIT: usize = 18;

const ROOT_SYMBOLS: [&str; 28] = [
    ".", ",", ";", "%", "0", "#", "-", "+", "\u{a4}", "XXX", ".", "E", "\u{2030}", "*", "\u{221e}",
    "NaN", "@", ",", "1", "2", "3", "4", "5", "6", "7", "8", "9", "\u{d7}",
];
const ROOT_PATTERNS: [&str; 3] = ["#,##0.###", "\u{a4}\u{a0}#,##0.00", "#,##0%"];

const FIELDS: [(&str, &str); 11] = [
    ("INTEGER", "integer"),
    ("FRACTION", "fraction"),
    ("DECIMAL_SEPARATOR", "decimal separator"),
    ("EXPONENT_SYMBOL", "exponent symbol"),
    ("EXPONENT_SIGN", "exponent sign"),
    ("EXPONENT", "exponent"),
    ("GROUPING_SEPARATOR", "grouping separator"),
    ("CURRENCY", "currency"),
    ("PERCENT", "percent"),
    ("PERMILLE", "per mille"),
    ("SIGN", "sign"),
];

// cite: libcore DecimalFormat.java#convertRoundingMode
const ROUNDING_MODES: [i32; 8] = [3, 2, 0, 1, 6, 5, 4, 7];

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: libcore DecimalFormatSymbols.java#getIcuDecimalFormatSymbols, fromIcuInstance
    // cite: libcore DecimalFormatData.java#DecimalFormatData
    class!(
        SYMBOLS,
        0,
        methods![
            "<init>" "()V" => symbols_init,
            "<init>" "(Ljava/util/Locale;)V" => symbols_init,
            "getInstance" "()Landroid/icu/text/DecimalFormatSymbols;" => symbols_instance,
            "getInstance" "(Ljava/util/Locale;)Landroid/icu/text/DecimalFormatSymbols;" => symbols_instance,
            "getLocale" "()Ljava/util/Locale;" => |call| Ok(with_symbols(call, |symbols| DexExecutionResult::Value(symbols.locale.clone()))),
            "getDecimalSeparator" "()C" => |call| symbol_char(call, DECIMAL_SEPARATOR),
            "getDecimalSeparatorString" "()Ljava/lang/String;" => |call| symbol_text(call, DECIMAL_SEPARATOR),
            "setDecimalSeparator" "(C)V" => |call| set_symbol(call, DECIMAL_SEPARATOR),
            "getGroupingSeparator" "()C" => |call| symbol_char(call, GROUPING_SEPARATOR),
            "setGroupingSeparator" "(C)V" => |call| set_symbol(call, GROUPING_SEPARATOR),
            "getPatternSeparator" "()C" => |call| symbol_char(call, PATTERN_SEPARATOR),
            "setPatternSeparator" "(C)V" => |call| set_symbol(call, PATTERN_SEPARATOR),
            "getPercentString" "()Ljava/lang/String;" => |call| symbol_text(call, PERCENT),
            "setPercentString" "(Ljava/lang/String;)V" => |call| set_symbol(call, PERCENT),
            "getZeroDigit" "()C" => |call| symbol_char(call, ZERO_DIGIT),
            "setZeroDigit" "(C)V" => symbols_set_zero_digit,
            "getDigit" "()C" => |call| symbol_char(call, DIGIT),
            "setDigit" "(C)V" => |call| set_symbol(call, DIGIT),
            "getMinusSign" "()C" => |call| symbol_char(call, MINUS_SIGN),
            "getMinusSignString" "()Ljava/lang/String;" => |call| symbol_text(call, MINUS_SIGN),
            "setMinusSignString" "(Ljava/lang/String;)V" => |call| set_symbol(call, MINUS_SIGN),
            "setPlusSign" "(C)V" => |call| set_symbol(call, PLUS_SIGN),
            "getCurrencySymbol" "()Ljava/lang/String;" => |call| symbol_text(call, CURRENCY_SYMBOL),
            "setCurrencySymbol" "(Ljava/lang/String;)V" => |call| set_symbol(call, CURRENCY_SYMBOL),
            "getInternationalCurrencySymbol" "()Ljava/lang/String;" => |call| symbol_text(call, CURRENCY_CODE),
            "setInternationalCurrencySymbol" "(Ljava/lang/String;)V" => |call| set_symbol(call, CURRENCY_CODE),
            "getMonetaryDecimalSeparator" "()C" => |call| symbol_char(call, MONETARY_SEPARATOR),
            "setMonetaryDecimalSeparator" "(C)V" => |call| set_symbol(call, MONETARY_SEPARATOR),
            "getMonetaryGroupingSeparator" "()C" => |call| symbol_char(call, MONETARY_GROUPING_SEPARATOR),
            "getMonetaryGroupingSeparatorString" "()Ljava/lang/String;" => |call| symbol_text(call, MONETARY_GROUPING_SEPARATOR),
            "setMonetaryGroupingSeparator" "(C)V" => |call| set_symbol(call, MONETARY_GROUPING_SEPARATOR),
            "getExponentSeparator" "()Ljava/lang/String;" => |call| symbol_text(call, EXPONENT_SEPARATOR),
            "setExponentSeparator" "(Ljava/lang/String;)V" => |call| set_symbol(call, EXPONENT_SEPARATOR),
            "getPerMillString" "()Ljava/lang/String;" => |call| symbol_text(call, PER_MILL),
            "setPerMillString" "(Ljava/lang/String;)V" => |call| set_symbol(call, PER_MILL),
            "getInfinity" "()Ljava/lang/String;" => |call| symbol_text(call, INFINITY),
            "setInfinity" "(Ljava/lang/String;)V" => |call| set_symbol(call, INFINITY),
            "getNaN" "()Ljava/lang/String;" => |call| symbol_text(call, NOT_A_NUMBER),
            "setNaN" "(Ljava/lang/String;)V" => |call| set_symbol(call, NOT_A_NUMBER),
            "getCurrency" "()Landroid/icu/util/Currency;" => symbols_currency,
            "setCurrency" "(Landroid/icu/util/Currency;)V" => symbols_set_currency,
            "setPatternForCurrencySpacing" "(IZLjava/lang/String;)V" => symbols_set_currency_spacing,
        ]
    ),
    // cite: libcore DecimalFormatData.java#DecimalFormatData
    class!(
        NUMBER_FORMAT,
        ACC_ABSTRACT,
        methods![
            "getInstance" "(Ljava/util/Locale;I)Landroid/icu/text/NumberFormat;" => format_for_style,
        ]
    ),
    // cite: libcore DecimalFormat.java#initPattern
    class!(
        "Lcom/android/icu/text/CompatibleDecimalFormatFactory;",
        0,
        methods![
            "create" "(Ljava/lang/String;Landroid/icu/text/DecimalFormatSymbols;)Landroid/icu/text/DecimalFormat;" => format_for_pattern,
        ]
    ),
    // cite: libcore DecimalFormat.java#DecimalFormat
    class!(
        DECIMAL_FORMAT,
        Some(NUMBER_FORMAT),
        0,
        &[],
        &[],
        methods![
            "format" "(DLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;" => format_double,
            "format" "(JLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;" => format_long,
            "format" "(Ljava/math/BigInteger;Ljava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;" => format_object,
            "format" "(Ljava/math/BigDecimal;Ljava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;" => format_object,
            "formatToCharacterIterator" "(Ljava/lang/Object;)Ljava/text/AttributedCharacterIterator;" => format_to_character_iterator,
            "parse" "(Ljava/lang/String;Ljava/text/ParsePosition;)Ljava/lang/Number;" => parse,
            "toPattern" "()Ljava/lang/String;" => to_pattern,
            "toLocalizedPattern" "()Ljava/lang/String;" => |call| Ok(with_format(call, |state| state.format.pattern(true)).map(text)),
            "applyPattern" "(Ljava/lang/String;)V" => |call| apply_pattern(call, false),
            "applyLocalizedPattern" "(Ljava/lang/String;)V" => |call| apply_pattern(call, true),
            "getDecimalFormatSymbols" "()Landroid/icu/text/DecimalFormatSymbols;" => format_symbols,
            "setDecimalFormatSymbols" "(Landroid/icu/text/DecimalFormatSymbols;)V" => format_set_symbols,
            "getPositivePrefix" "()Ljava/lang/String;" => |call| affix(call, Affix::PositivePrefix),
            "setPositivePrefix" "(Ljava/lang/String;)V" => |call| set_affix(call, Affix::PositivePrefix),
            "getPositiveSuffix" "()Ljava/lang/String;" => |call| affix(call, Affix::PositiveSuffix),
            "setPositiveSuffix" "(Ljava/lang/String;)V" => |call| set_affix(call, Affix::PositiveSuffix),
            "getNegativePrefix" "()Ljava/lang/String;" => |call| affix(call, Affix::NegativePrefix),
            "setNegativePrefix" "(Ljava/lang/String;)V" => |call| set_affix(call, Affix::NegativePrefix),
            "getNegativeSuffix" "()Ljava/lang/String;" => |call| affix(call, Affix::NegativeSuffix),
            "setNegativeSuffix" "(Ljava/lang/String;)V" => |call| set_affix(call, Affix::NegativeSuffix),
            "getMultiplier" "()I" => |call| attribute(call, Attribute::Multiplier),
            "setMultiplier" "(I)V" => |call| set_attribute(call, Attribute::Multiplier),
            "isGroupingUsed" "()Z" => |call| attribute(call, Attribute::GroupingUsed),
            "setGroupingUsed" "(Z)V" => |call| set_attribute(call, Attribute::GroupingUsed),
            "getGroupingSize" "()I" => |call| attribute(call, Attribute::GroupingSize),
            "setGroupingSize" "(I)V" => |call| set_attribute(call, Attribute::GroupingSize),
            "isDecimalSeparatorAlwaysShown" "()Z" => |call| attribute(call, Attribute::DecimalAlwaysShown),
            "setDecimalSeparatorAlwaysShown" "(Z)V" => |call| set_attribute(call, Attribute::DecimalAlwaysShown),
            "isParseIntegerOnly" "()Z" => |call| attribute(call, Attribute::ParseIntegerOnly),
            "setParseIntegerOnly" "(Z)V" => |call| set_attribute(call, Attribute::ParseIntegerOnly),
            "isParseBigDecimal" "()Z" => |call| Ok(with_format(call, |state| Some(DexExecutionResult::Int(state.parses_big_decimals as i32)))),
            "setParseBigDecimal" "(Z)V" => set_parse_big_decimal,
            "getMaximumIntegerDigits" "()I" => |call| attribute(call, Attribute::MaximumIntegerDigits),
            "setMaximumIntegerDigits" "(I)V" => |call| set_attribute(call, Attribute::MaximumIntegerDigits),
            "getMinimumIntegerDigits" "()I" => |call| attribute(call, Attribute::MinimumIntegerDigits),
            "setMinimumIntegerDigits" "(I)V" => |call| set_attribute(call, Attribute::MinimumIntegerDigits),
            "getMaximumFractionDigits" "()I" => |call| attribute(call, Attribute::MaximumFractionDigits),
            "setMaximumFractionDigits" "(I)V" => |call| set_attribute(call, Attribute::MaximumFractionDigits),
            "getMinimumFractionDigits" "()I" => |call| attribute(call, Attribute::MinimumFractionDigits),
            "setMinimumFractionDigits" "(I)V" => |call| set_attribute(call, Attribute::MinimumFractionDigits),
            "getRoundingMode" "()I" => rounding_mode,
            "setRoundingMode" "(I)V" => set_rounding_mode,
            "getRoundingIncrement" "()Ljava/math/BigDecimal;" => rounding_increment,
            "clone" "()Ljava/lang/Object;" => format_clone,
            "equals" "(Ljava/lang/Object;)Z" => format_equals,
        ]
    ),
    // cite: libcore DecimalFormat.java#parse
    class!(
        BIG_DECIMAL,
        Some("Ljava/lang/Number;"),
        0,
        &[],
        &[],
        methods![
            "toBigDecimal" "()Ljava/math/BigDecimal;" => big_decimal_to_java,
            "doubleValue" "()D" => |call| Ok(big_decimal_text(call).and_then(|digits| digits.parse().ok()).map(double)),
        ]
    ),
    // cite: libcore DecimalFormatData.java#loadPatternSeparator
    class!(
        NUMBERING_SYSTEM,
        OBJECT,
        0,
        &[],
        &[StaticFieldSpec {
            name: "LATIN",
            type_descriptor: NUMBERING_SYSTEM,
            value: StaticFieldValue::Dynamic(|_| {
                Some(DexValue::Reference(
                    format!("{NUMBERING_SYSTEM}:latn").into(),
                ))
            }),
        }],
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;)Landroid/icu/text/NumberingSystem;" => |call| from_ulocale(call, NUMBERING_SYSTEM),
            "isAlgorithmic" "()Z" => |call| Ok(numbering_system(call).map(|(is_algorithmic, _)| DexExecutionResult::Int(is_algorithmic as i32))),
            "getRadix" "()I" => |call| Ok(numbering_system(call).map(|(_, radix)| DexExecutionResult::Int(radix))),
        ]
    ),
    class!(
        EXTENDED_NUMBER_SYMBOLS,
        0,
        methods![
            "getInstance" "(Landroid/icu/util/ULocale;Landroid/icu/text/NumberingSystem;)Lcom/android/icu/text/ExtendedDecimalFormatSymbols;" => |call| from_ulocale(call, EXTENDED_NUMBER_SYMBOLS),
            "getLocalizedPatternSeparator" "()Ljava/lang/String;" => |call| Ok(id_of(call, 0).map(|id| text(symbols_of(&id).swap_remove(PATTERN_SEPARATOR)))),
        ]
    ),
];

fn double(value: f64) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64))
}

fn int_field(class_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn symbols_of(locale_id: &str) -> Vec<String> {
    NumberFormat::with_style(locale_id, 0)
        .and_then(|format| format.symbols())
        .unwrap_or_else(|| ROOT_SYMBOLS.map(str::to_owned).to_vec())
}

fn with_symbols<T>(call: &FrameworkCall<'_>, read: impl FnOnce(&NumberSymbols) -> T) -> Option<T> {
    call.text().number_symbols.get_value(call.arg(0)?).map(read)
}

fn change_symbols(
    call: &FrameworkCall<'_>,
    change: impl FnOnce(&mut NumberSymbols) -> Option<()>,
) -> HandlerResult {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .text_mut()
        .number_symbols
        .get_value_mut(receiver)
        .and_then(change)
        .map(|()| DexExecutionResult::Void))
}

fn store_symbols(
    call: &FrameworkCall<'_>,
    object: &DexValue,
    locale: Option<&DexValue>,
) -> Result<Option<()>> {
    let locale = match locale {
        Some(locale) => locale.clone(),
        None => call
            .vm()
            .call_java_static(LOCALE, "getDefault", &[], LOCALE, &[], call.depth())?,
    };
    let Some(id) = locale_id_of(call, &locale) else {
        return Ok(None);
    };
    let symbols = NumberSymbols {
        locale,
        currency: None,
        values: symbols_of(&id),
    };
    call.text_mut().number_symbols.insert_value(object, symbols);
    Ok(Some(()))
}

fn symbols_init(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(store_symbols(call, receiver, call.arg(1))?.map(|()| DexExecutionResult::Void))
}

fn symbols_instance(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let symbols = call.alloc_object(SYMBOLS);
    Ok(store_symbols(call, &symbols, call.arg(0))?.map(|()| DexExecutionResult::Value(symbols)))
}

fn symbol_text(call: &FrameworkCall<'_>, symbol: usize) -> HandlerResult {
    Ok(with_symbols(call, |symbols| {
        text(symbols.values[symbol].clone())
    }))
}

fn symbol_char(call: &FrameworkCall<'_>, symbol: usize) -> HandlerResult {
    Ok(
        with_symbols(call, |symbols| symbols.values[symbol].encode_utf16().next())
            .flatten()
            .map(|unit| DexExecutionResult::Int(unit.into())),
    )
}

fn set_symbol(call: &FrameworkCall<'_>, symbol: usize) -> HandlerResult {
    let value = match call.arg(1) {
        Some(DexValue::String(value)) => value.to_string(),
        Some(DexValue::Int(unit)) => String::from_utf16_lossy(&[*unit as u16]),
        _ => return Ok(None),
    };
    change_symbols(call, |symbols| {
        symbols.values[symbol] = value;
        Some(())
    })
}

fn symbols_set_zero_digit(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(zero) = int_arg(call, 1) else {
        return Ok(None);
    };
    change_symbols(call, |symbols| {
        let digit = |value: u16| String::from_utf16_lossy(&[zero as u16 + value]);
        symbols.values[ZERO_DIGIT] = digit(0);
        for value in 1..10 {
            symbols.values[ONE_DIGIT + value - 1] = digit(value as u16);
        }
        Some(())
    })
}

fn symbols_currency(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some((currency, code)) = with_symbols(call, |symbols| {
        (
            symbols.currency.clone(),
            symbols.values[CURRENCY_CODE].clone(),
        )
    }) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        currency.unwrap_or_else(|| currency::new_currency(call, &code)),
    )))
}

fn symbols_set_currency(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(locale), Some(value)) = (
        with_symbols(call, |symbols| symbols.locale.clone()),
        call.arg(1),
    ) else {
        return Ok(None);
    };
    let (Some(code), Some(locale)) = (currency::code_of(call, value), locale_id_of(call, &locale))
    else {
        return Ok(None);
    };
    change_symbols(call, |symbols| {
        symbols.values[CURRENCY_SYMBOL] = icu::currency_name(&code, &locale, 0)?;
        symbols.values[CURRENCY_CODE] = code;
        symbols.currency = Some(value.clone());
        Some(())
    })
}

fn symbols_set_currency_spacing(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(string_arg(call, 3)
        .filter(|pattern| pattern.is_empty())
        .map(|_| DexExecutionResult::Void))
}

fn with_format<T>(
    call: &FrameworkCall<'_>,
    read: impl FnOnce(&NumberFormatState) -> Option<T>,
) -> Option<T> {
    call.text()
        .number_formats
        .get_value(call.arg(0)?)
        .and_then(read)
}

fn change_format(
    call: &FrameworkCall<'_>,
    change: impl FnOnce(&NumberFormatState) -> Option<()>,
) -> HandlerResult {
    Ok(with_format(call, change).map(|()| DexExecutionResult::Void))
}

fn new_format(call: &FrameworkCall<'_>, state: NumberFormatState) -> DexExecutionResult {
    let object = call.alloc_object(DECIMAL_FORMAT);
    call.text_mut().number_formats.insert_value(&object, state);
    DexExecutionResult::Value(object)
}

fn format_for_style(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(locale), Some(style)) = (call.arg(0), int_arg(call, 1)) else {
        return Ok(None);
    };
    let Some(id) = locale_id_of(call, locale) else {
        return Ok(None);
    };
    let Some(format) = NumberFormat::with_style(&id, style) else {
        let object = call.alloc_object(DECIMAL_FORMAT);
        let pattern = DexValue::String(ROOT_PATTERNS[style as usize].into());
        call.write_field(&object, &id_field(), pattern);
        return Ok(Some(DexExecutionResult::Value(object)));
    };
    let Some(values) = format.symbols() else {
        return Ok(None);
    };
    Ok(Some(new_format(
        call,
        NumberFormatState {
            format,
            symbols: NumberSymbols {
                locale: locale.clone(),
                currency: None,
                values,
            },
            parses_big_decimals: false,
        },
    )))
}

fn malformed_pattern(call: &FrameworkCall<'_>, pattern: &str) -> DexExecutionResult {
    errors::throw(
        call,
        "Ljava/lang/IllegalArgumentException;",
        &format!("Malformed pattern for ICU DecimalFormat: \"{pattern}\""),
    )
}

fn format_for_pattern(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(pattern), Some(symbols)) = (
        string_arg(call, 0),
        call.arg(1)
            .and_then(|symbols| call.text().number_symbols.get_value(symbols).cloned()),
    ) else {
        return Ok(None);
    };
    let Some(id) = locale_id_of(call, &symbols.locale).filter(|_| icu::is_available()) else {
        return Ok(None);
    };
    let Some(format) = NumberFormat::with_pattern(&id, pattern) else {
        return Ok(Some(malformed_pattern(call, pattern)));
    };
    if format.set_symbols(&symbols.values).is_none() {
        return Ok(None);
    }
    Ok(Some(new_format(
        call,
        NumberFormatState {
            format,
            symbols,
            parses_big_decimals: false,
        },
    )))
}

fn requested_field(call: &FrameworkCall<'_>, position: &DexValue) -> i32 {
    let attribute = DexFieldId {
        class_descriptor: FIELD_POSITION.to_owned(),
        type_descriptor: "Ljava/text/Format$Field;".to_owned(),
        name: "attribute".to_owned(),
    };
    let name = DexFieldId {
        class_descriptor: TEXT_ATTRIBUTE.to_owned(),
        type_descriptor: STRING.to_owned(),
        name: "name".to_owned(),
    };
    let named = call
        .read_field(position, &attribute)
        .and_then(|attribute| call.read_field(&attribute, &name));
    if let Some(DexValue::String(name)) = named {
        if let Some(field) = FIELDS.iter().position(|field| field.1 == &*name) {
            return field as i32;
        }
    }
    match call.read_field(position, &int_field(FIELD_POSITION, "field")) {
        Some(DexValue::Int(field)) => field,
        _ => 0,
    }
}

// cite: libcore DecimalFormat.java#format, getIcuFieldPosition
fn format_into(call: &FrameworkCall<'_>, number: &str, buffer_index: usize) -> HandlerResult {
    let (Some(buffer), Some(position)) = (call.arg(buffer_index), call.arg(buffer_index + 1))
    else {
        return Ok(None);
    };
    let field = requested_field(call, position);
    let Some(formatted) = with_format(call, |state| Some(state.format.format(number, field)))
    else {
        return Ok(None);
    };
    let Some((formatted, found)) = formatted else {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/ArithmeticException;",
            "Rounding necessary",
        )));
    };
    let Some(before) = call.vm().char_sequence_text(buffer) else {
        return Ok(None);
    };
    let offset = if found.begin < found.end {
        before.encode_utf16().count()
    } else {
        0
    };
    for (name, index) in [("beginIndex", found.begin), ("endIndex", found.end)] {
        let index = DexValue::Int((index + offset) as i32);
        call.write_field(position, &int_field(FIELD_POSITION, name), index);
    }
    Ok(call
        .vm()
        .append_string_builder_text(buffer.clone(), &formatted)
        .map(DexExecutionResult::Value))
}

fn format_double(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(bits)) = call.arg(1) else {
        return Ok(None);
    };
    format_into(call, &format!("{:e}", f64::from_bits(*bits as u64)), 3)
}

fn format_long(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(number)) = call.arg(1) else {
        return Ok(None);
    };
    format_into(call, &number.to_string(), 3)
}

fn number_text(call: &FrameworkCall<'_>) -> Result<Option<String>> {
    let Some(number) = call.arg(1) else {
        return Ok(None);
    };
    call.vm()
        .string_value_of_object(number, call.depth())
        .map(Some)
}

fn format_object(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(number) = number_text(call)? else {
        return Ok(None);
    };
    format_into(call, &number, 2)
}

// cite: libcore DecimalFormat.java#formatToCharacterIterator
fn format_to_character_iterator(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(number) = number_text(call)? else {
        return Ok(None);
    };
    if !number.chars().any(|character| character.is_ascii_digit())
        && !matches!(number.as_str(), "NaN" | "Infinity" | "-Infinity")
    {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Cannot format given Object as a Number",
        )));
    }
    let Some((formatted, fields)) = with_format(call, |state| state.format.fields(&number)) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let formatted = DexValue::String(formatted.into());
    let result = vm.new_java_object(ATTRIBUTED_STRING, &[STRING], &[formatted], depth)?;
    for found in fields {
        let constant = FIELDS[found.field as usize].0;
        let field = vm.java_static_field(NUMBER_FIELD, constant, NUMBER_FIELD, depth)?;
        let arguments = [
            field.clone(),
            field,
            DexValue::Int(found.begin as i32),
            DexValue::Int(found.end as i32),
        ];
        let parameters = [TEXT_ATTRIBUTE, "Ljava/lang/Object;", "I", "I"];
        vm.call_java_method(&result, "addAttribute", &parameters, "V", &arguments, depth)?;
    }
    let iterator = vm.call_java_method(
        &result,
        "getIterator",
        &[],
        "Ljava/text/AttributedCharacterIterator;",
        &[],
        depth,
    )?;
    Ok(Some(DexExecutionResult::Value(iterator)))
}

// cite: libcore DecimalFormat.java#parse
fn parse(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(source), Some(position)) = (string_arg(call, 1), call.arg(2)) else {
        return Ok(None);
    };
    let Some(DexValue::Int(start)) = call.read_field(position, &int_field(PARSE_POSITION, "index"))
    else {
        return Ok(None);
    };
    let Some((parsed, always_decimal)) = with_format(call, |state| {
        Some((state.format.parse(source, start), state.parses_big_decimals))
    }) else {
        return Ok(None);
    };
    let (number, end) = match parsed {
        Ok(parsed) => parsed,
        Err(error_index) => {
            let field = int_field(PARSE_POSITION, "errorIndex");
            call.write_field(position, &field, DexValue::Int(error_index));
            return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
        }
    };
    let field = int_field(PARSE_POSITION, "index");
    call.write_field(position, &field, DexValue::Int(end));
    let digits = match number {
        ParsedNumber::Long(value) if !always_decimal => return boxed(call, "Long", "J", value),
        ParsedNumber::Double(value) => return boxed(call, "Double", "D", value.to_bits() as i64),
        ParsedNumber::Long(value) => value.to_string(),
        ParsedNumber::Decimal(digits) => digits,
    };
    Ok(Some(new_with_id(call, BIG_DECIMAL, &digits)))
}

fn boxed(call: &FrameworkCall<'_>, class: &str, primitive: &str, value: i64) -> HandlerResult {
    let class = format!("Ljava/lang/{class};");
    let value = [DexValue::Long(value)];
    let boxed = call.vm().call_java_static(
        &class,
        "valueOf",
        &[primitive],
        &class,
        &value,
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(boxed)))
}

fn to_pattern(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(with_format(call, |state| state.format.pattern(false))
        .or_else(|| id_of(call, 0))
        .map(text))
}

fn apply_pattern(call: &FrameworkCall<'_>, localized: bool) -> HandlerResult {
    let Some(pattern) = string_arg(call, 1) else {
        return Ok(None);
    };
    Ok(with_format(call, |state| {
        Some(state.format.apply_pattern(localized, pattern))
    })
    .map(|applied| match applied {
        Some(()) => DexExecutionResult::Void,
        None => malformed_pattern(call, pattern),
    }))
}

fn format_symbols(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(values) = with_format(call, |state| Some(state.symbols.clone())) else {
        return Ok(None);
    };
    let symbols = call.alloc_object(SYMBOLS);
    call.text_mut()
        .number_symbols
        .insert_value(&symbols, values);
    Ok(Some(DexExecutionResult::Value(symbols)))
}

fn format_set_symbols(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(receiver), Some(symbols)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let mut state = call.text_mut();
    let Some(symbols) = state.number_symbols.get_value(symbols).cloned() else {
        return Ok(None);
    };
    Ok(state
        .number_formats
        .get_value_mut(receiver)
        .and_then(|format| {
            format.format.set_symbols(&symbols.values)?;
            format.symbols = symbols;
            Some(DexExecutionResult::Void)
        }))
}

fn affix(call: &FrameworkCall<'_>, affix: Affix) -> HandlerResult {
    Ok(with_format(call, |state| state.format.affix(affix)).map(text))
}

fn set_affix(call: &FrameworkCall<'_>, affix: Affix) -> HandlerResult {
    let Some(value) = string_arg(call, 1) else {
        return Ok(None);
    };
    change_format(call, |state| state.format.set_affix(affix, value))
}

fn attribute(call: &FrameworkCall<'_>, attribute: Attribute) -> HandlerResult {
    Ok(with_format(call, |state| {
        Some(DexExecutionResult::Int(state.format.attribute(attribute)))
    }))
}

fn set_attribute(call: &FrameworkCall<'_>, attribute: Attribute) -> HandlerResult {
    let Some(value) = int_arg(call, 1) else {
        return Ok(None);
    };
    change_format(call, |state| {
        state.format.set_attribute(attribute, value);
        Some(())
    })
}

fn set_parse_big_decimal(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(receiver), Some(value)) = (call.arg(0), int_arg(call, 1)) else {
        return Ok(None);
    };
    Ok(call
        .text_mut()
        .number_formats
        .get_value_mut(receiver)
        .map(|state| {
            state.parses_big_decimals = value != 0;
            DexExecutionResult::Void
        }))
}

fn rounding_mode(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(with_format(call, |state| {
        let mode = state.format.attribute(Attribute::RoundingMode);
        ROUNDING_MODES.iter().position(|known| *known == mode)
    })
    .map(|mode| DexExecutionResult::Int(mode as i32)))
}

fn set_rounding_mode(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(mode) = int_arg(call, 1).and_then(|mode| ROUNDING_MODES.get(mode as usize)) else {
        return Ok(None);
    };
    change_format(call, |state| {
        state.format.set_attribute(Attribute::RoundingMode, *mode);
        Some(())
    })
}

fn rounding_increment(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(increment) = with_format(call, |state| Some(state.format.rounding_increment())) else {
        return Ok(None);
    };
    if increment <= 0.0 {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    java_big_decimal(call, &increment.to_string())
}

fn java_big_decimal(call: &FrameworkCall<'_>, digits: &str) -> HandlerResult {
    let digits = [DexValue::String(digits.into())];
    let number = call
        .vm()
        .new_java_object(JAVA_BIG_DECIMAL, &[STRING], &digits, call.depth())?;
    Ok(Some(DexExecutionResult::Value(number)))
}

fn big_decimal_text(call: &FrameworkCall<'_>) -> Option<String> {
    id_of(call, 0)
}

fn big_decimal_to_java(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match big_decimal_text(call) {
        Some(digits) => java_big_decimal(call, &digits),
        None => Ok(None),
    }
}

fn format_clone(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let copy = with_format(call, |state| {
        Some(NumberFormatState {
            format: state.format.copy()?,
            symbols: state.symbols.clone(),
            parses_big_decimals: state.parses_big_decimals,
        })
    });
    Ok(copy.map(|copy| new_format(call, copy)))
}

fn format_equals(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(other) = call.arg(1) else {
        return Ok(None);
    };
    Ok(with_format(call, |state| {
        let formats = call.text();
        let same = formats
            .number_formats
            .get_value(other)
            .is_some_and(|other| {
                state.parses_big_decimals == other.parses_big_decimals
                    && state.format.formats_like(&other.format)
            });
        Some(DexExecutionResult::Int(same as i32))
    }))
}

fn numbering_system(call: &FrameworkCall<'_>) -> Option<(bool, i32)> {
    match id_of(call, 0) {
        Some(id) => icu::numbering_system(&id),
        None => Some((false, 10)),
    }
}
