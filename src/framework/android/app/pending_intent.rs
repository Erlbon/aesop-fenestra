use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{PendingIntentKey, PendingIntentRecord};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_FINAL,
    ACC_PUBLIC,
};

const FLAG_NO_CREATE: i32 = 1 << 29;
const FLAG_CANCEL_CURRENT: i32 = 1 << 28;
const FLAG_UPDATE_CURRENT: i32 = 1 << 27;
const FLAG_IMMUTABLE: i32 = 1 << 26;
const FLAG_MUTABLE: i32 = 1 << 25;

// cite: frameworks-base PendingIntent.java#PendingIntent, FLAG_ONE_SHOT, FLAG_NO_CREATE, FLAG_CANCEL_CURRENT, FLAG_UPDATE_CURRENT, FLAG_IMMUTABLE, FLAG_MUTABLE, getActivity, getBroadcast, getService, getForegroundService, cancel, checkPendingIntent
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/app/PendingIntent;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[
        StaticFieldSpec {
            name: "FLAG_ONE_SHOT",
            type_descriptor: "I",
            value: StaticFieldValue::Int(1 << 30),
        },
        StaticFieldSpec {
            name: "FLAG_NO_CREATE",
            type_descriptor: "I",
            value: StaticFieldValue::Int(FLAG_NO_CREATE),
        },
        StaticFieldSpec {
            name: "FLAG_CANCEL_CURRENT",
            type_descriptor: "I",
            value: StaticFieldValue::Int(FLAG_CANCEL_CURRENT),
        },
        StaticFieldSpec {
            name: "FLAG_UPDATE_CURRENT",
            type_descriptor: "I",
            value: StaticFieldValue::Int(FLAG_UPDATE_CURRENT),
        },
        StaticFieldSpec {
            name: "FLAG_IMMUTABLE",
            type_descriptor: "I",
            value: StaticFieldValue::Int(FLAG_IMMUTABLE),
        },
        StaticFieldSpec {
            name: "FLAG_MUTABLE",
            type_descriptor: "I",
            value: StaticFieldValue::Int(FLAG_MUTABLE),
        },
    ],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base PendingIntent.java#getActivity, getBroadcast, getService, getForegroundService, cancel, getCreatorPackage, getTargetPackage
        MethodSpec {
            name: "getActivity",
            proto: "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
            handler: get_activity,
        },
        MethodSpec {
            name: "getActivity",
            proto: "(Landroid/content/Context;ILandroid/content/Intent;ILandroid/os/Bundle;)Landroid/app/PendingIntent;",
            handler: get_activity,
        },
        MethodSpec {
            name: "getBroadcast",
            proto: "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
            handler: get_broadcast,
        },
        MethodSpec {
            name: "getService",
            proto: "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
            handler: get_service,
        },
        MethodSpec {
            name: "getForegroundService",
            proto: "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
            handler: get_foreground_service,
        },
        MethodSpec {
            name: "cancel",
            proto: "()V",
            handler: cancel_pending_intent,
        },
        MethodSpec {
            name: "getCreatorPackage",
            proto: "()Ljava/lang/String;",
            handler: get_package_name,
        },
        MethodSpec {
            name: "getTargetPackage",
            proto: "()Ljava/lang/String;",
            handler: get_package_name,
        },
        // cite: frameworks-base PendingIntent.java#getIntentSender
        MethodSpec {
            name: "getIntentSender",
            proto: "()Landroid/content/IntentSender;",
            handler: get_intent_sender,
        },
    ],
}];

// cite: frameworks-base IntentSender.java#IntentSender, mTarget
pub(crate) const INTENT_SENDER_CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/content/IntentSender;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[],
}];

pub(crate) fn intent_sender_target_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/IntentSender;".to_owned(),
        name: "mTarget".to_owned(),
        type_descriptor: "Landroid/app/PendingIntent;".to_owned(),
    }
}

pub(crate) fn pending_intent_intent(
    call: &FrameworkCall<'_>,
    pending: &DexValue,
) -> Option<DexValue> {
    call.read_field(
        pending,
        &pending_intent_field("mIntent", "Landroid/content/Intent;"),
    )
}

// cite: frameworks-base PendingIntent.java#getIntentSender
fn get_intent_sender(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(pending) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let sender = call.alloc_object("Landroid/content/IntentSender;");
    call.write_field(&sender, &intent_sender_target_field(), pending);
    Ok(Some(DexExecutionResult::Value(sender)))
}

fn pending_intent_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/PendingIntent;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn intent_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn get_activity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_pending_intent(call, "activity")
}

fn get_broadcast(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_pending_intent(call, "broadcast")
}

fn get_service(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_pending_intent(call, "service")
}

