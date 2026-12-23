use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::NumberFormatState;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: libcore Format.java#Format
// cite: libcore NumberFormat.java#NumberFormat
// cite: libcore ParseException.java#ParseException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/text/Format;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/text/ParseException;",
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/text/NumberFormat;",
        superclass: Some("Ljava/text/Format;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore NumberFormat.java#getInstance, getNumberInstance, getIntegerInstance
            MethodSpec {
                name: "getInstance",
                proto: "()Ljava/text/NumberFormat;",
                handler: get_number_instance,
            },
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/util/Locale;)Ljava/text/NumberFormat;",
                handler: get_number_instance,
            },
            MethodSpec {
                name: "getNumberInstance",
                proto: "()Ljava/text/NumberFormat;",
                handler: get_number_instance,
            },
            MethodSpec {
                name: "getNumberInstance",
                proto: "(Ljava/util/Locale;)Ljava/text/NumberFormat;",
                handler: get_number_instance,
            },
            MethodSpec {
                name: "getIntegerInstance",
                proto: "()Ljava/text/NumberFormat;",
                handler: get_integer_instance,
            },
            MethodSpec {
                name: "getIntegerInstance",
                proto: "(Ljava/util/Locale;)Ljava/text/NumberFormat;",
                handler: get_integer_instance,
            },
            // cite: libcore NumberFormat.java#setMaximumFractionDigits, setMinimumFractionDigits, setGroupingUsed
            MethodSpec {
                name: "setMaximumFractionDigits",
                proto: "(I)V",
                handler: set_max_fraction_digits,
            },
            MethodSpec {
                name: "setMinimumFractionDigits",
                proto: "(I)V",
                handler: set_min_fraction_digits,
            },
            MethodSpec {
                name: "setGroupingUsed",
                proto: "(Z)V",
                handler: set_grouping_used,
            },
            // cite: libcore NumberFormat.java#format, parse
            MethodSpec {
                name: "format",
                proto: "(D)Ljava/lang/String;",
                handler: format_double,
            },
            MethodSpec {
                name: "format",
                proto: "(J)Ljava/lang/String;",
                handler: format_long,
            },
            MethodSpec {
                name: "format",
                proto: "(Ljava/lang/Object;)Ljava/lang/String;",
                handler: format_object,
            },
            MethodSpec {
                name: "parse",
                proto: "(Ljava/lang/String;)Ljava/lang/Number;",
                handler: parse_number,
            },
        ],
    },
    // cite: libcore DecimalFormat.java#DecimalFormat, applyPattern
    FrameworkClassSpec {
        descriptor: "Ljava/text/DecimalFormat;",
        superclass: Some("Ljava/text/NumberFormat;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/String;)V",
            handler: decimal_format_init,
        }],
    },
];

// cite: libcore DecimalFormat.java#applyPattern
fn plain_pattern_state(pattern: &str) -> Option<NumberFormatState> {
    let (integer, fraction) = pattern.split_once('.').unwrap_or((pattern, ""));
    let digits_only = |part: &str| part.chars().all(|c| c == '#' || c == '0');
    let grouped = integer.contains(',');
    if integer.is_empty()
        || !integer.chars().all(|c| matches!(c, '#' | '0' | ','))
        || integer.matches('0').count() > 1
        || (grouped && integer.rsplit(',').next()?.len() != 3)
        || !digits_only(fraction)
    {
        return None;
    }
    Some(NumberFormatState {
        minimum_fraction_digits: u32::try_from(fraction.matches('0').count()).ok()?,
        maximum_fraction_digits: u32::try_from(fraction.len()).ok()?,
        grouping_used: grouped,
    })
}

fn decimal_format_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(pattern) = call.arg(1).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    let (Some(receiver), Some(state)) = (call.arg(0), plain_pattern_state(&pattern)) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.text_mut().number_format_values.insert(key, state);
    Ok(Some(DexExecutionResult::Void))
}

fn new_number_format(call: &FrameworkCall<'_>, state: NumberFormatState) -> DexValue {
    let id = call.vm().alloc_object_id();
    let reference = DexValue::Reference(Rc::from(format!("Ljava/text/NumberFormat;:{id}")));
    let key = call.value_identity_key(&reference);
    call.text_mut().number_format_values.insert(key, state);
    reference
}

fn get_number_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(new_number_format(
        call,
        NumberFormatState::default(),
    ))))
}

fn get_integer_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(new_number_format(
        call,
        NumberFormatState {
            minimum_fraction_digits: 0,
            maximum_fraction_digits: 0,
            grouping_used: true,
        },
    ))))
}

