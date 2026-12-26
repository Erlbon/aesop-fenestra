use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::rectf_float_field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_PUBLIC,
};

// cite: frameworks-base RectF.java#RectF
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/RectF;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base RectF.java#RectF
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init_empty,
        },
        // cite: frameworks-base RectF.java#RectF
        MethodSpec {
            name: "<init>",
            proto: "(FFFF)V",
            handler: set_coords,
        },
        // cite: frameworks-base RectF.java#set
        MethodSpec {
            name: "set",
            proto: "(FFFF)V",
            handler: set_coords,
        },
        // cite: frameworks-base RectF.java#width
        MethodSpec {
            name: "width",
            proto: "()F",
            handler: dimension,
        },
        // cite: frameworks-base RectF.java#height
        MethodSpec {
            name: "height",
            proto: "()F",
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
        .initialize_rectf(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_coords(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rectf_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .rectf_dimension(invocation, call.method().name.as_str())
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

pub(crate) fn write_rectf_edges(call: &FrameworkCall<'_>, rect: &DexValue, edges: [f32; 4]) {
    for (name, edge) in ["left", "top", "right", "bottom"].into_iter().zip(edges) {
        call.write_field(rect, &rectf_float_field(name), DexValue::Float(edge));
    }
}
