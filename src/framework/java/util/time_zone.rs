use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT,
    ACC_FINAL, ACC_PUBLIC,
};
use crate::icu;

const TIME_ZONE: &str = "Ljava/util/TimeZone;";
const SIMPLE_TIME_ZONE: &str = "Ljava/util/SimpleTimeZone;";
const ZONE_INFO: &str = "Llibcore/util/ZoneInfo;";
const ZONE_ID: &str = "Ljava/time/ZoneId;";
const SHORT: i32 = 0;
const YEAR_MILLIS: i64 = 366 * 86_400_000;

// cite: libcore TimeZone.java#getTimeZone, getDefault, getID, getRawOffset, getOffset, getDSTSavings, toZoneId, createGmtOffsetString
// cite: libcore SimpleTimeZone.java#SimpleTimeZone
// cite: libcore ZoneInfo.java#getRawOffset, getOffset, getDSTSavings, useDaylightTime, inDaylightTime, hasSameRules, equals
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: TIME_ZONE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        // cite: libcore TimeZone.java#NO_TIMEZONE
        static_fields: &[StaticFieldSpec {
            name: "NO_TIMEZONE",
            type_descriptor: TIME_ZONE,
            value: StaticFieldValue::Null,
        }],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getTimeZone",
                proto: "(Ljava/lang/String;)Ljava/util/TimeZone;",
                handler: get_time_zone,
            },
            MethodSpec {
                name: "getTimeZone",
                proto: "(Ljava/time/ZoneId;)Ljava/util/TimeZone;",
                handler: get_time_zone_of_id,
            },
            MethodSpec {
                name: "getDefault",
                proto: "()Ljava/util/TimeZone;",
                handler: get_default,
            },
            // cite: libcore TimeZone.java#setDefault, getDefaultRef, getDisplayName, getAvailableIDs
            MethodSpec {
                name: "setDefault",
                proto: "(Ljava/util/TimeZone;)V",
                handler: set_default,
            },
            MethodSpec {
                name: "getAvailableIDs",
                proto: "()[Ljava/lang/String;",
                handler: get_available_ids,
            },
            MethodSpec {
                name: "getDefaultRef",
                proto: "()Ljava/util/TimeZone;",
                handler: get_default,
            },
            MethodSpec {
                name: "getDisplayName",
                proto: "(ZILjava/util/Locale;)Ljava/lang/String;",
                handler: get_display_name,
            },
            MethodSpec {
                name: "createGmtOffsetString",
                proto: "(ZZI)Ljava/lang/String;",
                handler: create_gmt_offset_string,
            },
            MethodSpec {
                name: "getID",
                proto: "()Ljava/lang/String;",
                handler: get_id,
            },
            MethodSpec {
                name: "getRawOffset",
                proto: "()I",
                handler: get_raw_offset,
            },
            MethodSpec {
                name: "getOffset",
                proto: "(J)I",
                handler: get_offset,
            },
            MethodSpec {
                name: "getOffsets",
                proto: "(J[I)I",
                handler: get_offsets,
            },
            MethodSpec {
                name: "getDSTSavings",
                proto: "()I",
                handler: get_dst_savings,
            },
            // cite: libcore TimeZone.java#useDaylightTime, inDaylightTime, hasSameRules, clone
            MethodSpec {
                name: "useDaylightTime",
                proto: "()Z",
                handler: use_daylight_time,
            },
            MethodSpec {
                name: "inDaylightTime",
                proto: "(Ljava/util/Date;)Z",
                handler: in_daylight_time,
            },
            MethodSpec {
                name: "hasSameRules",
                proto: "(Ljava/util/TimeZone;)Z",
                handler: has_same_rules,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: hash_code,
            },
            MethodSpec {
                name: "clone",
                proto: "()Ljava/lang/Object;",
                handler: clone,
            },
            MethodSpec {
                name: "toZoneId",
                proto: "()Ljava/time/ZoneId;",
                handler: to_zone_id,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: SIMPLE_TIME_ZONE,
        superclass: Some(TIME_ZONE),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: ZONE_INFO,
        superclass: Some(TIME_ZONE),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore ZoneInfo.java#getOffsetsByUtcTime
        methods: &[MethodSpec {
            name: "getOffsetsByUtcTime",
            proto: "(J[I)I",
            handler: get_offsets,
        }],
    },
];

#[derive(PartialEq)]
enum Zone {
    Fixed { raw_offset: i32 },
    Region { id: String },
}

fn id_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: TIME_ZONE.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "ID".to_owned(),
    }
}

fn raw_offset_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: SIMPLE_TIME_ZONE.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "rawOffset".to_owned(),
    }
}

fn int(value: i32) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(value)))
}

fn simple_time_zone(call: &FrameworkCall<'_>, id: &str, raw_offset: i32) -> DexValue {
    let zone = call.alloc_object(SIMPLE_TIME_ZONE);
    call.write_field(&zone, &id_field(), DexValue::String(Rc::from(id)));
    call.write_field(&zone, &raw_offset_field(), DexValue::Int(raw_offset));
    zone
}

