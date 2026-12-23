use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ENUM, ACC_PUBLIC};

// cite: libcore TimeUnit.java#TimeUnit
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/util/concurrent/TimeUnit;",
    superclass: Some("Ljava/lang/Enum;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_ENUM,
    new_instance: None,
    enum_constants: &[
        "NANOSECONDS",
        "MICROSECONDS",
        "MILLISECONDS",
        "SECONDS",
        "MINUTES",
        "HOURS",
        "DAYS",
    ],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: libcore TimeUnit.java#toMillis, toMicros, toNanos, toSeconds, convert
        MethodSpec {
            name: "toMillis",
            proto: "(J)J",
            handler: to_millis,
        },
        MethodSpec {
            name: "toMicros",
            proto: "(J)J",
            handler: to_micros,
        },
        MethodSpec {
            name: "toNanos",
            proto: "(J)J",
            handler: to_nanos,
        },
        MethodSpec {
            name: "toSeconds",
            proto: "(J)J",
            handler: to_seconds,
        },
        MethodSpec {
            name: "convert",
            proto: "(JLjava/util/concurrent/TimeUnit;)J",
            handler: convert,
        },
    ],
}];

fn time_unit_reference_name(value: &DexValue) -> Option<&str> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    reference.strip_prefix("Ljava/util/concurrent/TimeUnit;.")
}

fn time_unit_argument<'a>(call: &'a FrameworkCall<'a>) -> Option<(&'a str, i64)> {
    let args = call.args()?;
    if args.len() != 3 {
        return None;
    }
    let unit = time_unit_reference_name(&args[0])?;
    let DexValue::Long(value) = args[1] else {
        return None;
    };
    let DexValue::Long(high_slot) = args[2] else {
        return None;
    };
    if value != high_slot {
        return None;
    }
    Some((unit, value))
}

fn time_unit_nanos(unit: &str) -> Option<i64> {
    match unit {
        "NANOSECONDS" => Some(1),
        "MICROSECONDS" => Some(1_000),
        "MILLISECONDS" => Some(1_000_000),
        "SECONDS" => Some(1_000_000_000),
        "MINUTES" => Some(60_000_000_000),
        "HOURS" => Some(3_600_000_000_000),
        "DAYS" => Some(86_400_000_000_000),
        _ => None,
    }
}

pub(crate) fn duration_to_nanos(amount: i64, unit: &DexValue) -> i64 {
    let scale = time_unit_reference_name(unit)
        .and_then(time_unit_nanos)
        .unwrap_or(1_000_000);
    saturating_i128_to_i64(i128::from(amount) * i128::from(scale))
}

fn saturating_i128_to_i64(value: i128) -> i64 {
    if value > i128::from(i64::MAX) {
        return i64::MAX;
    }
    if value < i128::from(i64::MIN) {
        return i64::MIN;
    }
    value as i64
}

fn to_unit(call: &mut FrameworkCall<'_>, target: &str) -> Result<Option<DexExecutionResult>> {
    let Some((unit, value)) = time_unit_argument(call) else {
        return Ok(None);
    };
    let (Some(source_nanos), Some(target_nanos)) = (time_unit_nanos(unit), time_unit_nanos(target))
    else {
        return Ok(None);
    };
    let converted = i128::from(value) * i128::from(source_nanos) / i128::from(target_nanos);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        saturating_i128_to_i64(converted),
    ))))
}

fn to_millis(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    to_unit(call, "MILLISECONDS")
}

fn to_micros(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    to_unit(call, "MICROSECONDS")
}

fn to_seconds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    to_unit(call, "SECONDS")
}

fn to_nanos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    to_unit(call, "NANOSECONDS")
}

fn convert(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 {
        return Ok(None);
    }
    let Some(target_unit) = time_unit_reference_name(&args[0]) else {
        return Ok(None);
    };
    let DexValue::Long(duration) = args[1] else {
        return Ok(None);
    };
    let DexValue::Long(high_slot) = args[2] else {
        return Ok(None);
    };
    let Some(source_unit) = time_unit_reference_name(&args[3]) else {
        return Ok(None);
    };
    if duration != high_slot {
        return Ok(None);
    }
    let (Some(source_nanos), Some(target_nanos)) =
        (time_unit_nanos(source_unit), time_unit_nanos(target_unit))
    else {
        return Ok(None);
    };
    let converted = i128::from(duration) * i128::from(source_nanos) / i128::from(target_nanos);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        saturating_i128_to_i64(converted),
    ))))
}
