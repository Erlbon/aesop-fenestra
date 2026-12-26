use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base MenuInflater.java#MenuInflater
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/view/MenuInflater;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base MenuInflater.java#MenuInflater
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;)V",
            handler: init_context,
        },
        // cite: frameworks-base MenuInflater.java#inflate
        MethodSpec {
            name: "inflate",
            proto: "(ILandroid/view/Menu;)V",
            handler: inflate,
        },
    ],
}];

fn init_context(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn inflate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(resource_id), menu]) = call.args() else {
        return Ok(None);
    };
    if !call.vm().is_platform_menu(menu) {
        return Ok(None);
    }
    call.vm().inflate_menu(*resource_id, menu)?;
    Ok(Some(DexExecutionResult::Void))
}
