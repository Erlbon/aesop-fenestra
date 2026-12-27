use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_FINAL,
    ACC_PUBLIC,
};

// cite: frameworks-base PowerManager.java#PowerManager, PARTIAL_WAKE_LOCK, SCREEN_DIM_WAKE_LOCK, SCREEN_BRIGHT_WAKE_LOCK, FULL_WAKE_LOCK, ACQUIRE_CAUSES_WAKEUP, ON_AFTER_RELEASE, newWakeLock, WakeLock
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/os/PowerManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "PARTIAL_WAKE_LOCK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0001),
            },
            StaticFieldSpec {
                name: "SCREEN_DIM_WAKE_LOCK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0006),
            },
            StaticFieldSpec {
                name: "SCREEN_BRIGHT_WAKE_LOCK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_000a),
            },
            StaticFieldSpec {
                name: "FULL_WAKE_LOCK",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_001a),
            },
            StaticFieldSpec {
                name: "ACQUIRE_CAUSES_WAKEUP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x1000_0000),
            },
            StaticFieldSpec {
                name: "ON_AFTER_RELEASE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x2000_0000),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "newWakeLock",
                proto: "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;",
                handler: new_wake_lock,
            },
            // cite: frameworks-base PowerManager.java#isIgnoringBatteryOptimizations
            MethodSpec {
                name: "isIgnoringBatteryOptimizations",
                proto: "(Ljava/lang/String;)Z",
                handler: |_| Ok(Some(DexExecutionResult::Int(0))),
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/PowerManager$WakeLock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "acquire",
                proto: "()V",
                handler: wake_lock_acquire,
            },
            MethodSpec {
                name: "acquire",
                proto: "(J)V",
                handler: wake_lock_acquire,
            },
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: wake_lock_release,
            },
            MethodSpec {
                name: "release",
                proto: "(I)V",
                handler: wake_lock_release,
            },
            MethodSpec {
                name: "isHeld",
                proto: "()Z",
                handler: wake_lock_is_held,
            },
            MethodSpec {
                name: "setReferenceCounted",
                proto: "(Z)V",
                handler: wake_lock_set_ref_counted,
            },
        ],
    },
];

fn wake_lock_held_count_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/PowerManager$WakeLock;".to_owned(),
        name: "mHeldCount".to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn wake_lock_ref_counted_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/PowerManager$WakeLock;".to_owned(),
        name: "mRefCounted".to_owned(),
        type_descriptor: "Z".to_owned(),
    }
}

// cite: frameworks-base PowerManager.java#newWakeLock
fn new_wake_lock(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let lock = call.alloc_object("Landroid/os/PowerManager$WakeLock;");
    call.write_field(&lock, &wake_lock_held_count_field(), DexValue::Int(0));
    call.write_field(&lock, &wake_lock_ref_counted_field(), DexValue::Int(1));
    Ok(Some(DexExecutionResult::Value(lock)))
}

// cite: frameworks-base PowerManager.java#acquire
fn wake_lock_acquire(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let ref_counted = match call.read_field(&receiver, &wake_lock_ref_counted_field()) {
        Some(DexValue::Int(0)) => false,
        _ => true,
    };
    let current = match call.read_field(&receiver, &wake_lock_held_count_field()) {
        Some(DexValue::Int(n)) => n,
        _ => 0,
    };
    let next = if ref_counted {
        current.saturating_add(1)
    } else {
        1
    };
    call.write_field(
        &receiver,
        &wake_lock_held_count_field(),
        DexValue::Int(next),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PowerManager.java#release
fn wake_lock_release(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let ref_counted = match call.read_field(&receiver, &wake_lock_ref_counted_field()) {
        Some(DexValue::Int(0)) => false,
        _ => true,
    };
    let current = match call.read_field(&receiver, &wake_lock_held_count_field()) {
        Some(DexValue::Int(n)) => n,
        _ => 0,
    };
    let next = if ref_counted {
        current.saturating_sub(1).max(0)
    } else {
        0
    };
    call.write_field(
        &receiver,
        &wake_lock_held_count_field(),
        DexValue::Int(next),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PowerManager.java#isHeld
fn wake_lock_is_held(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let held = match call.read_field(receiver, &wake_lock_held_count_field()) {
        Some(DexValue::Int(n)) => n > 0,
        _ => false,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(held))))
}

// cite: frameworks-base PowerManager.java#setReferenceCounted
fn wake_lock_set_ref_counted(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = *val;
    call.write_field(
        &receiver,
        &wake_lock_ref_counted_field(),
        DexValue::Int(i32::from(val != 0)),
    );
    Ok(Some(DexExecutionResult::Void))
}
