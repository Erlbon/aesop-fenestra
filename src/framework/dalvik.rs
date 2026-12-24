use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::constants::BOOTSTRAP_ANDROID_SDK_INT;
use crate::framework::java::lang::reflect_impl::APP_CLASS_LOADER;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[CLASSES];

// cite: libcore VMRuntime.java#VMRuntime
// cite: libcore VMStack.java#VMStack
const CLASSES: &[FrameworkClassSpec] = &[
    // cite: libcore Compatibility.java#Compatibility
    FrameworkClassSpec {
        descriptor: "Landroid/compat/Compatibility;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore Compatibility.java#isChangeEnabled
        methods: &[MethodSpec {
            name: "isChangeEnabled",
            proto: "(J)Z",
            handler: is_change_enabled,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ldalvik/system/VMRuntime;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore VMRuntime.java#getRuntime, getSdkVersion, getTargetSdkVersion
        methods: &[
            MethodSpec {
                name: "getRuntime",
                proto: "()Ldalvik/system/VMRuntime;",
                handler: get_runtime,
            },
            MethodSpec {
                name: "getSdkVersion",
                proto: "()I",
                handler: get_sdk_version,
            },
            MethodSpec {
                name: "getTargetSdkVersion",
                proto: "()I",
                handler: get_target_sdk_version,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ldalvik/system/VMStack;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore VMStack.java#getClosestUserClassLoader, getThreadStackTrace
        methods: &[
            MethodSpec {
                name: "getClosestUserClassLoader",
                proto: "()Ljava/lang/ClassLoader;",
                handler: get_closest_user_class_loader,
            },
            MethodSpec {
                name: "getThreadStackTrace",
                proto: "(Ljava/lang/Thread;)[Ljava/lang/StackTraceElement;",
                handler: get_thread_stack_trace,
            },
        ],
    },
];

// cite: libcore VMRuntime.java#getRuntime
fn get_runtime(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ldalvik/system/VMRuntime;:theRuntime"),
    ))))
}

// cite: libcore VMRuntime.java#getSdkVersion
fn get_sdk_version(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(BOOTSTRAP_ANDROID_SDK_INT)))
}

// cite: libcore VMRuntime.java#getTargetSdkVersion
fn get_target_sdk_version(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(
        call.vm().target_sdk_version(),
    )))
}

// cite: libcore VMStack.java#getClosestUserClassLoader
fn get_closest_user_class_loader(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(APP_CLASS_LOADER),
    ))))
}

// cite: libcore VMStack.java#getThreadStackTrace
// cite: libcore Thread.java#getStackTrace
fn is_change_enabled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore UUID.java#ENABLE_STRICT_VALIDATION
    const STRICT_UUIDS: i64 = 263_076_149;
    const ANDROID_14: i32 = 34;
    Ok(match call.arg(0) {
        Some(DexValue::Long(STRICT_UUIDS)) => Some(DexExecutionResult::Int(i32::from(
            call.vm().target_sdk_version() >= ANDROID_14,
        ))),
        _ => None,
    })
}

fn get_thread_stack_trace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(call.alloc_filled_array(
        "[Ljava/lang/StackTraceElement;",
        Vec::new(),
    ))))
}
