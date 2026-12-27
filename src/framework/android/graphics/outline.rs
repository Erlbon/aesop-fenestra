use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base Outline.java#Outline
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/Outline;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Outline.java#Outline
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init_empty,
        },
        // cite: frameworks-base Outline.java#setRoundRect
        MethodSpec {
            name: "setRoundRect",
            proto: "(IIIIF)V",
            handler: set_round_rect,
        },
        // cite: frameworks-base Outline.java#setPath
        MethodSpec {
            name: "setPath",
            proto: "(Landroid/graphics/Path;)V",
            handler: set_path,
        },
        // cite: frameworks-base Outline.java#offset
        MethodSpec {
            name: "offset",
            proto: "(II)V",
            handler: offset,
        },
        // cite: frameworks-base Outline.java#canClip
        MethodSpec {
            name: "canClip",
            proto: "()Z",
            handler: can_clip,
        },
        // cite: frameworks-base Outline.java#setAlpha
        MethodSpec {
            name: "setAlpha",
            proto: "(F)V",
            handler: set_alpha,
        },
    ],
}];

fn init_empty(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn set_round_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .outline_set_round_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .outline_set_path(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([outline, DexValue::Int(dx), DexValue::Int(dy)]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .outline_offset(outline, *dx, *dy)
        .map(|()| DexExecutionResult::Void))
}

fn can_clip(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn set_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .outline_set_alpha(invocation)
        .map(|()| DexExecutionResult::Void))
}
