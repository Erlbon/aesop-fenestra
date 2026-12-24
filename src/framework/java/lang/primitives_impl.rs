use crate::framework::java::lang::character::java_digit;
use crate::framework::prelude::*;

pub(crate) fn boolean_value_of(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Boolean;:{}",
        value != 0
    ))))
}

pub(crate) fn boolean_boolean_value(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Reference(reference) = &invocation.arguments[0] else {
        return None;
    };

    if reference.as_ref() == "Ljava/lang/Boolean;:true" {
        return Some(1);
    }

    if reference.as_ref() == "Ljava/lang/Boolean;:false" {
        return Some(0);
    }

    None
}

pub(crate) fn integer_value_of(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Integer;:{value}"
    ))))
}

// cite: libcore Integer.java#parseInt
// cite: libcore Long.java#parseLong
pub(crate) fn parse_java_integer(
    units: &[u16],
    radix: i32,
    max: i64,
) -> std::result::Result<i64, usize> {
    let negative = units.first() == Some(&u16::from(b'-'));
    let signed = negative || units.first() == Some(&u16::from(b'+'));
    let digits_start = usize::from(signed);
    if digits_start == units.len() {
        return Err(digits_start);
    }
    let limit = i128::from(max) + i128::from(negative);
    let mut magnitude = 0i128;
    for (index, unit) in units.iter().enumerate().skip(digits_start) {
        let digit = java_digit(i32::from(*unit), radix);
        magnitude = magnitude * i128::from(radix) + i128::from(digit);
        if digit < 0 || magnitude > limit {
            return Err(index);
        }
    }
    Ok(if negative { -magnitude } else { magnitude } as i64)
}

// cite: libcore Integer.java#parseInt
// cite: libcore Long.java#parseLong
pub(crate) fn check_java_radix(radix: i32) -> std::result::Result<(), String> {
    if radix < 2 {
        return Err(format!("radix {radix} less than Character.MIN_RADIX"));
    }
    if radix > 36 {
        return Err(format!("radix {radix} greater than Character.MAX_RADIX"));
    }
    Ok(())
}

// cite: libcore NumberFormatException.java#forInputString
pub(crate) fn number_format_message(text: &str, radix: i32) -> String {
    if radix == 10 {
        format!("For input string: \"{text}\"")
    } else {
        format!("For input string: \"{text}\" under radix {radix}")
    }
}

// cite: libcore Integer.java#parseInt
// cite: libcore Long.java#parseLong
pub(crate) fn parse_java_integer_text(
    text: &str,
    radix: i32,
    max: i64,
) -> std::result::Result<i64, String> {
    check_java_radix(radix)?;
    let units: Vec<u16> = text.encode_utf16().collect();
    parse_java_integer(&units, radix, max).map_err(|_| number_format_message(text, radix))
}

// cite: libcore Long.java#decode
pub(crate) fn decode_java_long(text: &str) -> std::result::Result<i64, String> {
    if text.is_empty() {
        return Err("Zero length string".to_owned());
    }
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let hexadecimal = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
        .or_else(|| unsigned.strip_prefix('#'));
    let (digits, radix) = match (hexadecimal, unsigned.strip_prefix('0')) {
        (Some(digits), _) => (digits, 16),
        (None, Some(digits)) if !digits.is_empty() => (digits, 8),
        _ => (unsigned, 10),
    };
    if digits.starts_with(['-', '+']) {
        return Err("Sign character in wrong position".to_owned());
    }
    let sign = if negative { "-" } else { "" };
    parse_java_integer_text(&format!("{sign}{digits}"), radix, i64::MAX)
}

pub(crate) fn double_parse_double(invocation: &DexInvocation) -> Option<i64> {
    let DexValue::String(value) = invocation.arguments.first()? else {
        return None;
    };
    let trimmed = value.trim().trim_end_matches(['d', 'D', 'f', 'F']);
    trimmed
        .parse::<f64>()
        .ok()
        .map(|parsed| parsed.to_bits() as i64)
}

