use std::sync::OnceLock;

use regex::Regex;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::{FrameworkCall, MethodSpec};

pub(crate) const METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "digit",
        proto: "(II)I",
        handler: character_digit,
    },
    // cite: libcore Character.java#digit, compare, isJavaIdentifierStart, isJavaIdentifierPart
    MethodSpec {
        name: "digit",
        proto: "(CI)I",
        handler: character_digit,
    },
    MethodSpec {
        name: "compare",
        proto: "(CC)I",
        handler: super::primitives::compare_by_difference,
    },
    MethodSpec {
        name: "isJavaIdentifierStart",
        proto: "(I)Z",
        handler: character_is_java_identifier_start,
    },
    MethodSpec {
        name: "isJavaIdentifierPart",
        proto: "(I)Z",
        handler: character_is_java_identifier_part,
    },
    MethodSpec {
        name: "valueOf",
        proto: "(C)Ljava/lang/Character;",
        handler: character_value_of,
    },
    MethodSpec {
        name: "charValue",
        proto: "()C",
        handler: character_char_value,
    },
    MethodSpec {
        name: "codePointAt",
        proto: "(Ljava/lang/CharSequence;I)I",
        handler: character_code_point_at,
    },
    MethodSpec {
        name: "charCount",
        proto: "(I)I",
        handler: character_char_count,
    },
    // cite: libcore Character.java#isValidCodePoint, toChars, toString
    MethodSpec {
        name: "isValidCodePoint",
        proto: "(I)Z",
        handler: |call| {
            Ok(single_int_argument(call).map(|code_point| {
                DexExecutionResult::Int((0..=0x10_ffff).contains(&code_point).into())
            }))
        },
    },
    MethodSpec {
        name: "toChars",
        proto: "(I)[C",
        handler: character_to_chars,
    },
    MethodSpec {
        name: "toString",
        proto: "(C)Ljava/lang/String;",
        handler: |call| {
            Ok(single_int_argument(call).map(|unit| {
                let text = String::from_utf16_lossy(&[unit as u16]);
                DexExecutionResult::Value(DexValue::String(text.into()))
            }))
        },
    },
    MethodSpec {
        name: "isLetter",
        proto: "(C)Z",
        handler: character_is_letter,
    },
    MethodSpec {
        name: "isLetter",
        proto: "(I)Z",
        handler: character_is_letter,
    },
    MethodSpec {
        name: "isDigit",
        proto: "(C)Z",
        handler: character_is_digit,
    },
    MethodSpec {
        name: "isLetterOrDigit",
        proto: "(C)Z",
        handler: character_is_letter_or_digit,
    },
    MethodSpec {
        name: "isLetterOrDigit",
        proto: "(I)Z",
        handler: character_is_letter_or_digit,
    },
    MethodSpec {
        name: "toLowerCase",
        proto: "(C)C",
        handler: character_to_lower_case,
    },
    MethodSpec {
        name: "toUpperCase",
        proto: "(C)C",
        handler: character_to_upper_case,
    },
    MethodSpec {
        name: "isUpperCase",
        proto: "(C)Z",
        handler: character_is_upper_case,
    },
    MethodSpec {
        name: "isWhitespace",
        proto: "(C)Z",
        handler: character_is_whitespace,
    },
    MethodSpec {
        name: "isSpaceChar",
        proto: "(C)Z",
        handler: character_is_space_char,
    },
    MethodSpec {
        name: "isISOControl",
        proto: "(C)Z",
        handler: character_is_iso_control,
    },
    MethodSpec {
        name: "isISOControl",
        proto: "(I)Z",
        handler: character_is_iso_control,
    },
];

const BOXED_PREFIX: &str = "Ljava/lang/Character;:";

fn single_int_argument(call: &FrameworkCall<'_>) -> Option<i32> {
    let invocation = call.invocation()?;
    if invocation.arguments.len() != 1 {
        return None;
    }
    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };
    Some(value)
}

fn scalar_value(code_unit: i32) -> Option<char> {
    char::from_u32(u32::try_from(code_unit).ok()?)
}

fn decimal_digit_regex() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"^\p{Nd}$").expect("static pattern"))
}

fn letter_or_digit_regex() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"^[\p{L}\p{Nd}]$").expect("static pattern"))
}

fn letter_regex() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"^\p{L}$").expect("static pattern"))
}

fn matches_category(pattern: &Regex, character: char) -> bool {
    let mut buffer = [0u8; 4];
    pattern.is_match(character.encode_utf8(&mut buffer))
}

// cite: libcore Character.java#isLetter
fn character_is_letter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_point) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_letter = scalar_value(code_point)
        .is_some_and(|character| matches_category(letter_regex(), character));
    Ok(Some(DexExecutionResult::Int(i32::from(is_letter))))
}

// cite: libcore Character.java#isISOControl
fn character_is_iso_control(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_point) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_control = matches!(code_point, 0..=0x1f | 0x7f..=0x9f);
    Ok(Some(DexExecutionResult::Int(i32::from(is_control))))
}

// cite: libcore Character.java#isDigit
fn character_is_digit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_digit = scalar_value(code_unit)
        .is_some_and(|character| matches_category(decimal_digit_regex(), character));
    Ok(Some(DexExecutionResult::Int(i32::from(is_digit))))
}

// cite: libcore Character.java#isLetterOrDigit
fn character_is_letter_or_digit(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_letter_or_digit = scalar_value(code_unit)
        .is_some_and(|character| matches_category(letter_or_digit_regex(), character));
    Ok(Some(DexExecutionResult::Int(i32::from(is_letter_or_digit))))
}

// cite: libcore Character.java#toLowerCase
fn character_to_lower_case(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(simple_lower_case(code_unit))))
}

