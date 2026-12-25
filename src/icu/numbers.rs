use std::ffi::{c_char, CString};

use super::{functions, text, wide, Functions, Object, Status, TEXT_CAPACITY};

const STYLE_NUMBER_PATTERN: i32 = 0;
const SYMBOLS: i32 = 28;
const GROUPING_SYMBOL: usize = 1;
const INTEGER_FIELD: i32 = 0;
const GROUPING_FIELD: i32 = 6;
const FIELDS: i32 = 11;
const ATTRIBUTES: std::ops::Range<i32> = 0..23;
const ROUNDING_INCREMENT: i32 = 12;
const CURRENCY_MARK: char = '\u{a4}';
const NO_BREAK_SPACE: u16 = 0xa0;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Attribute {
    ParseIntegerOnly = 0,
    GroupingUsed = 1,
    DecimalAlwaysShown = 2,
    MaximumIntegerDigits = 3,
    MinimumIntegerDigits = 4,
    MaximumFractionDigits = 6,
    MinimumFractionDigits = 7,
    Multiplier = 9,
    GroupingSize = 10,
    RoundingMode = 11,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Affix {
    PositivePrefix = 0,
    PositiveSuffix = 1,
    NegativePrefix = 2,
    NegativeSuffix = 3,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParsedNumber {
    Long(i64),
    Double(f64),
    Decimal(String),
}

#[repr(C)]
pub(super) struct FieldPosition {
    field: i32,
    begin: i32,
    end: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberField {
    pub(crate) field: i32,
    pub(crate) begin: usize,
    pub(crate) end: usize,
}

pub(crate) struct NumberFormat {
    functions: &'static Functions,
    object: Object,
}

impl NumberFormat {
    fn open(locale: &str, style: i32, pattern: &str) -> Option<Self> {
        let functions = functions()?;
        let locale = CString::new(locale).ok()?;
        let pattern = wide(pattern);
        let object = Object::open(functions.unum_close, |status| unsafe {
            (functions.unum_open)(
                style,
                pattern.as_ptr(),
                -1,
                locale.as_ptr(),
                std::ptr::null_mut(),
                status,
            )
        })?;
        Some(Self { functions, object })
    }

    // cite: libcore DecimalFormatData.java#DecimalFormatData
    pub(crate) fn with_style(locale: &str, style: i32) -> Option<Self> {
        Self::open(locale, style + 1, "")
    }

    pub(crate) fn with_pattern(locale: &str, pattern: &str) -> Option<Self> {
        Self::open(locale, STYLE_NUMBER_PATTERN, pattern)
    }

    pub(crate) fn copy(&self) -> Option<Self> {
        let object = Object::open(self.functions.unum_close, |status| unsafe {
            (self.functions.unum_clone)(self.object.handle, status)
        })?;
        Some(Self {
            functions: self.functions,
            object,
        })
    }

    pub(crate) fn attribute(&self, attribute: Attribute) -> i32 {
        unsafe { (self.functions.unum_getAttribute)(self.object.handle, attribute as i32) }
    }

    pub(crate) fn set_attribute(&self, attribute: Attribute, value: i32) {
        unsafe { (self.functions.unum_setAttribute)(self.object.handle, attribute as i32, value) }
    }

    pub(crate) fn rounding_increment(&self) -> f64 {
        unsafe { (self.functions.unum_getDoubleAttribute)(self.object.handle, ROUNDING_INCREMENT) }
    }

    pub(crate) fn affix(&self, affix: Affix) -> Option<String> {
        text(|buffer, capacity, status| unsafe {
            (self.functions.unum_getTextAttribute)(
                self.object.handle,
                affix as i32,
                buffer,
                capacity,
                status,
            )
        })
    }

    pub(crate) fn set_affix(&self, affix: Affix, value: &str) -> Option<()> {
        let value = wide(value);
        self.change(|status| unsafe {
            (self.functions.unum_setTextAttribute)(
                self.object.handle,
                affix as i32,
                value.as_ptr(),
                -1,
                status,
            )
        })
    }

    pub(crate) fn symbols(&self) -> Option<Vec<String>> {
        (0..SYMBOLS).map(|symbol| self.symbol(symbol)).collect()
    }

    fn symbol(&self, symbol: i32) -> Option<String> {
        text(|buffer, capacity, status| unsafe {
            (self.functions.unum_getSymbol)(self.object.handle, symbol, buffer, capacity, status)
        })
    }

    pub(crate) fn set_symbols(&self, values: &[String]) -> Option<()> {
        for (symbol, value) in (0..SYMBOLS).zip(values) {
            if self.symbol(symbol)? != *value {
                let value = wide(value);
                self.change(|status| unsafe {
                    (self.functions.unum_setSymbol)(
                        self.object.handle,
                        symbol,
                        value.as_ptr(),
                        -1,
                        status,
                    )
                })?;
            }
        }
        Some(())
    }

    pub(crate) fn pattern(&self, localized: bool) -> Option<String> {
        text(|buffer, capacity, status| unsafe {
            (self.functions.unum_toPattern)(
                self.object.handle,
                localized as i8,
                buffer,
                capacity,
                status,
            )
        })
    }

    pub(crate) fn apply_pattern(&self, localized: bool, pattern: &str) -> Option<()> {
        let pattern = wide(pattern);
        self.change(|status| unsafe {
            (self.functions.unum_applyPattern)(
                self.object.handle,
                localized as i8,
                pattern.as_ptr(),
                -1,
                std::ptr::null_mut(),
                status,
            )
        })
    }

    fn change(&self, change: impl FnOnce(*mut Status)) -> Option<()> {
        let mut status = 0;
        change(&mut status);
        (status <= 0).then_some(())
    }

    pub(crate) fn format(&self, number: &str, field: i32) -> Option<(String, NumberField)> {
        let mut position = FieldPosition {
            field,
            begin: 0,
            end: 0,
        };
        let formatted = text(|buffer, capacity, status| unsafe {
            (self.functions.unum_formatDecimal)(
                self.object.handle,
                number.as_ptr().cast(),
                number.len() as i32,
                buffer,
                capacity,
                &mut position,
                status,
            )
        })?;
        let mut found = NumberField {
            field,
            begin: position.begin as usize,
            end: position.end as usize,
        };
        let Some(space) = self.added_currency_space(number, &formatted) else {
            return Some((formatted, found));
        };
        let mut units: Vec<u16> = formatted.encode_utf16().collect();
        units.remove(space);
        found.begin -= usize::from(found.begin > space);
        found.end -= usize::from(found.end > space);
        Some((String::from_utf16_lossy(&units), found))
    }

    // cite: libcore DecimalFormatSymbols.java#getIcuDecimalFormatSymbols
    fn added_currency_space(&self, number: &str, formatted: &str) -> Option<usize> {
        if !self.pattern(false)?.contains(CURRENCY_MARK) {
            return None;
        }
        let (prefix, suffix) = if number.starts_with('-') {
            (Affix::NegativePrefix, Affix::NegativeSuffix)
        } else {
            (Affix::PositivePrefix, Affix::PositiveSuffix)
        };
        let after_prefix = self.affix(prefix)?.encode_utf16().count();
        let suffix = self.affix(suffix)?.encode_utf16().count();
        let units: Vec<u16> = formatted.encode_utf16().collect();
        let before_suffix = units.len().checked_sub(suffix + 1)?;
        [after_prefix, before_suffix]
            .into_iter()
            .find(|index| units.get(*index) == Some(&NO_BREAK_SPACE))
    }

    // cite: libcore DecimalFormat.java#formatToCharacterIterator
    pub(crate) fn fields(&self, number: &str) -> Option<(String, Vec<NumberField>)> {
        let mut fields = Vec::new();
        let mut result = String::new();
        for field in 0..FIELDS {
            let (formatted, found) = self.format(number, field)?;
            if found.begin < found.end && field != GROUPING_FIELD {
                fields.push(found);
            }
            result = formatted;
        }
        if let Some(integer) = fields.iter().find(|found| found.field == INTEGER_FIELD) {
            let units: Vec<u16> = result.encode_utf16().collect();
            let separator: Vec<u16> = self.symbols()?[GROUPING_SYMBOL].encode_utf16().collect();
            let separators: Vec<NumberField> = (integer.begin..integer.end)
                .filter(|begin| units[*begin..].starts_with(&separator))
                .map(|begin| NumberField {
                    field: GROUPING_FIELD,
                    begin,
                    end: begin + separator.len(),
                })
                .collect();
            fields.extend(separators);
        }
        Some((result, fields))
    }

    // cite: libcore DecimalFormat.java#parse
    pub(crate) fn parse(
        &self,
        number: &str,
        start: i32,
    ) -> std::result::Result<(ParsedNumber, i32), i32> {
        let number = wide(number);
        let mut buffer = [0u8; TEXT_CAPACITY];
        let (mut status, mut position) = (0, start);
        let length = unsafe {
            (self.functions.unum_parseDecimal)(
                self.object.handle,
                number.as_ptr(),
                -1,
                &mut position,
                buffer.as_mut_ptr().cast::<c_char>(),
                TEXT_CAPACITY as i32,
                &mut status,
            )
        };
        if status > 0 {
            return Err(position);
        }
        let decimal = String::from_utf8_lossy(&buffer[..length as usize]).into_owned();
        let parsed = match decimal_as_long(&decimal) {
            Some(value) if value != 0 => ParsedNumber::Long(value),
            None if decimal.ends_with(|last: char| last.is_ascii_digit()) => {
                ParsedNumber::Decimal(decimal)
            }
            _ => {
                let (mut status, mut position) = (0, start);
                let value = unsafe {
                    (self.functions.unum_parseDouble)(
                        self.object.handle,
                        number.as_ptr(),
                        -1,
                        &mut position,
                        &mut status,
                    )
                };
                if value == 0.0 && value.is_sign_positive() {
                    ParsedNumber::Long(0)
                } else {
                    ParsedNumber::Double(value)
                }
            }
        };
        Ok((parsed, position))
    }

    pub(crate) fn formats_like(&self, other: &Self) -> bool {
        let same = |attribute| unsafe {
            (self.functions.unum_getAttribute)(self.object.handle, attribute)
                == (self.functions.unum_getAttribute)(other.object.handle, attribute)
        };
        ATTRIBUTES.into_iter().all(same)
            && self.pattern(false) == other.pattern(false)
            && self.symbols() == other.symbols()
    }
}

fn decimal_as_long(decimal: &str) -> Option<i64> {
    let (digits, exponent) = decimal.split_once("E+").unwrap_or((decimal, "0"));
    let (integer, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let zeros = exponent
        .parse::<usize>()
        .ok()?
        .checked_sub(fraction.len())?;
    if zeros > 18 {
        return None;
    }
    format!("{integer}{fraction}{}", "0".repeat(zeros))
        .parse()
        .ok()
}

// cite: libcore DecimalFormatData.java#loadPatternSeparator
pub(crate) fn numbering_system(locale: &str) -> Option<(bool, i32)> {
    let functions = functions()?;
    let locale = CString::new(locale).ok()?;
    let system = Object::open(functions.unumsys_close, |status| unsafe {
        (functions.unumsys_open)(locale.as_ptr(), status)
    })?;
    unsafe {
        Some((
            (functions.unumsys_isAlgorithmic)(system.handle) != 0,
            (functions.unumsys_getRadix)(system.handle),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: libcore DecimalFormat.java#parse
    #[test]
    fn whole_decimals_become_longs() {
        assert_eq!(decimal_as_long("-1000"), Some(-1000));
        assert_eq!(decimal_as_long("1.25E+3"), Some(1250));
        assert_eq!(decimal_as_long("1.25E+1"), None);
        assert_eq!(decimal_as_long("0.5"), None);
        assert_eq!(decimal_as_long("9223372036854775807"), Some(i64::MAX));
        assert_eq!(decimal_as_long("9.223372036854775808E+18"), None);
        assert_eq!(decimal_as_long("1E+1000"), None);
        assert_eq!(decimal_as_long("Infinity"), None);
    }
}
