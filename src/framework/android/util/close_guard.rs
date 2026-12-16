use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base CloseGuard.java#CloseGuard, open, close
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/CloseGuard;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init,
        },
        MethodSpec {
            name: "open",
            proto: "(Ljava/lang/String;)V",
            handler: open,
        },
        MethodSpec {
            name: "close",
            proto: "()V",
            handler: close,
        },
    ],
}];

fn init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn open(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match call.arg(1) {
        Some(DexValue::Null) => Ok(Some(errors::throw(
            call,
            "Ljava/lang/NullPointerException;",
            "closer == null",
        ))),
        Some(_) => Ok(Some(DexExecutionResult::Void)),
        None => Ok(None),
    }
}

fn close(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