fn time_zone(call: &FrameworkCall<'_>, id: &str) -> DexValue {
    if matches!(id, "GMT" | "UTC") {
        return simple_time_zone(call, id, 0);
    }
    if icu::canonical_zone_id(id).is_some_and(|(_, is_system)| is_system) {
        let zone = call.alloc_object(ZONE_INFO);
        call.write_field(&zone, &id_field(), DexValue::String(Rc::from(id)));
        return zone;
    }
    match custom_offset_minutes(id) {
        Some(minutes) => {
            let id = format!("GMT{}", offset_text(minutes, true));
            simple_time_zone(call, &id, minutes * 60_000)
        }
        None => simple_time_zone(call, "GMT", 0),
    }
}

fn custom_offset_minutes(id: &str) -> Option<i32> {
    let offset = id.strip_prefix("GMT")?;
    let sign = match offset.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let digits = &offset[1..];
    if !digits
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b':')
    {
        return None;
    }
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) if minute.len() == 2 => (hour, minute),
        Some(_) => return None,
        None if digits.len() > 2 => digits.split_at(digits.len() - 2),
        None => (digits, "0"),
    };
    if hour.len() > 2 {
        return None;
    }
    let (hour, minute) = (hour.parse::<i32>().ok()?, minute.parse::<i32>().ok()?);
    (hour <= 23 && minute <= 59).then_some(sign * (hour * 60 + minute))
}

fn offset_text(minutes: i32, separator: bool) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let separator = if separator { ":" } else { "" };
    let minutes = minutes.abs();
    format!("{sign}{:02}{separator}{:02}", minutes / 60, minutes % 60)
}

fn receiver_zone(call: &FrameworkCall<'_>) -> Option<Zone> {
    zone_of(call, call.arg(0)?)
}

fn zone_of(call: &FrameworkCall<'_>, zone: &DexValue) -> Option<Zone> {
    match call.value_class_descriptor(zone)? {
        SIMPLE_TIME_ZONE => match call.read_field(zone, &raw_offset_field())? {
            DexValue::Int(raw_offset) => Some(Zone::Fixed { raw_offset }),
            _ => None,
        },
        ZONE_INFO => match call.read_field(zone, &id_field())? {
            DexValue::String(id) => Some(Zone::Region { id: id.to_string() }),
            _ => None,
        },
        _ => None,
    }
}

fn get_time_zone(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(time_zone(call, &id))))
}

// cite: libcore TimeZone.java#getTimeZone
fn get_time_zone_of_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(zone_id) = call.arg(0) else {
        return Ok(None);
    };
    let id = export!(call.vm().try_java_method(
        zone_id,
        "getId",
        &[],
        "Ljava/lang/String;",
        &[],
        call.depth(),
    ));
    let Some(id) = call.vm().string_text(&id) else {
        return Ok(None);
    };
    let id = match id.as_str() {
        "Z" => "UTC".to_owned(),
        offset if offset.starts_with(['+', '-']) => format!("GMT{offset}"),
        _ => id,
    };
    Ok(Some(DexExecutionResult::Value(time_zone(call, &id))))
}

fn default_zone(call: &FrameworkCall<'_>) -> DexValue {
    let chosen = call.text().default_time_zone.clone();
    chosen.unwrap_or_else(|| {
        let id = icu::default_zone_id().unwrap_or_else(|| "GMT".to_owned());
        time_zone(call, &id)
    })
}

pub(crate) fn local_millis(call: &FrameworkCall<'_>, millis: i64) -> Option<i64> {
    let zone = zone_of(call, &default_zone(call))?;
    let (standard, daylight) = offsets_of(&zone, millis)?;
    Some(millis + i64::from(standard + daylight))
}

fn get_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(default_zone(call))))
}

fn set_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(zone) = call.arg(0) else {
        return Ok(None);
    };
    call.text_mut().default_time_zone = (*zone != DexValue::Null).then(|| zone.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn create_gmt_offset_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(gmt), DexValue::Int(separator), DexValue::Int(millis)]) = call.args()
    else {
        return Ok(None);
    };
    let prefix = if *gmt != 0 { "GMT" } else { "" };
    let text = format!("{prefix}{}", offset_text(millis / 60_000, *separator != 0));
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        text.into(),
    ))))
}

fn get_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let id = call
        .arg(0)
        .and_then(|receiver| call.read_field(receiver, &id_field()));
    Ok(id.map(DexExecutionResult::Value))
}

fn get_raw_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let now = call.vm().current_wall_clock_millis();
    match receiver_zone(call) {
        Some(Zone::Fixed { raw_offset }) => int(raw_offset),
        Some(Zone::Region { id }) => match icu::zone_transitions(&id, now, now) {
            Some((current, _)) => int(current.standard_millis),
            None => Ok(None),
        },
        None => Ok(None),
    }
}

fn offsets_at(call: &FrameworkCall<'_>, millis: i64) -> Option<(i32, i32)> {
    offsets_of(&receiver_zone(call)?, millis)
}

fn offsets_of(zone: &Zone, millis: i64) -> Option<(i32, i32)> {
    match zone {
        Zone::Fixed { raw_offset } => Some((*raw_offset, 0)),
        Zone::Region { id } => icu::zone_transitions(id, millis, millis)
            .map(|(current, _)| (current.standard_millis, current.daylight_millis)),
    }
}