pub(crate) fn integer_to_hex_string(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(format!("{:x}", value as u32))
}

pub(crate) fn long_value_of(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if high_slot_value != value {
        return None;
    }

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Long;:{value}"
    ))))
}

pub(crate) fn long_to_string(
    invocation: &DexInvocation,
    radix_argument_index: Option<usize>,
) -> Option<String> {
    let expected_len = if radix_argument_index.is_some() { 3 } else { 2 };
    if invocation.arguments.len() != expected_len {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };
    if value != high_slot_value {
        return None;
    }

    let radix = match radix_argument_index {
        Some(index) => match invocation.arguments.get(index)? {
            DexValue::Int(radix) if (2..=36).contains(radix) => *radix as u32,
            DexValue::Int(_) => 10,
            _ => return None,
        },
        None => 10,
    };

    Some(format_signed_i64_radix(value, radix))
}

pub(crate) fn format_signed_i64_radix(value: i64, radix: u32) -> String {
    debug_assert!((2..=36).contains(&radix));

    if value == 0 {
        return "0".to_owned();
    }

    let negative = value < 0;
    let mut magnitude = if negative {
        -(value as i128)
    } else {
        value as i128
    };
    let mut digits = Vec::new();

    while magnitude > 0 {
        let digit = (magnitude % i128::from(radix)) as u8;
        let byte = if digit < 10 {
            b'0' + digit
        } else {
            b'a' + digit - 10
        };
        digits.push(byte);
        magnitude /= i128::from(radix);
    }

    if negative {
        digits.push(b'-');
    }
    digits.reverse();

    String::from_utf8(digits).expect("radix digits are valid ASCII")
}

pub(crate) fn float_value_of(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let bits = match invocation.arguments[0] {
        DexValue::Float(value) => value.to_bits(),
        DexValue::Int(value) => value as u32,
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Long(_)
        | DexValue::String(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => return None,
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Float;:{bits:08x}"
    ))))
}

pub(crate) fn long_get_long(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    let DexValue::String(key) = &invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(default_value) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[2] else {
        return None;
    };

    if high_slot_value != default_value {
        return None;
    }

    let value = bootstrap_system_property(key)
        .and_then(|property| decode_java_long(&property).ok())
        .unwrap_or(default_value);

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Long;:{value}"
    ))))
}

pub(crate) fn boxed_long_reference_value(reference: &str) -> Option<i64> {
    reference.strip_prefix("Ljava/lang/Long;:")?.parse().ok()
}

pub(crate) fn double_value_of(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };
    if high_slot_value != value {
        return None;
    }

    let bits = value as u64;
    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Double;:{bits:016x}"
    ))))
}

pub(crate) fn boxed_double_reference_value(reference: &str) -> Option<i64> {
    let bits = reference.strip_prefix("Ljava/lang/Double;:")?;
    Some(u64::from_str_radix(bits, 16).ok()? as i64)
}