// cite: libcore Character.java#toUpperCase
fn character_to_upper_case(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(simple_upper_case(code_unit))))
}

// cite: libcore Character.java#isUpperCase
fn character_is_upper_case(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_upper = scalar_value(code_unit).is_some_and(char::is_uppercase);
    Ok(Some(DexExecutionResult::Int(i32::from(is_upper))))
}

// cite: libcore Character.java#toUpperCase
pub(crate) fn simple_upper_case(code_unit: i32) -> i32 {
    let Some(character) = scalar_value(code_unit) else {
        return code_unit;
    };
    let mut mapped = character.to_uppercase();
    match (mapped.next(), mapped.next()) {
        (Some(upper), None) if (upper as u32) <= 0xffff => upper as i32,
        _ => code_unit,
    }
}

pub(crate) fn simple_lower_case(code_unit: i32) -> i32 {
    let Some(character) = scalar_value(code_unit) else {
        return code_unit;
    };
    if character == '\u{130}' {
        return 'i' as i32;
    }
    let mut mapped = character.to_lowercase();
    match (mapped.next(), mapped.next()) {
        (Some(lower), None) if (lower as u32) <= 0xffff => lower as i32,
        _ => code_unit,
    }
}

fn java_identifier_start_regex() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"^[\p{L}\p{Sc}\p{Pc}\p{Nl}]$").expect("static pattern"))
}

fn java_identifier_part_regex() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(
            r"^[\p{L}\p{Sc}\p{Pc}\p{Nl}\p{Nd}\p{Cf}\p{Mc}\p{Mn}\x00-\x08\x0e-\x1b\x7f-\x{9f}]$",
        )
        .expect("static pattern")
    })
}

// cite: libcore Character.java#isJavaIdentifierStart
fn character_is_java_identifier_start(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(matches_code_point(call, java_identifier_start_regex()))
}

// cite: libcore Character.java#isJavaIdentifierPart
fn character_is_java_identifier_part(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(matches_code_point(call, java_identifier_part_regex()))
}

fn matches_code_point(call: &FrameworkCall<'_>, pattern: &Regex) -> Option<DexExecutionResult> {
    let matches = scalar_value(single_int_argument(call)?)
        .is_some_and(|character| matches_category(pattern, character));
    Some(DexExecutionResult::Int(i32::from(matches)))
}

// cite: libcore Character.java#digit, digitImpl
pub(crate) fn java_digit(code_point: i32, radix: i32) -> i32 {
    let Some(character) = scalar_value(code_point) else {
        return -1;
    };
    let value = match character {
        '0'..='9' => code_point - '0' as i32,
        'a'..='z' => code_point - 'a' as i32 + 10,
        'A'..='Z' => code_point - 'A' as i32 + 10,
        'ａ'..='ｚ' => code_point - 'ａ' as i32 + 10,
        'Ａ'..='Ｚ' => code_point - 'Ａ' as i32 + 10,
        _ if !character.is_ascii() && matches_category(decimal_digit_regex(), character) => {
            decimal_digit_value(code_point)
        }
        _ => return -1,
    };
    if (2..=36).contains(&radix) && value < radix {
        value
    } else {
        -1
    }
}

fn decimal_digit_value(code_point: i32) -> i32 {
    let preceding_digits = (0..code_point)
        .rev()
        .take_while(|previous| {
            scalar_value(*previous)
                .is_some_and(|character| matches_category(decimal_digit_regex(), character))
        })
        .count();
    (preceding_digits % 10) as i32
}

fn character_digit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(code_point), DexValue::Int(radix)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(java_digit(
        *code_point,
        *radix,
    ))))
}

fn character_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    if !(0..=0xffff).contains(&code_unit) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!("{BOXED_PREFIX}{code_unit}")),
    ))))
}

fn character_char_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 1 {
        return Ok(None);
    }
    let DexValue::Reference(reference) = &invocation.arguments[0] else {
        return Ok(None);
    };
    let Some(code_unit) = reference
        .strip_prefix(BOXED_PREFIX)
        .and_then(|text| text.parse::<i32>().ok())
        .filter(|value| (0..=0xffff).contains(value))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(code_unit)))
}

fn character_code_point_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .character_code_point_at_char_sequence(invocation)
        .map(DexExecutionResult::Int))
}

fn character_to_chars(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_point) = single_int_argument(call) else {
        return Ok(None);
    };
    let units = match code_point {
        0..=0xffff => vec![DexValue::Int(code_point)],
        0x1_0000..=0x10_ffff => {
            let offset = code_point - 0x1_0000;
            vec![
                DexValue::Int(0xd800 + (offset >> 10)),
                DexValue::Int(0xdc00 + (offset & 0x3ff)),
            ]
        }
        _ => {
            return Ok(Some(errors::throw(
                call,
                errors::ILLEGAL_ARGUMENT_EXCEPTION,
                &format!("Not a valid Unicode code point: 0x{code_point:X}"),
            )))
        }
    };
    Ok(Some(DexExecutionResult::Value(
        call.vm().allocate_filled_array("[C".to_owned(), units),
    )))
}

fn character_char_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_point) = single_int_argument(call) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(if code_point >= 0x10000 {
        2
    } else {
        1
    })))
}

fn character_is_whitespace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_whitespace = scalar_value(code_unit).is_some_and(char::is_whitespace);
    Ok(Some(DexExecutionResult::Int(i32::from(is_whitespace))))
}

fn character_is_space_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(code_unit) = single_int_argument(call) else {
        return Ok(None);
    };
    let is_space_char = matches!(
        u32::try_from(code_unit),
        Ok(0x0020 | 0x00a0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
    );
    Ok(Some(DexExecutionResult::Int(i32::from(is_space_char))))
}
