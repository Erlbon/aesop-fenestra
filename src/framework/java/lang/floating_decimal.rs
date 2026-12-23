use std::cmp::Ordering;

const DOUBLE_FRACTION_BITS: u32 = 52;
const FLOAT_FRACTION_BITS: u32 = 23;
const DOUBLE_EXPONENT_BIAS: i32 = 1023;
const FLOAT_EXPONENT_BIAS: i32 = 127;
const MIN_SMALL_BINARY_EXPONENT: i32 = -(63 / 3);
const MAX_SMALL_BINARY_EXPONENT: i32 = 62;
const POWER_OF_FIVE_BITS: [i32; 27] = [
    0, 3, 5, 7, 10, 12, 14, 17, 19, 21, 24, 26, 28, 31, 33, 35, 38, 40, 42, 45, 47, 49, 52, 54, 56,
    59, 61,
];

struct DecimalDigits {
    digits: Vec<u8>,
    exponent: i32,
}

struct Scaled {
    fraction: u64,
    b2: i32,
    b5: i32,
    s2: i32,
    s5: i32,
    m2: i32,
}

struct GeneratedDigits {
    digits: Vec<u8>,
    decimal_exponent: i32,
    low: bool,
    high: bool,
    remainder: Ordering,
}

// cite: libcore Double.java#toString
pub(crate) fn java_double_to_string(value: f64) -> String {
    if let Some(text) = special_value_text(value) {
        return text.to_owned();
    }
    let bits = value.to_bits();
    let (binary_exponent, fraction, significant_bits) = normalize(
        bits & ((1 << DOUBLE_FRACTION_BITS) - 1),
        ((bits >> DOUBLE_FRACTION_BITS) & 0x7ff) as i32,
        DOUBLE_FRACTION_BITS,
    );
    let digits = shortest_digits(
        binary_exponent - DOUBLE_EXPONENT_BIAS,
        fraction,
        significant_bits,
    );
    format_digits(value.is_sign_negative(), &digits)
}

// cite: libcore Float.java#toString
pub(crate) fn java_float_to_string(value: f32) -> String {
    if let Some(text) = special_value_text(f64::from(value)) {
        return text.to_owned();
    }
    let bits = u64::from(value.to_bits());
    let (binary_exponent, fraction, significant_bits) = normalize(
        bits & ((1 << FLOAT_FRACTION_BITS) - 1),
        ((bits >> FLOAT_FRACTION_BITS) & 0xff) as i32,
        FLOAT_FRACTION_BITS,
    );
    let digits = shortest_digits(
        binary_exponent - FLOAT_EXPONENT_BIAS,
        fraction << (DOUBLE_FRACTION_BITS - FLOAT_FRACTION_BITS),
        significant_bits,
    );
    format_digits(value.is_sign_negative(), &digits)
}

fn special_value_text(value: f64) -> Option<&'static str> {
    let negative = value.is_sign_negative();
    if value.is_nan() {
        Some("NaN")
    } else if value.is_infinite() {
        Some(if negative { "-Infinity" } else { "Infinity" })
    } else if value == 0.0 {
        Some(if negative { "-0.0" } else { "0.0" })
    } else {
        None
    }
}

// cite: libcore FloatingDecimal.java#getBinaryToASCIIConverter
fn normalize(fraction: u64, biased_exponent: i32, fraction_bits: u32) -> (i32, u64, i32) {
    if biased_exponent != 0 {
        return (
            biased_exponent,
            fraction | (1 << fraction_bits),
            fraction_bits as i32 + 1,
        );
    }
    let significant_bits = 64 - fraction.leading_zeros();
    let shift = fraction_bits + 1 - significant_bits;
    (1 - shift as i32, fraction << shift, significant_bits as i32)
}

// cite: libcore FloatingDecimal.java#dtoa
fn shortest_digits(binary_exponent: i32, fraction: u64, significant_bits: i32) -> DecimalDigits {
    let fraction_length = DOUBLE_FRACTION_BITS as i32 + 1 - fraction.trailing_zeros() as i32;
    let tiny_bits = (fraction_length - binary_exponent - 1).max(0);
    if (MIN_SMALL_BINARY_EXPONENT..=MAX_SMALL_BINARY_EXPONENT).contains(&binary_exponent)
        && tiny_bits == 0
    {
        return integer_digits(binary_exponent, fraction, significant_bits);
    }

    let estimate = estimate_decimal_exponent(fraction, binary_exponent);
    let scaled = scale(
        binary_exponent,
        fraction,
        significant_bits,
        fraction_length,
        tiny_bits,
        estimate,
    );
    let b_bits = fraction_length + scaled.b2 + power_of_five_bits(scaled.b5);
    let ten_s_bits = scaled.s2 + 1 + power_of_five_bits(scaled.s5 + 1);
    let generated = if b_bits < 32 && ten_s_bits < 32 {
        machine_digits(&scaled, estimate, |value| i64::from(value as i32))
    } else if b_bits < 64 && ten_s_bits < 64 {
        machine_digits(&scaled, estimate, |value| value)
    } else {
        natural_digits(&scaled, estimate)
    };
    round_digits(generated)
}