pub(crate) fn object_equals(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    Some(i32::from(
        invocation.arguments[0] == invocation.arguments[1],
    ))
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn comparable_compare_to(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let left = &invocation.arguments[0];
        let right = &invocation.arguments[1];
        let left_descriptor = value_class_descriptor(left)?;
        let right_descriptor = value_class_descriptor(right)?;
        if left_descriptor != right_descriptor {
            return None;
        }

        match left_descriptor {
            "Ljava/lang/String;" => {
                let left = self.string_text(left)?;
                let right = self.string_text(right)?;
                Some(ordering_to_compare_value(left.cmp(&right)))
            }
            "Ljava/lang/Integer;" => {
                let left = self.boxed_integer_compare_value(left)?;
                let right = self.boxed_integer_compare_value(right)?;
                Some(ordering_to_compare_value(left.cmp(&right)))
            }
            "Ljava/lang/Long;" => {
                let left = self.boxed_long_compare_value(left)?;
                let right = self.boxed_long_compare_value(right)?;
                Some(ordering_to_compare_value(left.cmp(&right)))
            }
            "Ljava/lang/Float;" => {
                let left = self.boxed_float_compare_value(left)?;
                let right = self.boxed_float_compare_value(right)?;
                Some(compare_java_float_values(left, right))
            }
            _ => None,
        }
    }

    fn boxed_integer_compare_value(&self, value: &DexValue) -> Option<i32> {
        match value {
            DexValue::Reference(reference) => {
                reference.strip_prefix("Ljava/lang/Integer;:")?.parse().ok()
            }
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &integer_value_compare_field())? {
                    DexValue::Int(value) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn boxed_long_compare_value(&self, value: &DexValue) -> Option<i64> {
        match value {
            DexValue::Reference(reference) => {
                reference.strip_prefix("Ljava/lang/Long;:")?.parse().ok()
            }
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &long_value_compare_field())? {
                    DexValue::Long(value) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn boxed_float_compare_value(&self, value: &DexValue) -> Option<f32> {
        match value {
            DexValue::Reference(reference) => boxed_float_compare_reference_value(reference),
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &float_value_compare_field())? {
                    DexValue::Float(value) => Some(value),
                    DexValue::Int(bits) => Some(f32::from_bits(bits as u32)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

pub(crate) fn ordering_to_compare_value(ordering: std::cmp::Ordering) -> i32 {
    match ordering {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn compare_java_float_values(left: f32, right: f32) -> i32 {
    if left < right {
        return -1;
    }
    if left > right {
        return 1;
    }

    ordering_to_compare_value(java_float_to_int_bits(left).cmp(&java_float_to_int_bits(right)))
}

fn boxed_float_compare_reference_value(reference: &str) -> Option<f32> {
    let value = reference.strip_prefix("Ljava/lang/Float;:")?;
    let bits = u32::from_str_radix(value, 16).ok()?;

    Some(f32::from_bits(bits))
}

fn integer_value_compare_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "value".to_owned(),
    }
}

fn long_value_compare_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: "value".to_owned(),
    }
}

fn float_value_compare_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: "value".to_owned(),
    }
}

pub(crate) fn locale_for_language_tag(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::String(value) = &invocation.arguments[0] else {
        return None;
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/util/Locale;:{value}"
    ))))
}

pub(crate) fn string_value_of_char(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(char::from_u32(value as u32)?.to_string())
}

pub(crate) fn string_value_of_int(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(value.to_string())
}

pub(crate) fn string_value_of_long(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    Some(value.to_string())
}

pub(crate) fn string_value_of_double(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(bits) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_bits) = invocation.arguments[1] else {
        return None;
    };

    if bits != high_slot_bits {
        return None;
    }

    Some(java_double_to_string(f64::from_bits(bits as u64)))
}

pub(crate) fn math_min_int(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Int(left) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Int(right) = invocation.arguments[1] else {
        return None;
    };

    Some(left.min(right))
}

pub(crate) fn math_min_long(invocation: &DexInvocation) -> Option<i64> {
    let (left, right) = math_two_longs(invocation)?;

    Some(left.min(right))
}

pub(crate) fn math_min_float(invocation: &DexInvocation) -> Option<f32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let left = read_float_argument(&invocation.arguments[0])?;
    let right = read_float_argument(&invocation.arguments[1])?;

    if left.is_nan() || right.is_nan() {
        return Some(f32::NAN);
    }

    if left == right {
        if left == 0.0 && (left.is_sign_negative() || right.is_sign_negative()) {
            return Some(-0.0);
        }

        return Some(left);
    }

    Some(if left < right { left } else { right })
}

pub(crate) fn math_max_int(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Int(left) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Int(right) = invocation.arguments[1] else {
        return None;
    };

    Some(left.max(right))
}

pub(crate) fn math_max_long(invocation: &DexInvocation) -> Option<i64> {
    let (left, right) = math_two_longs(invocation)?;

    Some(left.max(right))
}

