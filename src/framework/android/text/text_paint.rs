use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind,
    InstanceFieldSpec, MethodSpec, ACC_PUBLIC,
};

// cite: frameworks-base TextPaint.java#TextPaint, bgColor, baselineShift, linkColor, drawableState, density, underlineColor, underlineThickness
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/text/TextPaint;",
    superclass: Some("Landroid/graphics/Paint;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[
        InstanceFieldSpec {
            name: "bgColor",
            type_descriptor: "I",
            default: default_int_zero,
            writable: true,
        },
        InstanceFieldSpec {
            name: "baselineShift",
            type_descriptor: "I",
            default: default_int_zero,
            writable: true,
        },
        InstanceFieldSpec {
            name: "linkColor",
            type_descriptor: "I",
            default: default_int_zero,
            writable: true,
        },
        InstanceFieldSpec {
            name: "drawableState",
            type_descriptor: "[I",
            default: default_null,
            writable: true,
        },
        InstanceFieldSpec {
            name: "density",
            type_descriptor: "F",
            default: default_density,
            writable: true,
        },
        InstanceFieldSpec {
            name: "underlineColor",
            type_descriptor: "I",
            default: default_int_zero,
            writable: true,
        },
        InstanceFieldSpec {
            name: "underlineThickness",
            type_descriptor: "F",
            default: default_float_zero,
            writable: true,
        },
    ],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(I)V",
            handler: init_with_flags,
        },
        // cite: frameworks-base TextPaint.java#set
        MethodSpec {
            name: "set",
            proto: "(Landroid/text/TextPaint;)V",
            handler: set,
        },
    ],
}];

fn default_int_zero(_: &FrameworkFieldContext<'_>, _: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_float_zero(_: &FrameworkFieldContext<'_>, _: &DexValue) -> Option<DexValue> {
    Some(DexValue::Float(0.0))
}

fn default_density(_: &FrameworkFieldContext<'_>, _: &DexValue) -> Option<DexValue> {
    Some(DexValue::Float(1.0))
}

fn default_null(_: &FrameworkFieldContext<'_>, _: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

// cite: frameworks-base TextPaint.java#TextPaint
fn init_with_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().paint_init_with_flags(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, source]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(source) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.vm().paint_copy(paint, source);
    for spec in CLASSES[0].instance_fields {
        let field = DexFieldId {
            class_descriptor: CLASSES[0].descriptor.to_owned(),
            type_descriptor: spec.type_descriptor.to_owned(),
            name: spec.name.to_owned(),
        };
        if let Some(value) = call.read_field(source, &field) {
            call.write_field(paint, &field, value);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}
