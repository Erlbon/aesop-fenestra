use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Insets.java#Insets
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/Insets;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Insets.java#of
        MethodSpec {
            name: "of",
            proto: "(IIII)Landroid/graphics/Insets;",
            handler: of_coords,
        },
    ],
}];

fn of_coords(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let [DexValue::Int(left), DexValue::Int(top), DexValue::Int(right), DexValue::Int(bottom)] =
        args
    else {
        return Ok(None);
    };
    let values = [*left, *top, *right, *bottom];
    Ok(Some(DexExecutionResult::Value(new_insets(call, values))))
}

pub(crate) fn new_insets(call: &FrameworkCall<'_>, values: [i32; 4]) -> DexValue {
    let insets = call.alloc_object("Landroid/graphics/Insets;");
    for (name, value) in ["left", "top", "right", "bottom"].into_iter().zip(values) {
        call.write_field(&insets, &insets_int_field(name), DexValue::Int(value));
    }
    insets
}

fn insets_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Insets;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}