pub(crate) fn math_max_float(invocation: &DexInvocation) -> Option<f32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let left = read_float_argument(&invocation.arguments[0])?;
    let right = read_float_argument(&invocation.arguments[1])?;

    if left.is_nan() || right.is_nan() {
        return Some(f32::NAN);
    }

    if left == right {
        if left == 0.0 && (left.is_sign_positive() || right.is_sign_positive()) {
            return Some(0.0);
        }

        return Some(left);
    }

    Some(if left > right { left } else { right })
}

// cite: libcore Math.java#atan2
pub(crate) fn math_atan2_double(invocation: &DexInvocation) -> Option<i64> {
    let (y, x) = double_pair_arguments(invocation)?;

    Some(y.atan2(x).to_bits() as i64)
}

pub(crate) fn math_max_double(invocation: &DexInvocation) -> Option<i64> {
    let (left, right) = double_pair_arguments(invocation)?;

    let value = if left.is_nan() || right.is_nan() {
        f64::NAN
    } else if left == right {
        if left == 0.0 && (left.is_sign_positive() || right.is_sign_positive()) {
            0.0
        } else {
            left
        }
    } else if left > right {
        left
    } else {
        right
    };

    Some(value.to_bits() as i64)
}

pub(crate) fn math_min_double(invocation: &DexInvocation) -> Option<i64> {
    let (left, right) = double_pair_arguments(invocation)?;

    let value = if left.is_nan() || right.is_nan() {
        f64::NAN
    } else if left == right {
        if left == 0.0 && (left.is_sign_negative() || right.is_sign_negative()) {
            -0.0
        } else {
            left
        }
    } else if left < right {
        left
    } else {
        right
    };

    Some(value.to_bits() as i64)
}

pub(crate) fn math_round_float(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let value = match invocation.arguments[0] {
        DexValue::Float(value) => value,
        DexValue::Int(bits) => f32::from_bits(bits as u32),
        _ => return None,
    };

    if value.is_nan() {
        return Some(0);
    }
    if value == f32::INFINITY || value >= i32::MAX as f32 {
        return Some(i32::MAX);
    }
    if value == f32::NEG_INFINITY || value <= i32::MIN as f32 {
        return Some(i32::MIN);
    }

    Some((value + 0.5).floor() as i32)
}

pub(crate) fn math_round_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?;

    if value.is_nan() {
        return Some(0);
    }
    if value == f64::INFINITY || value >= i64::MAX as f64 {
        return Some(i64::MAX);
    }
    if value == f64::NEG_INFINITY || value <= i64::MIN as f64 {
        return Some(i64::MIN);
    }

    Some((value + 0.5).floor() as i64)
}

pub(crate) fn math_signum_float(invocation: &DexInvocation) -> Option<f32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let value = read_float_argument(&invocation.arguments[0])?;
    if value.is_nan() || value == 0.0 {
        return Some(value);
    }

    Some(if value.is_sign_negative() { -1.0 } else { 1.0 })
}

pub(crate) fn single_long_argument(invocation: &DexInvocation) -> Option<i64> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if high_slot_value != value {
        return None;
    }

    Some(value)
}

pub(crate) fn math_two_longs(invocation: &DexInvocation) -> Option<(i64, i64)> {
    if invocation.arguments.len() != 4 {
        return None;
    }

    let DexValue::Long(left) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(left_high_slot) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Long(right) = invocation.arguments[2] else {
        return None;
    };
    let DexValue::Long(right_high_slot) = invocation.arguments[3] else {
        return None;
    };

    if left != left_high_slot || right != right_high_slot {
        return None;
    }

    Some((left, right))
}

pub(crate) fn integer_number_of_leading_zeros(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(value.leading_zeros() as i32)
}

pub(crate) fn integer_bit_count(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(value.count_ones() as i32)
}

pub(crate) fn integer_lowest_one_bit(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(value & value.wrapping_neg())
}

pub(crate) fn integer_highest_one_bit(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    if value == 0 {
        return Some(0);
    }

    Some(1_i32.wrapping_shl(31 - value.leading_zeros()))
}

pub(crate) fn integer_hash_code(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(value)
}

