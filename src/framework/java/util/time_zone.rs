use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

const TIME_ZONE: &str = "Ljava/util/TimeZone;";
const SIMPLE_TIME_ZONE: &str = "Ljava/util/SimpleTimeZone;";

// cite: libcore TimeZone.java#getTimeZone, GMT_ID, UTC_ID
// cite: libcore SimpleTimeZone.java#SimpleTimeZone
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: TIME_ZONE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getTimeZone",
            proto: "(Ljava/lang/String;)Ljava/util/TimeZone;",
            handler: time_zone_get_time_zone,
        }],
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
];

fn zone_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: TIME_ZONE.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn time_zone_get_time_zone(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(id) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    if id != "GMT" && id != "UTC" {
        return Ok(None);
    }
    let zone = call.alloc_object(SIMPLE_TIME_ZONE);
    call.write_field(
        &zone,
        &zone_field("ID", "Ljava/lang/String;"),
        DexValue::String(Rc::from(id)),
    );
    call.write_field(&zone, &zone_field("rawOffset", "I"), DexValue::Int(0));
    Ok(Some(DexExecutionResult::Value(zone)))
}