fn update_number_format(
    call: &FrameworkCall<'_>,
    apply: impl FnOnce(&mut NumberFormatState, u32),
) -> Option<()> {
    let DexValue::Int(digits) = *call.arg(1)? else {
        return None;
    };
    let key = call.value_identity_key(call.arg(0)?);
    let mut text = call.text_mut();
    let state = text.number_format_values.entry(key).or_default();
    apply(state, digits.max(0) as u32);
    Some(())
}

fn set_max_fraction_digits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(update_number_format(call, |state, digits| {
        state.maximum_fraction_digits = digits;
        state.minimum_fraction_digits = state.minimum_fraction_digits.min(digits);
    })
    .map(|()| DexExecutionResult::Void))
}

fn set_min_fraction_digits(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(update_number_format(call, |state, digits| {
        state.minimum_fraction_digits = digits;
        state.maximum_fraction_digits = state.maximum_fraction_digits.max(digits);
    })
    .map(|()| DexExecutionResult::Void))
}

fn set_grouping_used(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(used)) = call.arg(1) else {
        return Ok(None);
    };
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.text_mut()
        .number_format_values
        .entry(key)
        .or_default()
        .grouping_used = *used != 0;
    Ok(Some(DexExecutionResult::Void))
}

fn format_number_value(call: &FrameworkCall<'_>, value: f64) -> DexExecutionResult {
    let state = call
        .arg(0)
        .map(|receiver| call.value_identity_key(receiver))
        .and_then(|key| call.text().number_format_values.get(&key).cloned())
        .unwrap_or_default();
    DexExecutionResult::Value(DexValue::String(Rc::from(format_number(&state, value))))
}

fn format_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(bits)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(format_number_value(
        call,
        f64::from_bits(*bits as u64),
    )))
}

fn format_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(format_number_value(call, *value as f64)))
}

fn format_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(1) else {
        return Ok(None);
    };
    let Some(value) = number_value_from_object(call, arg) else {
        return Ok(None);
    };
    Ok(Some(format_number_value(call, value)))
}

fn parse_number(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(text)) = call.arg(1) else {
        return Ok(None);
    };
    match parse_leading_number(text) {
        Some(value) => Ok(Some(DexExecutionResult::Value(DexValue::Reference(
            Rc::from(format!("Ljava/lang/Double;:{:016x}", value.to_bits())),
        )))),
        None => {
            let exception = call.alloc_object("Ljava/text/ParseException;");
            call.write_field(
                &exception,
                &DexFieldId {
                    class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                    type_descriptor: "Ljava/lang/String;".to_owned(),
                    name: "detailMessage".to_owned(),
                },
                DexValue::String(Rc::from(format!("Unparseable number: \"{text}\""))),
            );
            Ok(Some(DexExecutionResult::Throw(exception)))
        }
    }
}

fn number_value_from_object(call: &FrameworkCall<'_>, value: &DexValue) -> Option<f64> {
    match value {
        DexValue::Int(value) => Some(*value as f64),
        DexValue::Long(value) => Some(*value as f64),
        DexValue::Float(value) => Some(*value as f64),
        DexValue::Reference(reference) => {
            if let Some(hex) = reference.strip_prefix("Ljava/lang/Double;:") {
                u64::from_str_radix(hex, 16).ok().map(f64::from_bits)
            } else if let Some(hex) = reference.strip_prefix("Ljava/lang/Float;:") {
                u32::from_str_radix(hex, 16)
                    .ok()
                    .map(|bits| f32::from_bits(bits) as f64)
            } else if let Some(raw) = reference.strip_prefix("Ljava/lang/Long;:") {
                raw.parse::<i64>().ok().map(|value| value as f64)
            } else {
                reference
                    .strip_prefix("Ljava/lang/Integer;:")?
                    .parse::<i64>()
                    .ok()
                    .map(|value| value as f64)
            }
        }
        DexValue::Object(_) => {
            for (descriptor, type_descriptor, name, as_double) in [
                ("Ljava/lang/Double;", "D", "value", true),
                ("Ljava/lang/Long;", "J", "value", false),
                ("Ljava/lang/Integer;", "I", "value", false),
                ("Ljava/lang/Float;", "F", "value", false),
            ] {
                let field = DexFieldId {
                    class_descriptor: descriptor.to_owned(),
                    type_descriptor: type_descriptor.to_owned(),
                    name: name.to_owned(),
                };
                match call.read_field(value, &field) {
                    Some(DexValue::Long(bits)) if as_double => {
                        return Some(f64::from_bits(bits as u64));
                    }
                    Some(DexValue::Long(value)) => return Some(value as f64),
                    Some(DexValue::Int(value)) => return Some(value as f64),
                    Some(DexValue::Float(value)) => return Some(value as f64),
                    _ => {}
                }
            }
            None
        }
        _ => None,
    }
}

