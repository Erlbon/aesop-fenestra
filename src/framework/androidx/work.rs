use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
};

// cite: androidx WorkManager.kt#WorkManager
// cite: androidx WorkRequest.kt#WorkRequest, Builder
// cite: androidx BackoffPolicy.kt#BackoffPolicy
// cite: androidx NetworkType.kt#NetworkType
// cite: androidx ExistingWorkPolicy.kt#ExistingWorkPolicy
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroidx/work/WorkManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx WorkManager.kt#getWorkInfosByTag
            MethodSpec {
                name: "getWorkInfosByTag",
                proto: "(Ljava/lang/String;)Lcom/google/common/util/concurrent/ListenableFuture;",
                handler: get_work_infos_by_tag,
            },
            // cite: androidx WorkManager.kt#enqueueUniqueWork
            MethodSpec {
                name: "enqueueUniqueWork",
                proto: "(Ljava/lang/String;Landroidx/work/ExistingWorkPolicy;Ljava/util/List;)Landroidx/work/Operation;",
                handler: enqueue_unique_work,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/work/WorkManager$Companion;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx WorkManager.kt#getInstance
            MethodSpec {
                name: "getInstance",
                proto: "(Landroid/content/Context;)Landroidx/work/WorkManager;",
                handler: get_instance,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/work/WorkRequest;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/work/WorkRequest$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx WorkRequest.kt#thisObject
            MethodSpec {
                name: "getThisObject$work_runtime_release",
                proto: "()Landroidx/work/WorkRequest$Builder;",
                handler: get_this_object,
            },
            // cite: androidx WorkRequest.kt#buildInternal
            MethodSpec {
                name: "buildInternal$work_runtime_release",
                proto: "()Landroidx/work/WorkRequest;",
                handler: build_internal,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/work/BackoffPolicy;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["EXPONENTIAL", "LINEAR"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/work/NetworkType;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "NOT_REQUIRED",
            "CONNECTED",
            "UNMETERED",
            "NOT_ROAMING",
            "METERED",
            "TEMPORARILY_UNMETERED",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/work/ExistingWorkPolicy;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["REPLACE", "KEEP", "APPEND", "APPEND_OR_REPLACE"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn get_instance(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroidx/work/WorkManager;.bootstrap"),
    ))))
}

fn get_work_infos_by_tag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::String(tag) = &args[1] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Lcom/google/common/util/concurrent/ListenableFuture;:workInfosByTag:{tag}"
        )),
    ))))
}

fn enqueue_unique_work(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::String(name) = &args[1] else {
        return Ok(None);
    };
    match &args[2] {
        DexValue::Reference(reference)
            if reference.starts_with("Landroidx/work/ExistingWorkPolicy;.") => {}
        _ => return Ok(None),
    }
    match &args[3] {
        DexValue::Reference(_) | DexValue::Object(_) => {}
        _ => return Ok(None),
    }
    let key = call.value_identity_key(&args[3]);
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Landroidx/work/Operation;:enqueueUniqueWork:{name}:{key}"
        )),
    ))))
}

fn get_this_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).cloned().map(DexExecutionResult::Value))
}

fn build_internal(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    // cite: androidx PeriodicWorkRequest.kt#Builder, buildInternal
    let request_class = call
        .value_class_descriptor(&args[0])
        .and_then(|builder| builder.strip_suffix("$Builder;"))
        .map(|request| format!("{request};"))
        .unwrap_or_else(|| "Landroidx/work/WorkRequest;".to_owned());
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{request_class}:built:{key}")),
    ))))
}