fn get_foreground_service(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_pending_intent(call, "foreground_service")
}

// cite: frameworks-base PendingIntent.java#getActivity, getBroadcast, getService, getForegroundService, checkPendingIntent
// cite: frameworks-base Intent.java#filterEquals
fn get_pending_intent(
    call: &mut FrameworkCall<'_>,
    target_type: &'static str,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() < 4 {
        return Ok(None);
    }
    let context = args[0].clone();
    let DexValue::Int(request_code) = args[1] else {
        return Ok(None);
    };
    let intent = args[2].clone();
    let DexValue::Int(flags) = args[3] else {
        return Ok(None);
    };
    let options = args.get(4).cloned();

    if matches!(context, DexValue::Null) || matches!(intent, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    if (flags & FLAG_IMMUTABLE) != 0 && (flags & FLAG_MUTABLE) != 0 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }

    let action = match call.read_field(&intent, &intent_field("mAction", "Ljava/lang/String;")) {
        Some(DexValue::String(s)) => Some(s.to_string()),
        _ => None,
    };
    let component = call
        .read_field(
            &intent,
            &intent_field("mComponent", "Landroid/content/ComponentName;"),
        )
        .filter(|v| !matches!(v, DexValue::Null))
        .map(|v| call.value_identity_key(&v));
    let data = call
        .read_field(&intent, &intent_field("mData", "Landroid/net/Uri;"))
        .filter(|v| !matches!(v, DexValue::Null))
        .map(|v| call.value_identity_key(&v));

    let key = PendingIntentKey {
        target_type,
        request_code,
        action,
        component,
        data,
    };

    if (flags & FLAG_NO_CREATE) != 0 {
        let existing = call
            .app()
            .pending_intents
            .get(&key)
            .map(|r| r.instance.clone())
            .unwrap_or(DexValue::Null);
        return Ok(Some(DexExecutionResult::Value(existing)));
    }

    if (flags & FLAG_CANCEL_CURRENT) != 0 {
        call.app_mut().pending_intents.remove(&key);
    }

    if let Some(existing_instance) = call
        .app()
        .pending_intents
        .get(&key)
        .map(|r| r.instance.clone())
    {
        if (flags & FLAG_UPDATE_CURRENT) != 0 {
            if let Some(record) = call.app_mut().pending_intents.get_mut(&key) {
                record.intent = intent.clone();
                record.flags = flags;
                record.options = options.clone();
            }
            call.write_field(
                &existing_instance,
                &pending_intent_field("mIntent", "Landroid/content/Intent;"),
                intent,
            );
            call.write_field(
                &existing_instance,
                &pending_intent_field("mFlags", "I"),
                DexValue::Int(flags),
            );
        }
        return Ok(Some(DexExecutionResult::Value(existing_instance)));
    }

    let creator_package = call.vm().package_name().map(str::to_owned);
    let pending = call
        .vm()
        .allocate_object("Landroid/app/PendingIntent;".to_owned());
    call.write_field(
        &pending,
        &pending_intent_field("mRequestCode", "I"),
        DexValue::Int(request_code),
    );
    call.write_field(
        &pending,
        &pending_intent_field("mIntent", "Landroid/content/Intent;"),
        intent.clone(),
    );
    call.write_field(
        &pending,
        &pending_intent_field("mFlags", "I"),
        DexValue::Int(flags),
    );
    call.write_field(
        &pending,
        &pending_intent_field("mTargetType", "Ljava/lang/String;"),
        DexValue::String(Rc::from(target_type)),
    );
    if let Some(pkg) = &creator_package {
        call.write_field(
            &pending,
            &pending_intent_field("mCreatorPackage", "Ljava/lang/String;"),
            DexValue::String(Rc::from(pkg.as_str())),
        );
    }
    call.app_mut().pending_intents.insert(
        key,
        PendingIntentRecord {
            instance: pending.clone(),
            intent,
            flags,
            options,
        },
    );
    Ok(Some(DexExecutionResult::Value(pending)))
}

// cite: frameworks-base PendingIntent.java#cancel
fn cancel_pending_intent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let receiver_key = call.value_identity_key(&receiver);
    call.app_mut()
        .pending_intents
        .retain(|_, record| call.value_identity_key(&record.instance) != receiver_key);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PendingIntent.java#getCreatorPackage, getTargetPackage
fn get_package_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let val = call
        .read_field(
            &receiver,
            &pending_intent_field("mCreatorPackage", "Ljava/lang/String;"),
        )
        .unwrap_or_else(|| {
            call.vm()
                .package_name()
                .map(|pkg| DexValue::String(Rc::from(pkg)))
                .unwrap_or(DexValue::Null)
        });
    Ok(Some(DexExecutionResult::Value(val)))
}