fn parse_leading_number(text: &str) -> Option<f64> {
    let cleaned: String = text.chars().filter(|character| *character != ',').collect();
    let trimmed = cleaned.trim();
    let characters: Vec<char> = trimmed.chars().collect();

    for end in (1..=characters.len()).rev() {
        let candidate: String = characters[..end].iter().collect();
        if let Ok(value) = candidate.parse::<f64>() {
            return Some(value);
        }
    }

    None
}

fn format_number(state: &NumberFormatState, value: f64) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".to_owned()
        } else if value > 0.0 {
            "\u{221e}".to_owned()
        } else {
            "-\u{221e}".to_owned()
        };
    }

    let max = state.maximum_fraction_digits as usize;
    let min = state
        .minimum_fraction_digits
        .min(state.maximum_fraction_digits) as usize;

    let rounded = format!("{value:.max$}");
    let negative = rounded.starts_with('-');
    let body = rounded.trim_start_matches('-');
    let (integer_part, fraction_part) = body.split_once('.').unwrap_or((body, ""));

    let mut fraction = fraction_part.to_owned();
    while fraction.len() > min && fraction.ends_with('0') {
        fraction.pop();
    }

    let integer = if state.grouping_used {
        group_integer_digits(integer_part)
    } else {
        integer_part.to_owned()
    };

    let all_zero =
        integer_part.bytes().all(|byte| byte == b'0') && fraction.bytes().all(|byte| byte == b'0');
    let mut out = String::new();
    if negative && !all_zero {
        out.push('-');
    }
    out.push_str(&integer);
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(&fraction);
    }
    out
}

fn group_integer_digits(integer_part: &str) -> String {
    let len = integer_part.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, digit) in integer_part.char_indices() {
        if index > 0 && (len - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(min: u32, max: u32, grouping: bool) -> NumberFormatState {
        NumberFormatState {
            minimum_fraction_digits: min,
            maximum_fraction_digits: max,
            grouping_used: grouping,
        }
    }

    // cite: libcore NumberFormat.java#parse
    #[test]
    fn parses_leading_number_ignoring_grouping_and_trailing_text() {
        assert_eq!(parse_leading_number("1,234.5"), Some(1234.5));
        assert_eq!(parse_leading_number("2"), Some(2.0));
        assert_eq!(parse_leading_number("12abc"), Some(12.0));
        assert_eq!(parse_leading_number(" 3.5 "), Some(3.5));
        assert_eq!(parse_leading_number("abc"), None);
        assert_eq!(parse_leading_number(""), None);
    }

    // cite: libcore NumberFormat.java#format
    #[test]
    fn formats_with_grouping_and_trimmed_fraction() {
        assert_eq!(format_number(&state(0, 3, true), 1234.5), "1,234.5");
        assert_eq!(format_number(&state(0, 3, true), 1234.0), "1,234");
        assert_eq!(format_number(&state(2, 2, true), 1234.5), "1,234.50");
        assert_eq!(
            format_number(&state(0, 2, false), 1234567.891),
            "1234567.89"
        );
    }

    // cite: libcore DecimalFormat.java#applyPattern
    #[test]
    fn reads_digit_patterns_and_rejects_the_rest() {
        let four = plain_pattern_state("#.####").unwrap();
        assert_eq!(format_number(&four, 533.25), "533.25");
        assert_eq!(format_number(&four, 0.5), "0.5");
        let money = plain_pattern_state("#,##0.00").unwrap();
        assert_eq!(format_number(&money, 1234.5), "1,234.50");
        assert!(plain_pattern_state("000").is_none());
        assert!(plain_pattern_state("#.#%").is_none());
    }

    // cite: libcore NumberFormat.java#format
    #[test]
    fn rounds_and_handles_sign_and_zero() {
        assert_eq!(format_number(&state(0, 2, true), 1.005), "1");
        assert_eq!(format_number(&state(2, 2, true), -1234.5), "-1,234.50");
        assert_eq!(format_number(&state(2, 2, true), -0.0), "0.00");
        assert_eq!(format_number(&state(0, 0, true), 1999.9), "2,000");
    }
}
