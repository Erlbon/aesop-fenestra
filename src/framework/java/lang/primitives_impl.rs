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

// cite: libcore Math.java#IEEEremainder
pub(crate) fn ieee_remainder(dividend: f64, divisor: f64) -> f64 {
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
    if dividend.is_sign_negative() {
        -rest
    } else {
        rest
    }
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
