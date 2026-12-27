use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::prelude::canvas_float_argument;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ENUM, ACC_FINAL,
    ACC_PUBLIC,
};

// cite: frameworks-base Path.java#Path, FillType, Direction, Op
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Path;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Path.java#Path
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_empty,
            },
            // cite: frameworks-base Path.java#setFillType
            MethodSpec {
                name: "setFillType",
                proto: "(Landroid/graphics/Path$FillType;)V",
                handler: set_fill_type,
            },
            // cite: frameworks-base Path.java#getFillType
            MethodSpec {
                name: "getFillType",
                proto: "()Landroid/graphics/Path$FillType;",
                handler: get_fill_type,
            },
            // cite: frameworks-base Path.java#transform
            MethodSpec {
                name: "transform",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: transform,
            },
            // cite: frameworks-base Path.java#computeBounds
            MethodSpec {
                name: "computeBounds",
                proto: "(Landroid/graphics/RectF;Z)V",
                handler: compute_bounds,
            },
            // cite: frameworks-base Path.java#isEmpty
            MethodSpec {
                name: "isEmpty",
                proto: "()Z",
                handler: is_empty,
            },
            // cite: frameworks-base Path.java#reset
            MethodSpec {
                name: "reset",
                proto: "()V",
                handler: rewind,
            },
            // cite: frameworks-base Path.java#rewind
            MethodSpec {
                name: "rewind",
                proto: "()V",
                handler: rewind,
            },
            // cite: frameworks-base Path.java#moveTo
            MethodSpec {
                name: "moveTo",
                proto: "(FF)V",
                handler: move_to,
            },
            // cite: frameworks-base Path.java#rMoveTo
            MethodSpec {
                name: "rMoveTo",
                proto: "(FF)V",
                handler: r_move_to,
            },
            // cite: frameworks-base Path.java#lineTo
            MethodSpec {
                name: "lineTo",
                proto: "(FF)V",
                handler: line_to,
            },
            // cite: frameworks-base Path.java#rLineTo
            MethodSpec {
                name: "rLineTo",
                proto: "(FF)V",
                handler: r_line_to,
            },
            // cite: frameworks-base Path.java#quadTo
            MethodSpec {
                name: "quadTo",
                proto: "(FFFF)V",
                handler: quad_to,
            },
            // cite: frameworks-base Path.java#cubicTo
            MethodSpec {
                name: "cubicTo",
                proto: "(FFFFFF)V",
                handler: cubic_to,
            },
            // cite: frameworks-base Path.java#rCubicTo
            MethodSpec {
                name: "rCubicTo",
                proto: "(FFFFFF)V",
                handler: r_cubic_to,
            },
            // cite: frameworks-base Path.java#addRect
            MethodSpec {
                name: "addRect",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Path$Direction;)V",
                handler: add_rect,
            },
            // cite: frameworks-base Path.java#addPath
            MethodSpec {
                name: "addPath",
                proto: "(Landroid/graphics/Path;FF)V",
                handler: add_path,
            },
            MethodSpec {
                name: "addPath",
                proto: "(Landroid/graphics/Path;)V",
                handler: add_path,
            },
            // cite: frameworks-base Path.java#offset
            MethodSpec {
                name: "offset",
                proto: "(FF)V",
                handler: offset,
            },
            // cite: frameworks-base Path.java#op
            MethodSpec {
                name: "op",
                proto:
                    "(Landroid/graphics/Path;Landroid/graphics/Path;Landroid/graphics/Path$Op;)Z",
                handler: op,
            },
            // cite: frameworks-base Path.java#addRoundRect
            MethodSpec {
                name: "addRoundRect",
                proto: "(Landroid/graphics/RectF;[FLandroid/graphics/Path$Direction;)V",
                handler: add_round_rect,
            },
            // cite: frameworks-base Path.java#addCircle
            MethodSpec {
                name: "addCircle",
                proto: "(FFFLandroid/graphics/Path$Direction;)V",
                handler: add_circle,
            },
            // cite: frameworks-base Path.java#close
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Path$FillType;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["WINDING", "EVEN_ODD", "INVERSE_WINDING", "INVERSE_EVEN_ODD"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Path$Direction;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["CW", "CCW"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Path$Op;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "DIFFERENCE",
            "INTERSECT",
            "UNION",
            "XOR",
            "REVERSE_DIFFERENCE",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn init_empty(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn set_fill_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_set_fill_type(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_fill_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_get_fill_type(invocation)
        .map(DexExecutionResult::Value))
}

fn transform(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_transform(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn compute_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_compute_bounds(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_is_empty(invocation)
        .map(DexExecutionResult::Int))
}

fn rewind(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_rewind(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn move_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_move_to(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn line_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_line_to(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn r_move_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_r_move_to(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn r_line_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_r_line_to(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn quad_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_quad_to(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn cubic_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_cubic_to(invocation, false)
        .map(|()| DexExecutionResult::Void))
}

fn r_cubic_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_cubic_to(invocation, true)
        .map(|()| DexExecutionResult::Void))
}

fn add_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_add_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn add_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let added = match call.args() {
        Some([path, source]) => call.vm().path_add_path(path, source, 0.0, 0.0),
        Some([path, source, dx, dy]) => canvas_float_argument(dx)
            .zip(canvas_float_argument(dy))
            .and_then(|(dx, dy)| call.vm().path_add_path(path, source, dx, dy)),
        _ => None,
    };
    Ok(added.map(|()| DexExecutionResult::Void))
}

fn offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([path, dx, dy]) = call.args() else {
        return Ok(None);
    };
    let moved = canvas_float_argument(dx)
        .zip(canvas_float_argument(dy))
        .and_then(|(dx, dy)| call.vm().path_offset(path, dx, dy));
    Ok(moved.map(|()| DexExecutionResult::Void))
}

fn op(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().path_op(invocation).map(DexExecutionResult::Int))
}

fn add_round_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_add_round_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn add_circle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_add_circle(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .path_close(invocation)
        .map(|()| DexExecutionResult::Void))
}
