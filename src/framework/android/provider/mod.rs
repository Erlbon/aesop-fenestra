use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::android::text::date_format::time_12_24;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Settings.java#NameValueTable, Global
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/provider/Settings;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Settings.java#canDrawOverlays
            MethodSpec {
                name: "canDrawOverlays",
                proto: "(Landroid/content/Context;)Z",
                handler: overlay_permission_not_granted,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/provider/Settings$NameValueTable;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/provider/Settings$Secure;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Settings.java#getString, ENABLED_NOTIFICATION_LISTENERS
            MethodSpec {
                name: "getString",
                proto: "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;",
                handler: secure_get_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/provider/Settings$System;",
        superclass: Some("Landroid/provider/Settings$NameValueTable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Settings.java#getString, TIME_12_24
            MethodSpec {
                name: "getString",
                proto: "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;",
                handler: system_get_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/provider/Settings$Global;",
        superclass: Some("Landroid/provider/Settings$NameValueTable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Settings.java#getUriFor
            MethodSpec {
                name: "getUriFor",
                proto: "(Ljava/lang/String;)Landroid/net/Uri;",
                handler: global_get_uri_for,
            },
            // cite: frameworks-base Settings.java#getFloat
            MethodSpec {
                name: "getFloat",
                proto: "(Landroid/content/ContentResolver;Ljava/lang/String;F)F",
                handler: global_get_float,
            },
            // cite: frameworks-base Settings.java#getInt, parseIntSettingWithDefault
            MethodSpec {
                name: "getInt",
                proto: "(Landroid/content/ContentResolver;Ljava/lang/String;I)I",
                handler: global_get_int,
            },
        ],
    },
];

fn overlay_permission_not_granted(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn global_get_uri_for(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 1 {
        return Ok(None);
    }
    let DexValue::String(name) = &invocation.arguments[0] else {
        return Ok(None);
    };
    let uri_invocation = DexInvocation {
        arguments: smallvec::smallvec![DexValue::String(Rc::from(format!(
            "content://settings/global/{name}"
        )))],
        ..invocation.clone()
    };
    Ok(call
        .vm()
        .parse_uri(&uri_invocation)
        .map(DexExecutionResult::Value))
}

fn secure_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_resolver, DexValue::String(name)]) = call.args() else {
        return Ok(None);
    };
    Ok((name.as_ref() == "enabled_notification_listeners")
        .then_some(DexExecutionResult::Value(DexValue::Null)))
}

fn system_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_resolver, DexValue::String(name)]) = call.args() else {
        return Ok(None);
    };
    Ok((name.as_ref() == "time_12_24")
        .then(|| DexExecutionResult::Value(DexValue::String(Rc::from(time_12_24())))))
}

fn global_get_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::String(_) = &args[1] else {
        return Ok(None);
    };
    let value = match args[2] {
        DexValue::Float(value) => value,
        DexValue::Int(bits) => f32::from_bits(bits as u32),
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}

fn global_get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_resolver, DexValue::String(_), DexValue::Int(default)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(*default)))
}