pub(crate) fn integer_signum(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(match value.cmp(&0) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

pub(crate) fn long_number_of_trailing_zeros(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    Some(value.trailing_zeros() as i32)
}

pub(crate) fn long_number_of_leading_zeros(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    Some(value.leading_zeros() as i32)
}

pub(crate) fn long_hash_code(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    let unsigned = value as u64;
    Some((unsigned ^ (unsigned >> 32)) as u32 as i32)
}

pub(crate) fn long_signum(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    Some(match value.cmp(&0) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

pub(crate) fn long_compare_unsigned(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 4 {
        return None;
    }

    let DexValue::Long(left) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(left_high_slot) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Long(right) = invocation.arguments[2] else {
        return None;
    };
    let DexValue::Long(right_high_slot) = invocation.arguments[3] else {
        return None;
    };

    if left != left_high_slot || right != right_high_slot {
        return None;
    }

    Some(match (left as u64).cmp(&(right as u64)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

pub(crate) fn long_rotate_left(invocation: &DexInvocation) -> Option<i64> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Int(distance) = invocation.arguments[2] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    Some(value.rotate_left(distance as u32))
}

pub(crate) fn long_rotate_right(invocation: &DexInvocation) -> Option<i64> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    let DexValue::Long(value) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Int(distance) = invocation.arguments[2] else {
        return None;
    };

    if value != high_slot_value {
        return None;
    }

    Some(value.rotate_right(distance as u32))
}

pub(crate) fn float_int_bits_to_float(invocation: &DexInvocation) -> Option<f32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(bits) = invocation.arguments[0] else {
        return None;
    };

    Some(f32::from_bits(bits as u32))
}

pub(crate) fn float_to_raw_int_bits(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(read_float_argument(&invocation.arguments[0])?.to_bits() as i32)
}

pub(crate) fn float_to_int_bits(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(java_float_to_int_bits(read_float_argument(
        &invocation.arguments[0],
    )?))
}

pub(crate) fn float_compare(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let left = read_float_argument(&invocation.arguments[0])?;
    let right = read_float_argument(&invocation.arguments[1])?;

    if left < right {
        return Some(-1);
    }
    if left > right {
        return Some(1);
    }

    let left_bits = java_float_to_int_bits(left);
    let right_bits = java_float_to_int_bits(right);
    Some(left_bits.cmp(&right_bits) as i32)
}

pub(crate) fn float_is_nan(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(i32::from(
        read_float_argument(&invocation.arguments[0])?.is_nan(),
    ))
}

pub(crate) fn float_is_infinite(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(i32::from(
        read_float_argument(&invocation.arguments[0])?.is_infinite(),
    ))
}

pub(crate) fn double_is_nan(invocation: &DexInvocation) -> Option<i32> {
    Some(i32::from(single_double_argument(invocation)?.is_nan()))
}

// cite: libcore Double.java#doubleToLongBits
pub(crate) fn java_double_to_long_bits(value: f64) -> i64 {
    if value.is_nan() {
        return 0x7ff8_0000_0000_0000;
    }

    value.to_bits() as i64
}

// cite: libcore Double.java#compare
pub(crate) fn compare_java_double_values(left: f64, right: f64) -> i32 {
    if left < right {
        return -1;
    }
    if left > right {
        return 1;
    }

    ordering_to_compare_value(java_double_to_long_bits(left).cmp(&java_double_to_long_bits(right)))
}

// cite: libcore StrictMath.java#log
pub(crate) fn strict_math_log(value: f64) -> f64 {
    const LN2_HIGH: f64 = 6.931_471_803_691_238e-1;
    const LN2_LOW: f64 = 1.908_214_929_270_587_7e-10;
    const LG1: f64 = 6.666_666_666_666_735e-1;
    const LG2: f64 = 3.999_999_999_940_942e-1;
    const LG3: f64 = 2.857_142_874_366_239e-1;
    const LG4: f64 = 2.222_219_843_214_978_4e-1;
    const LG5: f64 = 1.818_357_216_161_805e-1;
    const LG6: f64 = 1.531_383_769_920_937_3e-1;
    const LG7: f64 = 1.479_819_860_511_658_6e-1;

    if value == 0.0 {
        return f64::NEG_INFINITY;
    }
    if value < 0.0 {
        return f64::NAN;
    }
    if !value.is_finite() {
        return value;
    }

    let (scaled, mut exponent) = if value < f64::MIN_POSITIVE {
        (value * f64::from_bits(0x4350_0000_0000_0000), -54)
    } else {
        (value, 0)
    };
    let high = (scaled.to_bits() >> 32) as i32;
    exponent += (high >> 20) - 1023;
    let high = high & 0x000f_ffff;
    let half = (high + 0x95f64) & 0x10_0000;
    exponent += half >> 20;
    let reduced = f64::from_bits(
        (((high | (half ^ 0x3ff0_0000)) as u64) << 32) | (scaled.to_bits() & 0xffff_ffff),
    );
    let k = f64::from(exponent);
    let f = reduced - 1.0;

    if (0x000f_ffff & (2 + high)) < 3 {
        if f == 0.0 {
            return if exponent == 0 {
                0.0
            } else {
                k * LN2_HIGH + k * LN2_LOW
            };
        }
        let r = f * f * (0.5 - 0.333_333_333_333_333_33 * f);
        return if exponent == 0 {
            f - r
        } else {
            k * LN2_HIGH - ((r - k * LN2_LOW) - f)
        };
    }

    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    let r = t2 + t1;
    if (high - 0x6147a) | (0x6b851 - high) > 0 {
        let half_square = 0.5 * f * f;
        if exponent == 0 {
            f - (half_square - s * (half_square + r))
        } else {
            k * LN2_HIGH - ((half_square - (s * (half_square + r) + k * LN2_LOW)) - f)
        }
    } else if exponent == 0 {
        f - s * (f - r)
    } else {
        k * LN2_HIGH - ((s * (f - r) - k * LN2_LOW) - f)
    }
}

pub(crate) fn double_to_raw_long_bits(invocation: &DexInvocation) -> Option<i64> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::Long(bits) = invocation.arguments[0] else {
        return None;
    };
    let DexValue::Long(high_slot_bits) = invocation.arguments[1] else {
        return None;
    };

    if bits != high_slot_bits {
        return None;
    }

    Some(bits)
}

pub(crate) fn math_abs_float(invocation: &DexInvocation) -> Option<f32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    Some(read_float_argument(&invocation.arguments[0])?.abs())
}

pub(crate) fn math_abs_int(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 1 {
        return None;
    }

    let DexValue::Int(value) = invocation.arguments[0] else {
        return None;
    };

    Some(value.wrapping_abs())
}

pub(crate) fn read_float_argument(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(value) => Some(*value),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Long(_)
        | DexValue::String(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => None,
    }
}

pub(crate) fn java_float_to_int_bits(value: f32) -> i32 {
    if value.is_nan() {
        return 0x7fc0_0000;
    }

    value.to_bits() as i32
}

// cite: libcore Thread.java#getId, tid
pub(crate) fn thread_identifier(thread: &DexValue) -> Option<i64> {
    match thread {
        DexValue::Reference(reference) if reference.as_ref() == "Ljava/lang/Thread;:main" => {
            Some(1)
        }
        DexValue::Reference(_) => Some(2),
        DexValue::Object(object) => Some(object.id as i64 + 3),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

pub(crate) fn math_abs_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.abs();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_ceil_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.ceil();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_floor_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.floor();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_rint_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.round_ties_even();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_log_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.ln();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_exp_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.exp();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_log10_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.log10();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_ulp_double(invocation: &DexInvocation) -> Option<i64> {
    let value = java_math_ulp(single_double_argument(invocation)?);

    Some(value.to_bits() as i64)
}

pub(crate) fn math_sqrt_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.sqrt();

    Some(value.to_bits() as i64)
}

pub(crate) fn java_math_ulp(value: f64) -> f64 {
    if value.is_nan() {
        return value.abs();
    }

    if value.is_infinite() {
        return f64::INFINITY;
    }

    let value = value.abs();
    if value == 0.0 {
        return f64::from_bits(1);
    }

    let exponent_bits = ((value.to_bits() >> 52) & 0x7ff) as i32;
    if exponent_bits == 0 {
        return f64::from_bits(1);
    }

    let exponent = exponent_bits - 1023;
    let ulp_exponent = exponent - 52;
    if ulp_exponent >= -1022 {
        return f64::from_bits(((ulp_exponent + 1023) as u64) << 52);
    }

    f64::from_bits(1_u64 << ((ulp_exponent + 1074) as u32))
}

pub(crate) fn math_to_radians_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.to_radians();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_to_degrees_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.to_degrees();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_sin_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.sin();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_asin_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.asin();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_cos_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.cos();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_acos_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.acos();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_tan_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.tan();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_atan_double(invocation: &DexInvocation) -> Option<i64> {
    let value = single_double_argument(invocation)?.atan();

    Some(value.to_bits() as i64)
}

pub(crate) fn math_pow_double(invocation: &DexInvocation) -> Option<i64> {
    let (base, exponent) = double_pair_arguments(invocation)?;
    let value = base.powf(exponent);

    Some(value.to_bits() as i64)
}

// cite: libcore Math.java#getExponent
pub(crate) fn binary_exponent(value: f64) -> i32 {
    ((value.to_bits() >> 52) & 0x7ff) as i32 - 1023
}

// cite: libcore Math.java#scalb
pub(crate) fn math_scalb_double(invocation: &DexInvocation) -> Option<i64> {
    let [low, high, DexValue::Int(scale)] = invocation.arguments.as_slice() else {
        return None;
    };
    let mut value = read_wide_double(low, high)?;
    let mut scale = (*scale).clamp(-2099, 2099);
    while scale != 0 {
        let step = scale.clamp(-512, 512);
        value *= f64::from_bits(((step + 1023) as u64) << 52);
        scale -= step;
    }
    Some(value.to_bits() as i64)
}

// cite: libcore Math.java#IEEEremainder
pub(crate) fn math_ieee_remainder(invocation: &DexInvocation) -> Option<i64> {
    let (dividend, divisor) = double_pair_arguments(invocation)?;
    let size = divisor.abs();
    let mut rest = if size <= f64::MAX / 2.0 {
        dividend % (size + size)
    } else {
        dividend
    }
    .abs();
    if size < 2f64.powi(-1021) {
        if rest + rest > size {
            rest -= size;
            if rest + rest >= size {
                rest -= size;
            }
        }
    } else if rest > 0.5 * size {
        rest -= size;
        if rest >= 0.5 * size {
            rest -= size;
        }
    }
    let value = if dividend.is_sign_negative() {
        -rest
    } else {
        rest
    };
    Some(value.to_bits() as i64)
}

pub(crate) fn math_hypot_double(invocation: &DexInvocation) -> Option<i64> {
    let (left, right) = double_pair_arguments(invocation)?;
    let value = left.hypot(right);

    Some(value.to_bits() as i64)
}

pub(crate) fn single_double_argument(invocation: &DexInvocation) -> Option<f64> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    read_wide_double(&invocation.arguments[0], &invocation.arguments[1])
}

pub(crate) fn double_pair_arguments(invocation: &DexInvocation) -> Option<(f64, f64)> {
    if invocation.arguments.len() != 4 {
        return None;
    }

    let first = read_wide_double(&invocation.arguments[0], &invocation.arguments[1])?;
    let second = read_wide_double(&invocation.arguments[2], &invocation.arguments[3])?;

    Some((first, second))
}

pub(crate) fn read_wide_double(low: &DexValue, high: &DexValue) -> Option<f64> {
    let DexValue::Long(bits) = low else {
        return None;
    };
    let DexValue::Long(high_slot_bits) = high else {
        return None;
    };

    if bits != high_slot_bits {
        return None;
    }

    Some(f64::from_bits(*bits as u64))
}