// cite: libcore FloatingDecimal.java#dtoa, developLongDigits, insignificantDigitsForPow2
fn integer_digits(binary_exponent: i32, fraction: u64, significant_bits: i32) -> DecimalDigits {
    let fraction_bits = DOUBLE_FRACTION_BITS as i32;
    let mut value = if binary_exponent >= fraction_bits {
        fraction << (binary_exponent - fraction_bits)
    } else {
        fraction >> (fraction_bits - binary_exponent)
    };
    let insignificant = if binary_exponent > significant_bits {
        (1u64 << (binary_exponent - significant_bits - 1)).ilog10()
    } else {
        0
    };
    if insignificant != 0 {
        let power = 10u64.pow(insignificant);
        let residue = value % power;
        value /= power;
        if residue >= power >> 1 {
            value += 1;
        }
    }
    let text = value.to_string();
    DecimalDigits {
        digits: text.trim_end_matches('0').bytes().collect(),
        exponent: insignificant as i32 + text.len() as i32,
    }
}

// cite: libcore FloatingDecimal.java#estimateDecExp
fn estimate_decimal_exponent(fraction: u64, binary_exponent: i32) -> i32 {
    let mantissa = f64::from_bits((1023 << DOUBLE_FRACTION_BITS) | (fraction & ((1 << 52) - 1)));
    let estimate = (mantissa - 1.5) * 0.289529654
        + 0.176091259
        + f64::from(binary_exponent) * 0.301029995663981;
    estimate.floor() as i32
}

// cite: libcore FloatingDecimal.java#dtoa
fn scale(
    binary_exponent: i32,
    fraction: u64,
    significant_bits: i32,
    fraction_length: i32,
    tiny_bits: i32,
    estimate: i32,
) -> Scaled {
    let b5 = (-estimate).max(0);
    let s5 = estimate.max(0);
    let mut b2 = b5 + tiny_bits + binary_exponent;
    let mut s2 = s5 + tiny_bits;
    let mut m2 = b2 - significant_bits;
    b2 -= fraction_length - 1;
    let common = b2.min(s2);
    b2 -= common;
    s2 -= common;
    m2 -= common;
    if fraction_length == 1 {
        m2 -= 1;
    }
    if m2 < 0 {
        b2 -= m2;
        s2 -= m2;
        m2 = 0;
    }
    Scaled {
        fraction: fraction >> fraction.trailing_zeros(),
        b2,
        b5,
        s2,
        s5,
        m2,
    }
}

fn power_of_five_bits(exponent: i32) -> i32 {
    POWER_OF_FIVE_BITS
        .get(exponent as usize)
        .copied()
        .unwrap_or(exponent * 3)
}

// cite: libcore FloatingDecimal.java#dtoa
fn machine_digits(scaled: &Scaled, estimate: i32, narrow: impl Fn(i64) -> i64) -> GeneratedDigits {
    let s = 5i64.pow(scaled.s5 as u32) << scaled.s2;
    let tens = s * 10;
    let mut b = (scaled.fraction as i64 * 5i64.pow(scaled.b5 as u32)) << scaled.b2;
    let mut m = 5i64.pow(scaled.b5 as u32) << scaled.m2;
    let mut generated = generate_digits(estimate, || {
        let digit = (b / s) as u8;
        b = 10 * (b % s);
        m = narrow(m.wrapping_mul(10));
        let overflowed = m <= 0;
        let low = overflowed || b < m;
        let high = overflowed || narrow(b.wrapping_add(m)) > tens;
        (digit, low, high)
    });
    generated.remainder = b.cmp(&(tens - b));
    generated
}

// cite: libcore FloatingDecimal.java#dtoa
// cite: libcore FDBigInteger.java#quoRemIteration, addAndCmp
fn natural_digits(scaled: &Scaled, estimate: i32) -> GeneratedDigits {
    let s = Natural::new(1, scaled.s5, scaled.s2);
    let tens = Natural::new(1, scaled.s5 + 1, scaled.s2 + 1);
    let mut b = Natural::new(scaled.fraction, scaled.b5, scaled.b2);
    let mut m = Natural::new(1, scaled.b5, scaled.m2);
    let mut generated = generate_digits(estimate, || {
        let mut digit = 0;
        while b.compare(&s) != Ordering::Less {
            b.subtract(&s);
            digit += 1;
        }
        b.multiply(10);
        m.multiply(10);
        let low = b.compare(&m) == Ordering::Less;
        let high = b.plus(&m).compare(&tens) != Ordering::Less;
        (digit, low, high)
    });
    generated.remainder = b.plus(&b).compare(&tens);
    generated
}

