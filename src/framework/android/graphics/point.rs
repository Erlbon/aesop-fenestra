use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, InstanceFieldSpec, MethodSpec,
    ACC_PUBLIC,
};

// cite: frameworks-base Point.java#Point
// cite: frameworks-base PointF.java#PointF, set, offset, negate
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Point;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "x",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "y",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
        ],
        methods: &[
            // cite: frameworks-base Point.java#Point
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_empty,
            },
            MethodSpec {
                name: "<init>",
                proto: "(II)V",
                handler: point_init_xy,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/PointF;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "x",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "y",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
        ],
        methods: &[
            // cite: frameworks-base PointF.java#PointF
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: pointf_init_default,
            },
            MethodSpec {
                name: "<init>",
                proto: "(FF)V",
                handler: pointf_set_xy,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/Point;)V",
                handler: pointf_init_point,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/PointF;)V",
                handler: pointf_set_pointf,
            },
            // cite: frameworks-base PointF.java#set
            MethodSpec {
                name: "set",
                proto: "(FF)V",
                handler: pointf_set_xy,
            },
            MethodSpec {
                name: "set",
                proto: "(Landroid/graphics/PointF;)V",
                handler: pointf_set_pointf,
            },
            // cite: frameworks-base PointF.java#offset
            MethodSpec {
                name: "offset",
                proto: "(FF)V",
                handler: pointf_offset,
            },
            // cite: frameworks-base PointF.java#negate
            MethodSpec {
                name: "negate",
                proto: "()V",
                handler: pointf_negate,
            },
        ],
    },
];

fn default_int_zero(
    _ctx: &crate::framework::FrameworkFieldContext<'_>,
    _object: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_float_zero(
    _ctx: &crate::framework::FrameworkFieldContext<'_>,
    _object: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Float(0.0))
}

fn pointf_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/PointF;".to_owned(),
        name: name.to_owned(),
        type_descriptor: "F".to_owned(),
    }
}

fn point_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Point;".to_owned(),
        name: name.to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn read_f32_arg(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(v) => Some(*v),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

fn init_empty(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Point.java#Point
fn point_init_xy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, x @ DexValue::Int(_), y @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, x, y) = (receiver.clone(), x.clone(), y.clone());
    call.write_field(&receiver, &point_field("x"), x);
    call.write_field(&receiver, &point_field("y"), y);
    Ok(Some(DexExecutionResult::Void))
}

fn pointf_init_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(&receiver, &pointf_field("x"), DexValue::Float(0.0));
    call.write_field(&receiver, &pointf_field("y"), DexValue::Float(0.0));
    Ok(Some(DexExecutionResult::Void))
}

fn pointf_set_xy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, x, y]) = call.args() else {
        return Ok(None);
    };
    let (Some(x), Some(y)) = (read_f32_arg(x), read_f32_arg(y)) else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(&receiver, &pointf_field("x"), DexValue::Float(x));
    call.write_field(&receiver, &pointf_field("y"), DexValue::Float(y));
    Ok(Some(DexExecutionResult::Void))
}

fn pointf_init_point(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, point]) = call.args() else {
        return Ok(None);
    };
    if matches!(point, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let receiver = receiver.clone();
    let x = match call.read_field(point, &point_field("x")) {
        Some(DexValue::Int(v)) => v as f32,
        _ => 0.0,
    };
    let y = match call.read_field(point, &point_field("y")) {
        Some(DexValue::Int(v)) => v as f32,
        _ => 0.0,
    };
    call.write_field(&receiver, &pointf_field("x"), DexValue::Float(x));
    call.write_field(&receiver, &pointf_field("y"), DexValue::Float(y));
    Ok(Some(DexExecutionResult::Void))
}

fn pointf_set_pointf(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    if matches!(other, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let receiver = receiver.clone();
    let x = call
        .read_field(other, &pointf_field("x"))
        .and_then(|v| read_f32_arg(&v))
        .unwrap_or(0.0);
    let y = call
        .read_field(other, &pointf_field("y"))
        .and_then(|v| read_f32_arg(&v))
        .unwrap_or(0.0);
    call.write_field(&receiver, &pointf_field("x"), DexValue::Float(x));
    call.write_field(&receiver, &pointf_field("y"), DexValue::Float(y));
    Ok(Some(DexExecutionResult::Void))
}

fn pointf_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dx, dy]) = call.args() else {
        return Ok(None);
    };
    let (Some(dx), Some(dy)) = (read_f32_arg(dx), read_f32_arg(dy)) else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let x = call
        .read_field(&receiver, &pointf_field("x"))
        .and_then(|v| read_f32_arg(&v))
        .unwrap_or(0.0);
    let y = call
        .read_field(&receiver, &pointf_field("y"))
        .and_then(|v| read_f32_arg(&v))
        .unwrap_or(0.0);
    call.write_field(&receiver, &pointf_field("x"), DexValue::Float(x + dx));
    call.write_field(&receiver, &pointf_field("y"), DexValue::Float(y + dy));
    Ok(Some(DexExecutionResult::Void))
}

fn pointf_negate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let x = call
        .read_field(&receiver, &pointf_field("x"))
        .and_then(|v| read_f32_arg(&v))
        .unwrap_or(0.0);
    let y = call
        .read_field(&receiver, &pointf_field("y"))
        .and_then(|v| read_f32_arg(&v))
        .unwrap_or(0.0);
    call.write_field(&receiver, &pointf_field("x"), DexValue::Float(-x));
    call.write_field(&receiver, &pointf_field("y"), DexValue::Float(-y));
    Ok(Some(DexExecutionResult::Void))
}
