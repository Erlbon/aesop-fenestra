use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

pub(crate) const ALL_CLASS_GROUPS: &[&[FrameworkClassSpec]] = &[CLASSES];

// cite: libcore VM.java#getNanoTimeAdjustment, getSavedProperty
const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljdk/internal/misc/VM;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "getNanoTimeAdjustment",
            proto: "(J)J",
            handler: nano_time_adjustment,
        },
        MethodSpec {
            name: "getSavedProperty",
            proto: "(Ljava/lang/String;)Ljava/lang/String;",
            handler: saved_property,
        },
    ],
}];

fn nano_time_adjustment(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(offset_seconds)) = call.arg(0) else {
        return Ok(None);
    };
    let millis = call.vm().current_wall_clock_millis() - offset_seconds * 1000;
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        millis * 1_000_000,
    ))))
}

fn saved_property(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(name) = call.arg(0) else {
        return Ok(None);
    };
    let value = call.vm().call_java_static(
        "Ljava/lang/System;",
        "getProperty",
        &["Ljava/lang/String;"],
        "Ljava/lang/String;",
        std::slice::from_ref(name),
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(value)))
}
