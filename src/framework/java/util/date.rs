use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT,
    ACC_PUBLIC,
};

// cite: libcore Calendar.java#Calendar
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/util/Calendar;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[
        "Ljava/io/Serializable;",
        "Ljava/lang/Cloneable;",
        "Ljava/lang/Comparable;",
    ],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[
        StaticFieldSpec {
            name: "ERA",
            type_descriptor: "I",
            value: StaticFieldValue::Int(0),
        },
        StaticFieldSpec {
            name: "YEAR",
            type_descriptor: "I",
            value: StaticFieldValue::Int(1),
        },
        StaticFieldSpec {
            name: "MONTH",
            type_descriptor: "I",
            value: StaticFieldValue::Int(2),
        },
        StaticFieldSpec {
            name: "WEEK_OF_YEAR",
            type_descriptor: "I",
            value: StaticFieldValue::Int(3),
        },
        StaticFieldSpec {
            name: "WEEK_OF_MONTH",
            type_descriptor: "I",
            value: StaticFieldValue::Int(4),
        },
        StaticFieldSpec {
            name: "DATE",
            type_descriptor: "I",
            value: StaticFieldValue::Int(5),
        },
        StaticFieldSpec {
            name: "DAY_OF_MONTH",
            type_descriptor: "I",
            value: StaticFieldValue::Int(5),
        },
        StaticFieldSpec {
            name: "DAY_OF_YEAR",
            type_descriptor: "I",
            value: StaticFieldValue::Int(6),
        },
        StaticFieldSpec {
            name: "DAY_OF_WEEK",
            type_descriptor: "I",
            value: StaticFieldValue::Int(7),
        },
        StaticFieldSpec {
            name: "AM_PM",
            type_descriptor: "I",
            value: StaticFieldValue::Int(9),
        },
        StaticFieldSpec {
            name: "HOUR",
            type_descriptor: "I",
            value: StaticFieldValue::Int(10),
        },
        StaticFieldSpec {
            name: "HOUR_OF_DAY",
            type_descriptor: "I",
            value: StaticFieldValue::Int(11),
        },
        StaticFieldSpec {
            name: "MINUTE",
            type_descriptor: "I",
            value: StaticFieldValue::Int(12),
        },
        StaticFieldSpec {
            name: "SECOND",
            type_descriptor: "I",
            value: StaticFieldValue::Int(13),
        },
        StaticFieldSpec {
            name: "MILLISECOND",
            type_descriptor: "I",
            value: StaticFieldValue::Int(14),
        },
        StaticFieldSpec {
            name: "ZONE_OFFSET",
            type_descriptor: "I",
            value: StaticFieldValue::Int(15),
        },
        StaticFieldSpec {
            name: "DST_OFFSET",
            type_descriptor: "I",
            value: StaticFieldValue::Int(16),
        },
    ],
    instance_fields: &[],
    methods: &[
        // cite: libcore Calendar.java#getInstance, get, setTimeInMillis, getTimeInMillis, setTime, getTime, set, clear
        MethodSpec {
            name: "getInstance",
            proto: "()Ljava/util/Calendar;",
            handler: calendar_get_instance,
        },
        MethodSpec {
            name: "getInstance",
            proto: "(Ljava/util/TimeZone;)Ljava/util/Calendar;",
            handler: calendar_get_instance,
        },
        MethodSpec {
            name: "getInstance",
            proto: "(Ljava/util/Locale;)Ljava/util/Calendar;",
            handler: calendar_get_instance,
        },
        MethodSpec {
            name: "getInstance",
            proto: "(Ljava/util/TimeZone;Ljava/util/Locale;)Ljava/util/Calendar;",
            handler: calendar_get_instance,
        },
        MethodSpec {
            name: "setTimeInMillis",
            proto: "(J)V",
            handler: calendar_set_time_in_millis,
        },
        MethodSpec {
            name: "getTimeInMillis",
            proto: "()J",
            handler: calendar_get_time_in_millis,
        },
        MethodSpec {
            name: "setTime",
            proto: "(Ljava/util/Date;)V",
            handler: calendar_set_time,
        },
        MethodSpec {
            name: "getTime",
            proto: "()Ljava/util/Date;",
            handler: calendar_get_time,
        },
        MethodSpec {
            name: "get",
            proto: "(I)I",
            handler: calendar_get,
        },
        MethodSpec {
            name: "set",
            proto: "(II)V",
            handler: calendar_set_field,
        },
        MethodSpec {
            name: "clear",
            proto: "()V",
            handler: calendar_clear,
        },
    ],
}];

fn calendar_time_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/Calendar;".to_owned(),
        name: "time".to_owned(),
        type_descriptor: "J".to_owned(),
    }
}

