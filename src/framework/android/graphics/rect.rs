use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::rect_int_field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base Rect.java#Rect
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/Rect;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Rect.java#Rect
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init_empty,
        },
        // cite: frameworks-base Rect.java#Rect
        MethodSpec {
            name: "<init>",
            proto: "(IIII)V",
            handler: init_coords,
        },
        // cite: frameworks-base Rect.java#Rect
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/graphics/Rect;)V",
            handler: init_copy,
        },
        // cite: frameworks-base Rect.java#set
        MethodSpec {
            name: "set",
            proto: "(IIII)V",
            handler: set_coords,
        },
        // cite: frameworks-base Rect.java#set
        MethodSpec {
            name: "set",
            proto: "(Landroid/graphics/Rect;)V",
            handler: set_from_rect,
        },
        // cite: frameworks-base Rect.java#setEmpty
        MethodSpec {
            name: "setEmpty",
            proto: "()V",
            handler: set_empty,
        },
        // cite: frameworks-base Rect.java#offset
        MethodSpec {
            name: "offset",
            proto: "(II)V",
            handler: offset,
        },
        // cite: frameworks-base Rect.java#width
        MethodSpec {
            name: "width",
            proto: "()I",
            handler: dimension,
        },
        // cite: frameworks-base Rect.java#height
        MethodSpec {
            name: "height",
            proto: "()I",
            handler: dimension,
        },
    ],
}];

fn init_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rect_set_empty(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_coords(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rect_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_copy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation
        .arguments
        .get(1)
        .map(|value| value == &DexValue::Null)
        == Some(true)
    {
        let empty = DexInvocation {
            kind: invocation.kind,
            range: invocation.range,
            method_index: invocation.method_index,
            argument_registers: invocation.argument_registers.clone(),
            arguments: smallvec::smallvec![invocation.arguments[0].clone()],
        };
        return Ok(call
            .vm()
            .rect_set_empty(&empty)
            .map(|()| DexExecutionResult::Void));
    }
    Ok(call
        .vm()
        .rect_set_from_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_coords(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rect_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_from_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rect_set_from_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(&[ref rect, DexValue::Int(dx), DexValue::Int(dy)]) = call.args() else {
        return Ok(None);
    };
    for (edge, distance) in [("left", dx), ("top", dy), ("right", dx), ("bottom", dy)] {
        let field = rect_int_field(edge);
        let position = match call.read_field(rect, &field) {
            Some(DexValue::Int(position)) => position,
            _ => 0,
        };
        let moved = DexValue::Int(position.wrapping_add(distance));
        call.write_field(rect, &field, moved);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rect_set_empty(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rect_dimension(invocation, call.method().name.as_str())
        .map(DexExecutionResult::Int))
}