fn get_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(millis)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(offsets_at(call, *millis)
        .map(|(standard, daylight)| DexExecutionResult::Int(standard + daylight)))
}

fn get_offsets(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Long(millis), _, offsets]) = call.args() else {
        return Ok(None);
    };
    let Some((standard, daylight)) = offsets_at(call, *millis) else {
        return Ok(None);
    };
    call.vm().array_set(offsets, 0, DexValue::Int(standard));
    call.vm().array_set(offsets, 1, DexValue::Int(daylight));
    int(standard + daylight)
}

fn in_daylight_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(date) = call.arg(1) else {
        return Ok(None);
    };
    let millis = export!(call
        .vm()
        .try_java_method(date, "getTime", &[], "J", &[], call.depth()));
    let DexValue::Long(millis) = millis else {
        return Ok(None);
    };
    Ok(offsets_at(call, millis)
        .map(|(_, daylight)| DexExecutionResult::Int(i32::from(daylight != 0))))
}

fn dst_savings(call: &FrameworkCall<'_>) -> Option<i32> {
    let now = call.vm().current_wall_clock_millis();
    match receiver_zone(call)? {
        Zone::Fixed { .. } => Some(0),
        Zone::Region { id } => {
            icu::zone_transitions(&id, now, now + YEAR_MILLIS).map(|(current, transitions)| {
                transitions
                    .iter()
                    .map(|transition| transition.after.daylight_millis)
                    .fold(current.daylight_millis, i32::max)
            })
        }
    }
}

fn get_dst_savings(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(dst_savings(call).map(DexExecutionResult::Int))
}

fn use_daylight_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(dst_savings(call).map(|savings| DexExecutionResult::Int(i32::from(savings != 0))))
}

fn same_rules(call: &FrameworkCall<'_>) -> bool {
    let canonical = |zone: Zone| match zone {
        Zone::Region { id } => Zone::Region {
            id: icu::canonical_zone_id(&id).map_or(id, |(canonical, _)| canonical),
        },
        fixed => fixed,
    };
    let other = call.arg(1).and_then(|other| zone_of(call, other));
    other.is_some() && receiver_zone(call).map(canonical) == other.map(canonical)
}

fn has_same_rules(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    int(i32::from(same_rules(call)))
}

fn equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let id = |index| {
        call.arg(index)
            .and_then(|zone| call.read_field(zone, &id_field()))
    };
    int(i32::from(same_rules(call) && id(0) == id(1)))
}

fn hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = call
        .arg(0)
        .and_then(|zone| call.read_field(zone, &id_field()))
    else {
        return Ok(None);
    };
    match call
        .vm()
        .call_java_method(&id, "hashCode", &[], "I", &[], call.depth())?
    {
        DexValue::Int(hash) => int(hash),
        _ => Ok(None),
    }
}

fn clone(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let id = call
        .arg(0)
        .and_then(|zone| call.read_field(zone, &id_field()))
        .and_then(|id| call.vm().string_text(&id));
    Ok(id.map(|id| DexExecutionResult::Value(time_zone(call, &id))))
}

fn get_available_ids(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(icu::zone_ids().map(|ids| {
        let ids = ids
            .into_iter()
            .map(|id| DexValue::String(id.into()))
            .collect();
        DexExecutionResult::Value(call.alloc_filled_array("[Ljava/lang/String;", ids))
    }))
}

fn get_display_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([zone, DexValue::Int(daylight), DexValue::Int(style), locale]) = call.args() else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let locale = vm.call_java_method(locale, "toString", &[], "Ljava/lang/String;", &[], depth)?;
    let id = call.read_field(zone, &id_field());
    let (Some(id), Some(locale)) = (
        id.and_then(|id| vm.string_text(&id)),
        vm.string_text(&locale),
    ) else {
        return Ok(None);
    };
    let kind = 2 * i32::from(*daylight != 0) + i32::from(*style == SHORT);
    let name = match icu::zone_display_name(&id, kind, &locale) {
        Some(name) => name,
        None => {
            let mut offset = 0;
            for name in ["getRawOffset", "getDSTSavings"]
                .iter()
                .take(1 + usize::from(*daylight != 0))
            {
                let DexValue::Int(millis) =
                    vm.call_java_method(zone, name, &[], "I", &[], depth)?
                else {
                    return Ok(None);
                };
                offset += millis;
            }
            format!("GMT{}", offset_text(offset / 60_000, true))
        }
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        name.into(),
    ))))
}

fn to_zone_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = call
        .arg(0)
        .and_then(|receiver| call.read_field(receiver, &id_field()))
    else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let short_ids = vm.java_static_field(ZONE_ID, "SHORT_IDS", "Ljava/util/Map;", depth)?;
    let zone_id = vm.call_java_static(
        ZONE_ID,
        "of",
        &["Ljava/lang/String;", "Ljava/util/Map;"],
        ZONE_ID,
        &[id, short_ids],
        depth,
    )?;
    Ok(Some(DexExecutionResult::Value(zone_id)))
}
