use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Size.java#Size, getWidth, getHeight
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/Size;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(II)V",
            handler: size_init,
        },
        MethodSpec {
            name: "getWidth",
            proto: "()I",
            handler: size_get_width,
        },
        MethodSpec {
            name: "getHeight",
            proto: "()I",
            handler: size_get_height,
        },
    ],
}];

fn size_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/util/Size;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn new_size(call: &FrameworkCall<'_>, width: i32, height: i32) -> DexValue {
    let size = call.alloc_object("Landroid/util/Size;");
    call.write_field(&size, &size_field("width"), DexValue::Int(width));
    call.write_field(&size, &size_field("height"), DexValue::Int(height));
    size
}

fn size_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(width), DexValue::Int(height)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &size_field("width"), DexValue::Int(*width));
    call.write_field(receiver, &size_field("height"), DexValue::Int(*height));
    Ok(Some(DexExecutionResult::Void))
}

fn size_get_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    size_get(call, "width")
}

fn size_get_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    size_get(call, "height")
}

fn size_get(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = call.read_field(receiver, &size_field(name)) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(value)))
}
