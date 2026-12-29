use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::core_impl::throwable_cause_field;
use crate::framework::java::net::errors::UNKNOWN_HOST_EXCEPTION;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Log.java#Log
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/Log;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Log.java#isLoggable
        MethodSpec {
            name: "isLoggable",
            proto: "(Ljava/lang/String;I)Z",
            handler: return_zero,
        },
        // cite: frameworks-base Log.java#getStackTraceString
        MethodSpec {
            name: "getStackTraceString",
            proto: "(Ljava/lang/Throwable;)Ljava/lang/String;",
            handler: get_stack_trace_string,
        },
        // cite: frameworks-base Log.java#println
        MethodSpec {
            name: "println",
            proto: "(ILjava/lang/String;Ljava/lang/String;)I",
            handler: return_zero,
        },
        // cite: frameworks-base Log.java#v
        MethodSpec {
            name: "v",
            proto: "(Ljava/lang/String;Ljava/lang/String;)I",
            handler: return_zero,
        },
        MethodSpec {
            name: "v",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)I",
            handler: return_zero,
        },
        // cite: frameworks-base Log.java#d
        MethodSpec {
            name: "d",
            proto: "(Ljava/lang/String;Ljava/lang/String;)I",
            handler: return_zero,
        },
        MethodSpec {
            name: "d",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)I",
            handler: return_zero,
        },
        // cite: frameworks-base Log.java#i
        MethodSpec {
            name: "i",
            proto: "(Ljava/lang/String;Ljava/lang/String;)I",
            handler: return_zero,
        },
        MethodSpec {
            name: "i",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)I",
            handler: return_zero,
        },
        // cite: frameworks-base Log.java#w
        MethodSpec {
            name: "w",
            proto: "(Ljava/lang/String;Ljava/lang/String;)I",
            handler: return_zero,
        },
        MethodSpec {
            name: "w",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)I",
            handler: return_zero,
        },
        MethodSpec {
            name: "w",
            proto: "(Ljava/lang/String;Ljava/lang/Throwable;)I",
            handler: return_zero,
        },
        // cite: frameworks-base Log.java#e
        MethodSpec {
            name: "e",
            proto: "(Ljava/lang/String;Ljava/lang/String;)I",
            handler: return_zero,
        },
        MethodSpec {
            name: "e",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)I",
            handler: return_zero,
        },
    ],
}];

// cite: frameworks-base Log.java#getStackTraceString
fn get_stack_trace_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(throwable) = call.arg(0) else {
        return Ok(None);
    };
    let is_null = |value: &DexValue| matches!(value, DexValue::Null | DexValue::Int(0));
    let mut cause = throwable.clone();
    while !is_null(&cause) {
        if call.vm().value_matches_type(&cause, UNKNOWN_HOST_EXCEPTION) {
            return Ok(Some(string_result(String::new())));
        }
        cause = call
            .read_field(&cause, &throwable_cause_field())
            .unwrap_or(DexValue::Null);
    }
    if is_null(throwable) {
        return Ok(Some(string_result(String::new())));
    }
    Ok(call.vm().throwable_stack_text(throwable).map(string_result))
}

fn string_result(text: String) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::String(text.into()))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}
