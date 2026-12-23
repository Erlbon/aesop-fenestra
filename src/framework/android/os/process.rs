use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

// cite: frameworks-base Process.java#Process
// cite: frameworks-base StrictMode.java#StrictMode
// cite: frameworks-base Trace.java#Trace
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/os/Process;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Process.java#myPid
            MethodSpec {
                name: "myPid",
                proto: "()I",
                handler: my_pid,
            },
            // cite: frameworks-base Process.java#getStartElapsedRealtime
            MethodSpec {
                name: "getStartElapsedRealtime",
                proto: "()J",
                handler: process_start_time,
            },
            // cite: frameworks-base Process.java#myProcessName
            MethodSpec {
                name: "myProcessName",
                proto: "()Ljava/lang/String;",
                handler: my_process_name,
            },
            // cite: frameworks-base Process.java#myUid
            MethodSpec {
                name: "myUid",
                proto: "()I",
                handler: my_uid,
            },
            // cite: frameworks-base Process.java#isIsolated, isIsolatedUid
            MethodSpec {
                name: "isIsolated",
                proto: "()Z",
                handler: is_isolated,
            },
            MethodSpec {
                name: "isIsolated",
                proto: "(I)Z",
                handler: is_isolated_uid,
            },
            MethodSpec {
                name: "isIsolatedUid",
                proto: "(I)Z",
                handler: is_isolated_uid,
            },
            // cite: frameworks-base Process.java#myTid, getThreadPriority
            MethodSpec {
                name: "myTid",
                proto: "()I",
                handler: my_pid,
            },
            MethodSpec {
                name: "getThreadPriority",
                proto: "(I)I",
                handler: return_zero,
            },
            // cite: frameworks-base Process.java#setThreadPriority
            MethodSpec {
                name: "setThreadPriority",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setThreadPriority",
                proto: "(II)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/StrictMode;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base StrictMode.java#getVmPolicy
            MethodSpec {
                name: "getVmPolicy",
                proto: "()Landroid/os/StrictMode$VmPolicy;",
                handler: get_vm_policy,
            },
            // cite: frameworks-base StrictMode.java#setVmPolicy
            MethodSpec {
                name: "setVmPolicy",
                proto: "(Landroid/os/StrictMode$VmPolicy;)V",
                handler: noop_void,
            },
            // cite: frameworks-base StrictMode.java#getThreadPolicy
            MethodSpec {
                name: "getThreadPolicy",
                proto: "()Landroid/os/StrictMode$ThreadPolicy;",
                handler: get_thread_policy,
            },
            // cite: frameworks-base StrictMode.java#setThreadPolicy
            MethodSpec {
                name: "setThreadPolicy",
                proto: "(Landroid/os/StrictMode$ThreadPolicy;)V",
                handler: noop_void,
            },
            // cite: frameworks-base StrictMode.java#allowThreadDiskReads
            MethodSpec {
                name: "allowThreadDiskReads",
                proto: "()Landroid/os/StrictMode$ThreadPolicy;",
                handler: get_thread_policy,
            },
            // cite: frameworks-base StrictMode.java#allowThreadDiskWrites
            MethodSpec {
                name: "allowThreadDiskWrites",
                proto: "()Landroid/os/StrictMode$ThreadPolicy;",
                handler: get_thread_policy,
            },
            // cite: frameworks-base StrictMode.java#noteSlowCall, DETECT_THREAD_CUSTOM
            MethodSpec {
                name: "noteSlowCall",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/StrictMode$ThreadPolicy;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/StrictMode$ThreadPolicy$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/StrictMode$ThreadPolicy;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "permitDiskReads",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "permitDiskWrites",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            // cite: frameworks-base StrictMode.java#detectAll, detectNetwork, detectResourceMismatches, detectUnbufferedIo, penaltyLog
            MethodSpec {
                name: "detectAll",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "detectNetwork",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "detectResourceMismatches",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "detectUnbufferedIo",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "penaltyLog",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "permitAll",
                proto: "()Landroid/os/StrictMode$ThreadPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/os/StrictMode$ThreadPolicy;",
                handler: get_thread_policy,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/StrictMode$VmPolicy;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/StrictMode$VmPolicy$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base StrictMode.java#Builder, permitUnsafeIntentLaunch, build
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/StrictMode$VmPolicy;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "permitUnsafeIntentLaunch",
                proto: "()Landroid/os/StrictMode$VmPolicy$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/os/StrictMode$VmPolicy;",
                handler: get_vm_policy,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/Trace;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Trace.java#beginSection
            MethodSpec {
                name: "beginSection",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            // cite: frameworks-base Trace.java#endSection
            MethodSpec {
                name: "endSection",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base Trace.java#setCounter
            MethodSpec {
                name: "setCounter",
                proto: "(Ljava/lang/String;J)V",
                handler: noop_void,
            },
            // cite: frameworks-base Trace.java#isEnabled
            MethodSpec {
                name: "isEnabled",
                proto: "()Z",
                handler: return_zero,
            },
        ],
    },
    // cite: frameworks-base UserManager.java#UserManager, isUserUnlocked
    FrameworkClassSpec {
        descriptor: "Landroid/os/UserManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "isUserUnlocked",
            proto: "()Z",
            handler: return_one,
        }],
    },
];

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base Process.java#myProcessName
fn my_process_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        call.vm().bootstrap_process_name(),
    )))))
}

// cite: frameworks-base Process.java#getStartElapsedRealtime
fn process_start_time(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(0))))
}

pub(crate) const PROCESS_ID: i32 = 1000;

fn my_pid(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(PROCESS_ID)))
}

fn my_uid(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(call.vm().process_uid())))
}

// cite: frameworks-base Process.java#isIsolated, isIsolatedUid, FIRST_ISOLATED_UID, LAST_ISOLATED_UID, FIRST_APP_ZYGOTE_ISOLATED_UID, LAST_APP_ZYGOTE_ISOLATED_UID
// cite: frameworks-base UserHandle.java#getAppId, PER_USER_RANGE
fn isolated_uid(uid: i32) -> i32 {
    let app_id = uid % 100000;
    i32::from((99000..=99999).contains(&app_id) || (90000..=98999).contains(&app_id))
}

fn is_isolated(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(isolated_uid(
        call.vm().process_uid(),
    ))))
}

fn is_isolated_uid(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(uid)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(isolated_uid(*uid))))
}

fn get_vm_policy(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/os/StrictMode$VmPolicy;:default"),
    ))))
}

fn get_thread_policy(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/os/StrictMode$ThreadPolicy;:default"),
    ))))
}

fn return_self(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).cloned().map(DexExecutionResult::Value))
}
