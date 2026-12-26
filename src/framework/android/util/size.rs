use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Size.java#Size, getWidth, getHeight
// cite: frameworks-base SizeF.java#SizeF, getWidth, getHeight
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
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
    },
    FrameworkClassSpec {
        descriptor: SIZE_F,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(FF)V",
                handler: size_f_init,
            },
            MethodSpec {
                name: "getWidth",
                proto: "()F",
                handler: size_f_get_width,
            },
            MethodSpec {
                name: "getHeight",
                proto: "()F",
                handler: size_f_get_height,
            },
        ],
    },
];

const SIZE_F: &str = "Landroid/util/SizeF;";

fn size_f_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: SIZE_F.to_owned(),
        type_descriptor: "F".to_owned(),
        name: name.to_owned(),
    }
}

fn size_f_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Float(width), DexValue::Float(height)]) = call.args() else {
        return Ok(None);
    };
    if !width.is_finite() || !height.is_finite() {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    call.write_field(receiver, &size_f_field("mWidth"), DexValue::Float(*width));
    call.write_field(receiver, &size_f_field("mHeight"), DexValue::Float(*height));
    Ok(Some(DexExecutionResult::Void))
}

fn size_f_get_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    size_f_get(call, "mWidth")
}

fn size_f_get_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    size_f_get(call, "mHeight")
}

fn size_f_get(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &size_f_field(name))
        .map(DexExecutionResult::Value))
}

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