// cite: libcore FloatingDecimal.java#dtoa
fn generate_digits(
    estimate: i32,
    mut next_digit: impl FnMut() -> (u8, bool, bool),
) -> GeneratedDigits {
    let mut digits = Vec::new();
    let mut decimal_exponent = estimate;
    let (digit, mut low, mut high) = next_digit();
    if digit == 0 && !high {
        decimal_exponent -= 1;
    } else {
        digits.push(b'0' + digit);
    }
    if !(-3..8).contains(&decimal_exponent) {
        low = false;
        high = false;
    }
    while !low && !high {
        let (digit, next_low, next_high) = next_digit();
        digits.push(b'0' + digit);
        low = next_low;
        high = next_high;
    }
    GeneratedDigits {
        digits,
        decimal_exponent,
        low,
        high,
        remainder: Ordering::Equal,
    }
}

// cite: libcore FloatingDecimal.java#dtoa, roundup
fn round_digits(generated: GeneratedDigits) -> DecimalDigits {
    let mut digits = generated.digits;
    let mut exponent = generated.decimal_exponent + 1;
    let last_is_odd = digits.last().is_some_and(|digit| digit & 1 != 0);
    let round_up = generated.high
        && (!generated.low
            || match generated.remainder {
                Ordering::Less => false,
                Ordering::Equal => last_is_odd,
                Ordering::Greater => true,
            });
    if round_up {
        match digits.iter().rposition(|digit| *digit != b'9') {
            Some(index) => {
                digits[index] += 1;
                digits[index + 1..].fill(b'0');
            }
            None => {
                digits.fill(b'0');
                digits[0] = b'1';
                exponent += 1;
            }
        }
    }
    DecimalDigits { digits, exponent }
}

// cite: libcore FloatingDecimal.java#getChars
fn format_digits(negative: bool, decimal: &DecimalDigits) -> String {
    let digits = std::str::from_utf8(&decimal.digits).expect("ASCII digits");
    let sign = if negative { "-" } else { "" };
    match decimal.exponent {
        exponent @ 1..=7 => {
            let whole = exponent as usize;
            let fraction = digits.get(whole..).filter(|rest| !rest.is_empty());
            format!(
                "{sign}{:0<whole$}.{}",
                &digits[..whole.min(digits.len())],
                fraction.unwrap_or("0")
            )
        }
        exponent @ -2..=0 => format!("{sign}0.{}{digits}", "0".repeat(-exponent as usize)),
        exponent => {
            let (first, rest) = digits.split_at(1);
            let rest = if rest.is_empty() { "0" } else { rest };
            format!("{sign}{first}.{rest}E{}", exponent - 1)
        }
    }
}

struct Natural(Vec<u32>);

impl Natural {
    fn new(value: u64, fives: i32, twos: i32) -> Self {
        let mut natural = Self(vec![0; twos as usize / 32]);
        natural.0.extend([value as u32, (value >> 32) as u32]);
        natural.multiply(1 << (twos % 32));
        for _ in 0..fives {
            natural.multiply(5);
        }
        natural
    }

    fn multiply(&mut self, factor: u32) {
        let mut carry = 0u64;
        for limb in &mut self.0 {
            let product = u64::from(*limb) * u64::from(factor) + carry;
            *limb = product as u32;
            carry = product >> 32;
        }
        self.0.push(carry as u32);
        self.trim();
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }

    fn plus(&self, other: &Self) -> Self {
        let length = self.0.len().max(other.0.len()) + 1;
        let mut carry = 0u64;
        let limbs = (0..length).map(|index| {
            let limb = |natural: &Self| u64::from(natural.0.get(index).copied().unwrap_or(0));
            let sum = limb(self) + limb(other) + carry;
            carry = sum >> 32;
            sum as u32
        });
        let mut natural = Self(limbs.collect());
        natural.trim();
        natural
    }

    fn subtract(&mut self, other: &Self) {
        let mut borrow = false;
        for (index, limb) in self.0.iter_mut().enumerate() {
            let taken = other.0.get(index).copied().unwrap_or(0);
            let (partial, first) = limb.overflowing_sub(taken);
            let (result, second) = partial.overflowing_sub(u32::from(borrow));
            *limb = result;
            borrow = first || second;
        }
        self.trim();
    }
}
