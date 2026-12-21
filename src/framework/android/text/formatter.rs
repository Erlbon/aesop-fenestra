use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const FLAG_SHORTER: u32 = 1 << 0;
const UNIT: f32 = 1000.0;
const UNIT_SYMBOLS: [&str; 6] = ["B", "kB", "MB", "GB", "TB", "PB"];

// cite: frameworks-base Formatter.java#formatFileSize, formatShortFileSize, RoundedBytesResult, roundBytes, formatRoundedBytesResult
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/text/format/Formatter;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "formatFileSize",
            proto: "(Landroid/content/Context;J)Ljava/lang/String;",
            handler: format_file_size,
        },
        MethodSpec {
            name: "formatShortFileSize",
            proto: "(Landroid/content/Context;J)Ljava/lang/String;",
            handler: format_short_file_size,
        },
    ],
}];

fn format_file_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    format_with_flags(call, 0)
}

fn format_short_file_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    format_with_flags(call, FLAG_SHORTER)
}

fn format_with_flags(
    call: &mut FrameworkCall<'_>,
    flags: u32,
) -> Result<Option<DexExecutionResult>> {
    let Some([context, DexValue::Long(size_bytes), ..]) = call.args() else {
        return Ok(None);
    };
    let text = if matches!(context, DexValue::Null) {
        String::new()
    } else {
        round_bytes(*size_bytes, flags)
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text.as_str(),
    )))))
}

// cite: frameworks-base Formatter.java#roundBytes
fn round_bytes(size_bytes: i64, flags: u32) -> String {
    let is_negative = size_bytes < 0;
    let mut result = (size_bytes as f32).abs();
    let mut unit_index = 0;
    let mut mult = 1_u64;
    while result > 900.0 && unit_index + 1 < UNIT_SYMBOLS.len() {
        unit_index += 1;
        mult *= 1000;
        result /= UNIT;
    }
    let fraction_digits = if mult == 1 || result >= 100.0 {
        0
    } else if result < 1.0 {
        2
    } else if result < 10.0 {
        if flags & FLAG_SHORTER != 0 {
            1
        } else {
            2
        }
    } else if flags & FLAG_SHORTER != 0 {
        0
    } else {
        2
    };
    let number = format_half_up(f64::from(result), fraction_digits);
    let sign = if is_negative { "-" } else { "" };
    format!("{sign}{number} {}", UNIT_SYMBOLS[unit_index])
}

// cite: frameworks-base Formatter.java#getNumberFormatter
fn format_half_up(value: f64, digits: usize) -> String {
    let exact = format!("{value:.40}");
    let (integer, fraction) = exact.split_once('.').unwrap_or((exact.as_str(), ""));
    let round_up = fraction.as_bytes()[digits] >= b'5';
    let mut kept: Vec<u8> = integer
        .bytes()
        .chain(fraction.bytes().take(digits))
        .collect();
    if round_up {
        let mut position = kept.len();
        loop {
            if position == 0 {
                kept.insert(0, b'1');
                break;
            }
            position -= 1;
            if kept[position] == b'9' {
                kept[position] = b'0';
            } else {
                kept[position] += 1;
                break;
            }
        }
    }
    let split = kept.len() - digits;
    let whole = String::from_utf8_lossy(&kept[..split]).into_owned();
    if digits == 0 {
        whole
    } else {
        format!("{whole}.{}", String::from_utf8_lossy(&kept[split..]))
    }
}