fn civil_from_days(days_since_epoch: i64) -> (i32, i32, i32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as i32, d as i32)
}

fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + (day as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn calendar_millis(call: &FrameworkCall<'_>, receiver: &DexValue) -> i64 {
    match call.read_field(receiver, &calendar_time_field()) {
        Some(DexValue::Long(ms)) => ms,
        _ => call.vm().current_wall_clock_millis(),
    }
}

// cite: libcore Calendar.java#getInstance
fn calendar_get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let cal = call.alloc_object("Ljava/util/Calendar;");
    let now = call.vm().current_wall_clock_millis();
    let _ = call.write_field(&cal, &calendar_time_field(), DexValue::Long(now));
    Ok(Some(DexExecutionResult::Value(cal)))
}

// cite: libcore Calendar.java#setTimeInMillis
fn calendar_set_time_in_millis(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let millis = match args.get(1) {
        Some(DexValue::Long(v)) => *v,
        Some(DexValue::Int(v)) => i64::from(*v),
        _ => return Ok(None),
    };
    let _ = call.write_field(receiver, &calendar_time_field(), DexValue::Long(millis));
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Calendar.java#getTimeInMillis
fn calendar_get_time_in_millis(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        calendar_millis(call, receiver),
    ))))
}

// cite: libcore Calendar.java#setTime
fn calendar_set_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, date]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(date) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let (vm, depth) = (call.vm(), call.depth());
    let millis = export!(vm.try_java_method(date, "getTime", &[], "J", &[], depth));
    let _ = call.write_field(receiver, &calendar_time_field(), millis);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Calendar.java#getTime
fn calendar_get_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let millis = calendar_millis(call, receiver);
    let date = call.vm().new_java_object(
        "Ljava/util/Date;",
        &["J"],
        &[DexValue::Long(millis)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(date)))
}

// cite: libcore GregorianCalendar.java#computeFields
// cite: libcore Calendar.java#get
fn calendar_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(field)]) = call.args() else {
        return Ok(None);
    };
    let millis = calendar_millis(call, receiver);
    let days = millis.div_euclid(86_400_000);
    let ms_of_day = millis.rem_euclid(86_400_000);
    let (year, month_1, day) = civil_from_days(days);
    let jan1_days = days_from_civil(year, 1, 1);
    let day_of_year = (days - jan1_days + 1) as i32;
    let day_of_week = ((days + 4).rem_euclid(7) + 1) as i32;
    let hour_of_day = (ms_of_day / 3_600_000) as i32;
    let minute = ((ms_of_day % 3_600_000) / 60_000) as i32;
    let second = ((ms_of_day % 60_000) / 1_000) as i32;
    let millisecond = (ms_of_day % 1_000) as i32;

    let value = match *field {
        0 => i32::from(year > 0),
        1 => {
            if year > 0 {
                year
            } else {
                1 - year
            }
        }
        2 => month_1 - 1,
        3 => ((day_of_year - 1) / 7) + 1,
        4 => ((day - 1) / 7) + 1,
        5 => day,
        6 => day_of_year,
        7 => day_of_week,
        8 => ((day - 1) / 7) + 1,
        9 => i32::from(hour_of_day >= 12),
        10 => hour_of_day % 12,
        11 => hour_of_day,
        12 => minute,
        13 => second,
        14 => millisecond,
        15 | 16 => 0,
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: libcore GregorianCalendar.java#computeTime
// cite: libcore Calendar.java#set
fn calendar_set_field(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(field), DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let millis = calendar_millis(call, receiver);
    let days = millis.div_euclid(86_400_000);
    let ms_of_day = millis.rem_euclid(86_400_000);
    let (mut year, mut month_1, mut day) = civil_from_days(days);
    let mut hour = (ms_of_day / 3_600_000) as i32;
    let mut minute = ((ms_of_day % 3_600_000) / 60_000) as i32;
    let mut second = ((ms_of_day % 60_000) / 1_000) as i32;
    let mut ms = (ms_of_day % 1_000) as i32;
    match *field {
        1 => year = *val,
        2 => month_1 = *val + 1,
        5 => day = *val,
        11 => hour = *val,
        12 => minute = *val,
        13 => second = *val,
        14 => ms = *val,
        _ => {}
    }
    let new_days = days_from_civil(year, month_1, day);
    let new_millis = new_days * 86_400_000
        + i64::from(hour) * 3_600_000
        + i64::from(minute) * 60_000
        + i64::from(second) * 1_000
        + i64::from(ms);
    let _ = call.write_field(receiver, &calendar_time_field(), DexValue::Long(new_millis));
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Calendar.java#clear
fn calendar_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let _ = call.write_field(receiver, &calendar_time_field(), DexValue::Long(0));
    Ok(Some(DexExecutionResult::Void))
}
