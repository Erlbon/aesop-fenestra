use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::text::date_format::format_epoch_millis;
use crate::framework::java::util::time_zone::local_millis;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const SECOND_IN_MILLIS: i64 = 1000;
const MINUTE_IN_MILLIS: i64 = SECOND_IN_MILLIS * 60;
const HOUR_IN_MILLIS: i64 = MINUTE_IN_MILLIS * 60;
const DAY_IN_MILLIS: i64 = HOUR_IN_MILLIS * 24;
const WEEK_IN_MILLIS: i64 = DAY_IN_MILLIS * 7;

const FORMAT_SHOW_YEAR: i32 = 0x00004;
const FORMAT_NO_YEAR: i32 = 0x00008;
const FORMAT_SHOW_DATE: i32 = 0x00010;
const FORMAT_ABBREV_MONTH: i32 = 0x10000;
const FORMAT_ABBREV_RELATIVE: i32 = 0x40000;
const FORMAT_ABBREV_ALL: i32 = 0x80000;

// cite: frameworks-base DateUtils.java#getRelativeTimeSpanString, MINUTE_IN_MILLIS, FORMAT_SHOW_DATE, FORMAT_SHOW_YEAR, FORMAT_ABBREV_MONTH
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/text/format/DateUtils;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "getRelativeTimeSpanString",
            proto: "(JJJ)Ljava/lang/CharSequence;",
            handler: relative_time_span_default_flags,
        },
        MethodSpec {
            name: "getRelativeTimeSpanString",
            proto: "(JJJI)Ljava/lang/CharSequence;",
            handler: relative_time_span,
        },
    ],
}];

fn relative_time_span_default_flags(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Long(time), _, DexValue::Long(now), _, DexValue::Long(min_resolution), ..]) =
        call.args()
    else {
        return Ok(None);
    };
    let flags = FORMAT_SHOW_DATE | FORMAT_SHOW_YEAR | FORMAT_ABBREV_MONTH;
    Ok(
        relative_time_span_text(call, *time, *now, *min_resolution, flags)
            .map(|text| DexExecutionResult::Value(DexValue::String(Rc::from(text.as_str())))),
    )
}

fn relative_time_span(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Long(time), _, DexValue::Long(now), _, DexValue::Long(min_resolution), _, DexValue::Int(flags)],
    ) = call.args()
    else {
        return Ok(None);
    };
    Ok(
        relative_time_span_text(call, *time, *now, *min_resolution, *flags)
            .map(|text| DexExecutionResult::Value(DexValue::String(Rc::from(text.as_str())))),
    )
}

// cite: frameworks-base RelativeDateTimeFormatter.java#getRelativeTimeSpanString, dayDistance, Style, SHORT
// cite: frameworks-base DateUtilsBridge.java#toSkeleton
fn relative_time_span_text(
    call: &FrameworkCall<'_>,
    time: i64,
    now: i64,
    min_resolution: i64,
    mut flags: i32,
) -> Option<String> {
    let duration = (now - time).abs();
    let past = now >= time;
    let (local_time, local_now) = (local_millis(call, time)?, local_millis(call, now)?);
    let short_style = flags & (FORMAT_ABBREV_RELATIVE | FORMAT_ABBREV_ALL) != 0;
    let relative = |count: i64, unit: &str| {
        let abbreviation = match unit {
            "second" => Some("sec."),
            "minute" => Some("min."),
            "hour" => Some("hr."),
            "week" => Some("wk."),
            _ => None,
        };
        let noun = match abbreviation {
            Some(abbreviation) if short_style => abbreviation.to_owned(),
            _ if count == 1 => unit.to_owned(),
            _ => format!("{unit}s"),
        };
        Some(if past {
            format!("{count} {noun} ago")
        } else {
            format!("In {count} {noun}")
        })
    };

    if duration < MINUTE_IN_MILLIS && min_resolution < MINUTE_IN_MILLIS {
        relative(duration / SECOND_IN_MILLIS, "second")
    } else if duration < HOUR_IN_MILLIS && min_resolution < HOUR_IN_MILLIS {
        relative(duration / MINUTE_IN_MILLIS, "minute")
    } else if duration < DAY_IN_MILLIS && min_resolution < DAY_IN_MILLIS {
        relative(duration / HOUR_IN_MILLIS, "hour")
    } else if duration < WEEK_IN_MILLIS && min_resolution < WEEK_IN_MILLIS {
        let day = |local: i64| local.div_euclid(DAY_IN_MILLIS);
        let count = (day(local_time) - day(local_now)).abs();
        match count {
            0 => Some("Today".to_owned()),
            1 if past => Some("Yesterday".to_owned()),
            1 => Some("Tomorrow".to_owned()),
            _ => relative(count, "day"),
        }
    } else if min_resolution == WEEK_IN_MILLIS {
        relative(duration / WEEK_IN_MILLIS, "week")
    } else {
        let date_only = FORMAT_SHOW_DATE | FORMAT_SHOW_YEAR | FORMAT_NO_YEAR | FORMAT_ABBREV_MONTH;
        let others = FORMAT_ABBREV_ALL | FORMAT_ABBREV_RELATIVE;
        if flags & !(date_only | others) != 0 {
            return None;
        }
        if flags & (FORMAT_NO_YEAR | FORMAT_SHOW_YEAR) == 0 {
            if year_of_epoch_millis(local_time) != year_of_epoch_millis(local_now) {
                flags |= FORMAT_SHOW_YEAR;
            } else {
                flags |= FORMAT_NO_YEAR;
            }
        }
        let abbreviate_month = flags & (FORMAT_ABBREV_MONTH | FORMAT_ABBREV_ALL) != 0;
        let month = if abbreviate_month { "MMM" } else { "MMMM" };
        let pattern = if flags & FORMAT_SHOW_YEAR != 0 {
            format!("{month} d, y")
        } else {
            format!("{month} d")
        };
        Some(format_epoch_millis(&pattern, local_time))
    }
}

fn year_of_epoch_millis(millis: i64) -> String {
    format_epoch_millis("y", millis)
}
