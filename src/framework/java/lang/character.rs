use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use regex::Regex;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::{methods, FrameworkCall, HandlerResult, MethodSpec};
use crate::icu;

const UNICODE_PART: &str = r"^[\p{ID_Continue}\p{Cf}\x00-\x08\x0e-\x1b\x7f-\x{9f}]$";
const IGNORABLE: &str = r"^[\p{Cf}\x00-\x08\x0e-\x1b\x7f-\x{9f}]$";

// cite: libcore Character.java#digit, compare, valueOf, charValue, isJavaIdentifierStart, isJavaIdentifierPart, isLetter, isDigit, isLetterOrDigit, isWhitespace, isSpaceChar, isISOControl, isValidCodePoint, isBmpCodePoint, isSupplementaryCodePoint, isHighSurrogate, isLowSurrogate, isSurrogate, isSurrogatePair, toCodePoint, charCount, highSurrogate, lowSurrogate, toChars, toString, codePointAt, codePointBefore, codePointCount, offsetByCodePoints, isLowerCase, isUpperCase, isTitleCase, isDefined, isAlphabetic, isIdeographic, isUnicodeIdentifierStart, isUnicodeIdentifierPart, isIdentifierIgnorable, toLowerCase, toUpperCase, toTitleCase, getNumericValue, getType, forDigit, getDirectionality, isMirrored, compareTo, reverseBytes, hashCode
pub(crate) const METHODS: &[MethodSpec] = methods![
    "digit" "(II)I" => character_digit,
    "digit" "(CI)I" => character_digit,
    "forDigit" "(II)C" => |call| two_numbers(call, for_digit),
    "getNumericValue" "(C)I" => |call| known(call, numeric_value),
    "getNumericValue" "(I)I" => |call| known(call, numeric_value),
    "compare" "(CC)I" => |call| two_numbers(call, |left, right| left - right),
    "compareTo" "(Ljava/lang/Character;)I" => compare_to,
    "compareTo" "(Ljava/lang/Object;)I" => compare_to,
    "hashCode" "(C)I" => |call| number(call, |unit| unit),
    "reverseBytes" "(C)C" => |call| number(call, |unit| i32::from((unit as u16).swap_bytes())),
    "valueOf" "(C)Ljava/lang/Character;" => character_value_of,
    "charValue" "()C" => character_char_value,
    "toString" "(C)Ljava/lang/String;" => character_to_string,
    "isValidCodePoint" "(I)Z" => |call| flag(call, |point| (0..=0x10_ffff).contains(&point)),
    "isBmpCodePoint" "(I)Z" => |call| flag(call, |point| (0..=0xffff).contains(&point)),
    "isSupplementaryCodePoint" "(I)Z" => |call| flag(call, |point| (0x1_0000..=0x10_ffff).contains(&point)),
    "isHighSurrogate" "(C)Z" => |call| flag(call, is_high_surrogate),
    "isLowSurrogate" "(C)Z" => |call| flag(call, is_low_surrogate),
    "isSurrogate" "(C)Z" => |call| flag(call, |unit| (0xd800..=0xdfff).contains(&unit)),
    "isSurrogatePair" "(CC)Z" => |call| two_numbers(call, |high, low| {
        i32::from(is_high_surrogate(high) && is_low_surrogate(low))
    }),
    "toCodePoint" "(CC)I" => |call| two_numbers(call, |high, low| (high << 10) + low - 0x35f_dc00),
    "charCount" "(I)I" => |call| number(call, |point| if point >= 0x1_0000 { 2 } else { 1 }),
    "highSurrogate" "(I)C" => |call| number(call, |point| i32::from(((point >> 10) + 0xd7c0) as u16)),
    "lowSurrogate" "(I)C" => |call| number(call, |point| (point & 0x3ff) + 0xdc00),
    "toChars" "(I)[C" => character_to_chars,
    "codePointAt" "(Ljava/lang/CharSequence;I)I" => code_point_at,
    "codePointAt" "([CI)I" => code_point_at,
    "codePointBefore" "(Ljava/lang/CharSequence;I)I" => code_point_before,
    "codePointBefore" "([CI)I" => code_point_before,
    "codePointCount" "(Ljava/lang/CharSequence;II)I" => code_point_count,
    "codePointCount" "([CII)I" => code_point_count_in_array,
    "offsetByCodePoints" "(Ljava/lang/CharSequence;II)I" => offset_by_code_points,
    "isLetter" "(C)Z" => character_is_letter,
    "isLetter" "(I)Z" => character_is_letter,
    "isDigit" "(C)Z" => character_is_digit,
    "isDigit" "(I)Z" => character_is_digit,
    "isLetterOrDigit" "(C)Z" => character_is_letter_or_digit,
    "isLetterOrDigit" "(I)Z" => character_is_letter_or_digit,
    "isAlphabetic" "(I)Z" => |call| flag(call, |point| scalar_value(point).is_some_and(char::is_alphabetic)),
    "isIdeographic" "(I)Z" => |call| Ok(matches_code_point(call, pattern(r"^\p{Ideographic}$"))),
    "isDefined" "(C)Z" => |call| known(call, |point| java_type(point).map(|kind| i32::from(kind != 0))),
    "isDefined" "(I)Z" => |call| known(call, |point| java_type(point).map(|kind| i32::from(kind != 0))),
    "getType" "(C)I" => |call| known(call, java_type),
    "getType" "(I)I" => |call| known(call, java_type),
    "getDirectionality" "(C)B" => |call| known(call, directionality),
    "getDirectionality" "(I)B" => |call| known(call, directionality),
    "isMirrored" "(C)Z" => |call| known(call, icu::is_mirrored),
    "isMirrored" "(I)Z" => |call| known(call, icu::is_mirrored),
    "isLowerCase" "(C)Z" => |call| flag(call, |point| scalar_value(point).is_some_and(char::is_lowercase)),
    "isLowerCase" "(I)Z" => |call| flag(call, |point| scalar_value(point).is_some_and(char::is_lowercase)),
    "isUpperCase" "(C)Z" => |call| flag(call, |point| scalar_value(point).is_some_and(char::is_uppercase)),
    "isUpperCase" "(I)Z" => |call| flag(call, |point| scalar_value(point).is_some_and(char::is_uppercase)),
    "isTitleCase" "(C)Z" => |call| Ok(matches_code_point(call, pattern(r"^\p{Lt}$"))),
    "isTitleCase" "(I)Z" => |call| Ok(matches_code_point(call, pattern(r"^\p{Lt}$"))),
    "toLowerCase" "(C)C" => |call| number(call, simple_lower_case),
    "toLowerCase" "(I)I" => |call| number(call, simple_lower_case),
    "toUpperCase" "(C)C" => |call| number(call, simple_upper_case),
    "toUpperCase" "(I)I" => |call| number(call, simple_upper_case),
    "toTitleCase" "(C)C" => |call| known(call, icu::title_case),
    "toTitleCase" "(I)I" => |call| known(call, icu::title_case),
    "isWhitespace" "(C)Z" => |call| flag(call, is_whitespace),
    "isWhitespace" "(I)Z" => |call| flag(call, is_whitespace),
    "isSpaceChar" "(C)Z" => |call| flag(call, is_space_char),
    "isSpaceChar" "(I)Z" => |call| flag(call, is_space_char),
    "isISOControl" "(C)Z" => |call| flag(call, |point| matches!(point, 0..=0x1f | 0x7f..=0x9f)),
    "isISOControl" "(I)Z" => |call| flag(call, |point| matches!(point, 0..=0x1f | 0x7f..=0x9f)),
    "isJavaIdentifierStart" "(C)Z" => character_is_java_identifier_start,
    "isJavaIdentifierStart" "(I)Z" => character_is_java_identifier_start,
    "isJavaIdentifierPart" "(C)Z" => character_is_java_identifier_part,
    "isJavaIdentifierPart" "(I)Z" => character_is_java_identifier_part,
    "isUnicodeIdentifierStart" "(C)Z" => |call| Ok(matches_code_point(call, pattern(r"^\p{ID_Start}$"))),
    "isUnicodeIdentifierStart" "(I)Z" => |call| Ok(matches_code_point(call, pattern(r"^\p{ID_Start}$"))),
    "isUnicodeIdentifierPart" "(C)Z" => |call| Ok(matches_code_point(call, pattern(UNICODE_PART))),
    "isUnicodeIdentifierPart" "(I)Z" => |call| Ok(matches_code_point(call, pattern(UNICODE_PART))),
    "isIdentifierIgnorable" "(C)Z" => |call| Ok(matches_code_point(call, pattern(IGNORABLE))),
    "isIdentifierIgnorable" "(I)Z" => |call| Ok(matches_code_point(call, pattern(IGNORABLE))),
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

// cite: libcore Character.java#toUpperCase
pub(crate) fn simple_upper_case(code_unit: i32) -> i32 {
    let Some(character) = scalar_value(code_unit) else {
        return code_unit;
    };
    let mut mapped = character.to_uppercase();
    match (mapped.next(), mapped.next()) {
        (Some(upper), None) => upper as i32,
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
        (Some(lower), None) => lower as i32,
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

fn boxed_code_unit(value: &DexValue) -> Option<i32> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let text = reference.strip_prefix(BOXED_PREFIX)?;
    text.parse::<u16>().ok().map(i32::from)
}

fn character_char_value(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(call
        .arg(0)
        .and_then(boxed_code_unit)
        .map(DexExecutionResult::Int))
}

fn character_to_string(call: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(single_int_argument(call).map(|unit| {
        let text = String::from_utf16_lossy(&[unit as u16]);
        DexExecutionResult::Value(DexValue::String(text.into()))
    }))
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

fn pattern(source: &'static str) -> &'static Regex {
    static PATTERNS: Mutex<BTreeMap<&str, &Regex>> = Mutex::new(BTreeMap::new());
    PATTERNS
        .lock()
        .expect("pattern table")
        .entry(source)
        .or_insert_with(|| Box::leak(Box::new(Regex::new(source).expect("static pattern"))))
}

fn number(call: &FrameworkCall<'_>, answer: impl Fn(i32) -> i32) -> HandlerResult {
    Ok(single_int_argument(call).map(|value| DexExecutionResult::Int(answer(value))))
}

fn flag(call: &FrameworkCall<'_>, answer: impl Fn(i32) -> bool) -> HandlerResult {
    number(call, |value| i32::from(answer(value)))
}

fn known(call: &FrameworkCall<'_>, answer: impl Fn(i32) -> Option<i32>) -> HandlerResult {
    Ok(single_int_argument(call)
        .and_then(answer)
        .map(DexExecutionResult::Int))
}

fn two_numbers(call: &FrameworkCall<'_>, answer: impl Fn(i32, i32) -> i32) -> HandlerResult {
    Ok(match call.args() {
        Some([DexValue::Int(first), DexValue::Int(second)]) => {
            Some(DexExecutionResult::Int(answer(*first, *second)))
        }
        _ => None,
    })
}

fn for_digit(digit: i32, radix: i32) -> i32 {
    let is_digit = (2..=36).contains(&radix) && (0..radix).contains(&digit);
    let digit = is_digit.then(|| char::from_digit(digit as u32, 36));
    digit.flatten().map_or(0, |digit| digit as i32)
}

fn compare_to(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let unit = |index| boxed_code_unit(call.arg(index)?);
    Ok(unit(0)
        .zip(unit(1))
        .map(|(left, right)| DexExecutionResult::Int(left - right)))
}

fn is_high_surrogate(unit: i32) -> bool {
    (0xd800..=0xdbff).contains(&unit)
}

fn is_low_surrogate(unit: i32) -> bool {
    (0xdc00..=0xdfff).contains(&unit)
}

fn is_space_char(point: i32) -> bool {
    matches!(
        point,
        0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000
    )
}

pub(super) fn is_whitespace(point: i32) -> bool {
    matches!(point, 0x9..=0xd | 0x1c..=0x1f)
        || is_space_char(point) && !matches!(point, 0xa0 | 0x2007 | 0x202f)
}

fn java_type(point: i32) -> Option<i32> {
    const FIRST_SHIFTED: i32 = 17;
    icu::char_type(point).map(|kind| kind + i32::from(kind >= FIRST_SHIFTED))
}

// cite: libcore Character.java#getNumericValue
fn numeric_value(point: i32) -> Option<i32> {
    const NO_NUMERIC_VALUE: f64 = -123_456_789.0;
    let digit = java_digit(point, 36);
    if digit >= 10 || point < 128 {
        return Some(digit);
    }
    icu::numeric_value(point).map(|value| match value {
        NO_NUMERIC_VALUE => -1,
        value if value < 0.0 || value.fract() != 0.0 => -2,
        value => value as i32,
    })
}

// cite: libcore Character.java#DIRECTIONALITY, getDirectionality
fn directionality(point: i32) -> Option<i32> {
    const UNDEFINED: i32 = -1;
    const DIRECTIONALITY: [i32; 19] = [
        0, 1, 3, 4, 5, 6, 7, 10, 11, 12, 13, 14, 15, 2, 16, 17, 18, 8, 9,
    ];
    if java_type(point)? == 0 {
        return Some(UNDEFINED);
    }
    let direction = icu::char_direction(point)? as usize;
    Some(DIRECTIONALITY.get(direction).copied().unwrap_or(UNDEFINED))
}

// cite: libcore Character.java#codePointAt, codePointBefore, codePointCount, offsetByCodePoints
fn units_argument(call: &FrameworkCall<'_>) -> Option<Vec<u16>> {
    let value = call.arg(0)?;
    if matches!(value, DexValue::Null | DexValue::Int(0)) {
        return None;
    }
    if let Some(text) = call.vm().char_sequence_full_text(value) {
        return Some(text.encode_utf16().collect());
    }
    let units = call.vm().array_to_vec(value)?;
    let unit = |value: DexValue| match value {
        DexValue::Int(unit) => Some(unit as u16),
        _ => None,
    };
    units.into_iter().map(unit).collect()
}

fn null_error(call: &FrameworkCall<'_>) -> HandlerResult {
    let class = "Ljava/lang/NullPointerException;";
    Ok(Some(DexExecutionResult::Throw(call.alloc_object(class))))
}

fn index_error(call: &FrameworkCall<'_>) -> HandlerResult {
    let class = "Ljava/lang/StringIndexOutOfBoundsException;";
    Ok(Some(DexExecutionResult::Throw(call.alloc_object(class))))
}

pub(super) fn code_point_at(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let quick = call
        .invocation()
        .and_then(|invocation| call.vm().character_code_point_at_char_sequence(invocation));
    match quick {
        Some(point) => Ok(Some(DexExecutionResult::Int(point))),
        None => code_point_near(call, |units, index| {
            char::decode_utf16(units.get(index..)?.iter().copied()).next()
        }),
    }
}

pub(super) fn code_point_before(call: &mut FrameworkCall<'_>) -> HandlerResult {
    code_point_near(call, |units, index| {
        let units = units.get(..index)?;
        let pair = units.len().checked_sub(2).map(|start| &units[start..]);
        match pair.map(|pair| char::decode_utf16(pair.iter().copied()).next()) {
            Some(Some(Ok(character))) if character as u32 > 0xffff => Some(Ok(character)),
            _ => char::decode_utf16(units.last().copied()).next(),
        }
    })
}

type DecodedPoint = std::result::Result<char, std::char::DecodeUtf16Error>;

fn code_point_near(
    call: &FrameworkCall<'_>,
    find: impl Fn(&[u16], usize) -> Option<DecodedPoint>,
) -> HandlerResult {
    let Some(DexValue::Int(index)) = call.arg(1) else {
        return Ok(None);
    };
    let Some(units) = units_argument(call) else {
        return null_error(call);
    };
    let found = usize::try_from(*index).ok();
    match found.and_then(|index| find(&units, index)) {
        Some(Ok(character)) => Ok(Some(DexExecutionResult::Int(character as i32))),
        Some(Err(error)) => Ok(Some(DexExecutionResult::Int(
            error.unpaired_surrogate().into(),
        ))),
        None => index_error(call),
    }
}

pub(super) fn code_point_count(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match (call.arg(1), call.arg(2)) {
        (Some(DexValue::Int(begin)), Some(DexValue::Int(end))) => count_points(call, *begin, *end),
        _ => Ok(None),
    }
}

fn code_point_count_in_array(call: &mut FrameworkCall<'_>) -> HandlerResult {
    match (call.arg(1), call.arg(2)) {
        (Some(DexValue::Int(offset)), Some(DexValue::Int(count))) => {
            count_points(call, *offset, offset + count)
        }
        _ => Ok(None),
    }
}

fn count_points(call: &FrameworkCall<'_>, begin: i32, end: i32) -> HandlerResult {
    let Some(units) = units_argument(call) else {
        return null_error(call);
    };
    match units.get(begin as usize..end as usize) {
        Some(range) if begin >= 0 => Ok(Some(DexExecutionResult::Int(
            char::decode_utf16(range.iter().copied()).count() as i32,
        ))),
        _ => index_error(call),
    }
}

pub(super) fn offset_by_code_points(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let (Some(DexValue::Int(index)), Some(DexValue::Int(points))) = (call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let Some(units) = units_argument(call) else {
        return null_error(call);
    };
    let lengths = |units: &[u16]| -> Vec<usize> {
        char::decode_utf16(units.iter().copied())
            .map(|point| point.map_or(1, char::len_utf16))
            .collect()
    };
    let moved = if *points >= 0 {
        units.get(*index as usize..).and_then(|after| {
            let steps = lengths(after);
            let steps = steps.get(..*points as usize)?;
            Some(index + steps.iter().sum::<usize>() as i32)
        })
    } else {
        units.get(..*index as usize).and_then(|before| {
            let steps = lengths(before);
            let first = steps.len().checked_sub(points.unsigned_abs() as usize)?;
            Some(index - steps[first..].iter().sum::<usize>() as i32)
        })
    };
    match moved {
        Some(moved) => Ok(Some(DexExecutionResult::Int(moved))),
        None => index_error(call),
    }
}
