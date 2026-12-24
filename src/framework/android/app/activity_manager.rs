use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::os::process::PROCESS_ID;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base ActivityManager.java#ActivityManager, isLowRamDevice, getMemoryClass, getLargeMemoryClass
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/app/ActivityManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ActivityManager.java#isLowRamDevice
            MethodSpec {
                name: "isLowRamDevice",
                proto: "()Z",
                handler: return_false,
            },
            // cite: frameworks-base ActivityManager.java#isRunningInTestHarness
            MethodSpec {
                name: "isRunningInTestHarness",
                proto: "()Z",
                handler: return_false,
            },
            // cite: frameworks-base ActivityManager.java#getMemoryClass
            MethodSpec {
                name: "getMemoryClass",
                proto: "()I",
                handler: memory_class,
            },
            // cite: frameworks-base ActivityManager.java#getLargeMemoryClass
            MethodSpec {
                name: "getLargeMemoryClass",
                proto: "()I",
                handler: large_memory_class,
            },
            // cite: frameworks-base ActivityManager.java#getRunningAppProcesses
            MethodSpec {
                name: "getRunningAppProcesses",
                proto: "()Ljava/util/List;",
                handler: running_app_processes,
            },
            // cite: frameworks-base ActivityManager.java#getMyMemoryState
            MethodSpec {
                name: "getMyMemoryState",
                proto: "(Landroid/app/ActivityManager$RunningAppProcessInfo;)V",
                handler: my_memory_state,
            },
            // cite: frameworks-base ActivityManager.java#getHistoricalProcessExitReasons
            MethodSpec {
                name: "getHistoricalProcessExitReasons",
                proto: "(Ljava/lang/String;II)Ljava/util/List;",
                handler: historical_process_exit_reasons,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: RUNNING_APP_PROCESS_INFO,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ActivityManager.java#RunningAppProcessInfo, IMPORTANCE_FOREGROUND
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_running_app_process_info,
            },
        ],
    },
];

fn write_own_process_state(call: &mut FrameworkCall<'_>, process: &DexValue) {
    let name = DexValue::String(Rc::from(call.vm().bootstrap_process_name()));
    for (field, type_descriptor, value) in [
        ("processName", "Ljava/lang/String;", name),
        ("pid", "I", DexValue::Int(PROCESS_ID)),
        ("importance", "I", DexValue::Int(IMPORTANCE_FOREGROUND)),
    ] {
        call.write_field(process, &process_info_field(field, type_descriptor), value);
    }
}

// cite: frameworks-base ActivityManager.java#getMyMemoryState
fn my_memory_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(process) = call.args().and_then(|args| args.last()).cloned() else {
        return Ok(None);
    };
    write_own_process_state(call, &process);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ActivityManager.java#getRunningAppProcesses, RunningAppProcessInfo, IMPORTANCE_FOREGROUND
// cite: frameworks-base Process.java#myPid
fn running_app_processes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let process = call.alloc_object(RUNNING_APP_PROCESS_INFO);
    write_own_process_state(call, &process);
    let list = call.alloc_object("Ljava/util/ArrayList;");
    call.collections_mut()
        .list_entries
        .insert_value(&list, vec![process]);
    Ok(Some(DexExecutionResult::Value(list)))
}

fn process_info_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: RUNNING_APP_PROCESS_INFO.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

// cite: frameworks-base ActivityManager.java#RunningAppProcessInfo, IMPORTANCE_FOREGROUND
fn init_running_app_process_info(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(process) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(
        &process,
        &process_info_field("importance", "I"),
        DexValue::Int(IMPORTANCE_FOREGROUND),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn historical_process_exit_reasons(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let list = call.alloc_object("Ljava/util/ArrayList;");
    call.collections_mut()
        .list_entries
        .insert_value(&list, Vec::new());
    Ok(Some(DexExecutionResult::Value(list)))
}

fn return_false(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

const RUNNING_APP_PROCESS_INFO: &str = "Landroid/app/ActivityManager$RunningAppProcessInfo;";

const IMPORTANCE_FOREGROUND: i32 = 100;

pub(crate) const HEAP_GROWTH_LIMIT_MEGABYTES: i32 = 256;

fn memory_class(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(HEAP_GROWTH_LIMIT_MEGABYTES)))
}

fn large_memory_class(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(512)))
}
