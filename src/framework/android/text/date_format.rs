use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::{FenestraError, Result};
use crate::framework::java::util::time_zone::local_millis;
use crate::framework::java_calls::{guest, GuestFlow};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base DateFormat.java#DateFormat, is24HourFormat, getBestDateTimePattern, format
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/text/format/DateFormat;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "is24HourFormat",
            proto: "(Landroid/content/Context;)Z",
            handler: is_24_hour_format,
        },
        MethodSpec {
            name: "getBestDateTimePattern",
            proto: "(Ljava/util/Locale;Ljava/lang/String;)Ljava/lang/String;",
            handler: get_best_date_time_pattern,
        },
        MethodSpec {
            name: "format",
            proto: "(Ljava/lang/CharSequence;J)Ljava/lang/CharSequence;",
            handler: format_millis,
        },
        MethodSpec {
            name: "format",
            proto: "(Ljava/lang/CharSequence;Ljava/util/Date;)Ljava/lang/CharSequence;",
            handler: format_date,
        },
    ],
}];

fn is_24_hour_format(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(i32::from(is_24_hour()))))
}

// cite: frameworks-base DateFormat.java#is24HourFormat
// cite: frameworks-base Settings.java#TIME_12_24
pub(crate) fn time_12_24() -> &'static str {
    if is_24_hour() {
        "24"
    } else {
        "12"
    }
}

pub(crate) fn is_24_hour() -> bool {
    host_short_time_pattern().is_some_and(|pattern| pattern.contains('H'))
}

#[cfg(windows)]
fn host_short_time_pattern() -> Option<String> {
    use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSHORTTIME};

    let mut buffer = [0_u16; 80];
    // SAFETY: a null name means the user's locale, and the length is the buffer's.
    let length = unsafe {
        GetLocaleInfoEx(
            std::ptr::null(),
            LOCALE_SSHORTTIME,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    let text = buffer.get(..usize::try_from(length).ok()?.checked_sub(1)?)?;
    Some(String::from_utf16_lossy(text))
}

#[cfg(not(windows))]
fn host_short_time_pattern() -> Option<String> {
    None
}

// cite: frameworks-base DateFormat.java#getBestDateTimePattern
fn get_best_date_time_pattern(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(skeleton) = call.arg(1).and_then(|v| call.vm().string_text(v)) else {
        return Ok(None);
    };
    let pattern = match skeleton.as_str() {
        "yMMMd" | "MMMdy" => "MMM d, y",
        "yMMMMd" => "MMMM d, y",
        "MMMd" | "dMMM" => "MMM d",
        "yMd" => "M/d/y",
        "Hm" => "HH:mm",
        "Hms" => "HH:mm:ss",
        "hm" => "h:mm a",
        "hms" => "h:mm:ss a",
        "jm" => "h:mm a",
        "jms" => "h:mm:ss a",
        "yMMMdhm" | "yMMMdjm" => "MMM d, y, h:mm a",
        "MMMdhm" | "MMMdjm" => "MMM d, h:mm a",
        _ => skeleton.as_str(),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        pattern,
    )))))
}

// cite: frameworks-base DateFormat.java#format
fn format_millis(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (format_arg, millis) = match args {
        [fmt, DexValue::Long(ms)] => (fmt, *ms),
        [fmt, DexValue::Long(ms), DexValue::Long(_)] => (fmt, *ms),
        _ => return Ok(None),
    };
    if matches!(format_arg, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(pattern) = call.char_sequence_text(format_arg) else {
        return Ok(None);
    };
    formatted(call, &pattern, millis)
}

fn formatted(
    call: &FrameworkCall<'_>,
    pattern: &str,
    millis: i64,
) -> Result<Option<DexExecutionResult>> {
    Ok(local_millis(call, millis).map(|millis| {
        let text = format_epoch_millis(pattern, millis);
        DexExecutionResult::Value(DexValue::String(Rc::from(text)))
    }))
}

// cite: frameworks-base DateFormat.java#format
fn format_date(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([format_arg, date_arg]) = call.args() else {
        return Ok(None);
    };
    if matches!(format_arg, DexValue::Null) || matches!(date_arg, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(pattern) = call.char_sequence_text(format_arg) else {
        return Ok(None);
    };
    let millis = match read_date_millis(call, date_arg)? {
        Ok(millis) => millis,
        Err(thrown) => return Ok(Some(thrown)),
    };
    formatted(call, &pattern, millis)
}

// cite: libcore Date.java#getTime
fn read_date_millis(call: &FrameworkCall<'_>, date: &DexValue) -> Result<GuestFlow<i64>> {
    let millis = guest!(call
        .vm()
        .try_java_method(date, "getTime", &[], "J", &[], call.depth()));
    match millis {
        DexValue::Long(millis) => Ok(Ok(millis)),
        other => Err(FenestraError::new(format!(
            "Date.getTime returned {other:?}, not a long"
        ))),
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

pub(crate) fn format_epoch_millis(pattern: &str, millis: i64) -> String {
    const SHORT_MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const LONG_MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const SHORT_DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const LONG_DAYS: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];

    let total_secs = millis.div_euclid(1000);
    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400) as u32;
    let (year, month, day) = civil_from_days(days);
    let dow = days.rem_euclid(7) as usize;
    let hour24 = secs_of_day / 3600;
    let minute = (secs_of_day / 60) % 60;
    let second = secs_of_day % 60;
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };

    let mut out = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\'' {
            i += 1;
            if i < chars.len() && chars[i] == '\'' {
                out.push('\'');
                i += 1;
                continue;
            }
            while i < chars.len() {
                if chars[i] == '\'' {
                    if i + 1 < chars.len() && chars[i + 1] == '\'' {
                        out.push('\'');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    out.push(chars[i]);
                    i += 1;
                }
            }
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i] == ch {
                i += 1;
            }
            let count = i - start;
            match ch {
                'y' => {
                    if count == 2 {
                        out.push_str(&format!("{:02}", year.rem_euclid(100)));
                    } else {
                        out.push_str(&format!("{year:0width$}", width = count));
                    }
                }
                'M' | 'L' => match count {
                    1 => out.push_str(&format!("{month}")),
                    2 => out.push_str(&format!("{month:02}")),
                    3 => out.push_str(SHORT_MONTHS[(month as usize).saturating_sub(1).min(11)]),
                    _ => out.push_str(LONG_MONTHS[(month as usize).saturating_sub(1).min(11)]),
                },
                'd' => out.push_str(&format!("{day:0width$}", width = count)),
                'E' => {
                    if count >= 4 {
                        out.push_str(LONG_DAYS[dow]);
                    } else {
                        out.push_str(SHORT_DAYS[dow]);
                    }
                }
                'H' | 'k' => out.push_str(&format!("{hour24:0width$}", width = count)),
                'h' => out.push_str(&format!("{hour12:0width$}", width = count)),
                'K' => out.push_str(&format!("{:0width$}", hour24 % 12, width = count)),
                'm' => out.push_str(&format!("{minute:0width$}", width = count)),
                's' => out.push_str(&format!("{second:0width$}", width = count)),
                'a' | 'A' => out.push_str(if hour24 < 12 { "AM" } else { "PM" }),
                _ => {
                    for _ in 0..count {
                        out.push(ch);
                    }
                }
            }
        } else {
            out.push(ch);
            i += 1;
        }
    }
    out
}
