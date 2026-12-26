use skia_safe::Matrix;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::graphics::rectf::write_rectf_edges;
use crate::framework::android::view::impls::helpers::canvas_float_argument;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_PUBLIC,
};

// cite: frameworks-base Matrix.java#Matrix
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/Matrix;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Matrix.java#Matrix
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: reset,
        },
        // cite: frameworks-base Matrix.java#Matrix
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/graphics/Matrix;)V",
            handler: set,
        },
        // cite: frameworks-base Matrix.java#set
        MethodSpec {
            name: "set",
            proto: "(Landroid/graphics/Matrix;)V",
            handler: set,
        },
        // cite: frameworks-base Matrix.java#isIdentity
        MethodSpec {
            name: "isIdentity",
            proto: "()Z",
            handler: is_identity,
        },
        // cite: frameworks-base Matrix.java#reset
        MethodSpec {
            name: "reset",
            proto: "()V",
            handler: reset,
        },
        // cite: frameworks-base Matrix.java#setTranslate
        MethodSpec {
            name: "setTranslate",
            proto: "(FF)V",
            handler: set_translate,
        },
        // cite: frameworks-base Matrix.java#setScale
        MethodSpec {
            name: "setScale",
            proto: "(FF)V",
            handler: set_scale,
        },
        // cite: frameworks-base Matrix.java#setScale
        MethodSpec {
            name: "setScale",
            proto: "(FFFF)V",
            handler: set_scale,
        },
        // cite: frameworks-base Matrix.java#setRotate
        MethodSpec {
            name: "setRotate",
            proto: "(F)V",
            handler: set_rotate,
        },
        // cite: frameworks-base Matrix.java#setRotate
        MethodSpec {
            name: "setRotate",
            proto: "(FFF)V",
            handler: set_rotate,
        },
        // cite: frameworks-base Matrix.java#preTranslate
        MethodSpec {
            name: "preTranslate",
            proto: "(FF)Z",
            handler: pre_translate,
        },
        // cite: frameworks-base Matrix.java#preScale
        MethodSpec {
            name: "preScale",
            proto: "(FF)Z",
            handler: pre_scale,
        },
        // cite: frameworks-base Matrix.java#preScale
        MethodSpec {
            name: "preScale",
            proto: "(FFFF)Z",
            handler: pre_scale,
        },
        // cite: frameworks-base Matrix.java#preRotate
        MethodSpec {
            name: "preRotate",
            proto: "(F)Z",
            handler: pre_rotate,
        },
        // cite: frameworks-base Matrix.java#preRotate
        MethodSpec {
            name: "preRotate",
            proto: "(FFF)Z",
            handler: pre_rotate,
        },
        // cite: frameworks-base Matrix.java#preConcat
        MethodSpec {
            name: "preConcat",
            proto: "(Landroid/graphics/Matrix;)Z",
            handler: pre_concat,
        },
        // cite: frameworks-base Matrix.java#postTranslate
        MethodSpec {
            name: "postTranslate",
            proto: "(FF)Z",
            handler: post_translate,
        },
        // cite: frameworks-base Matrix.java#postScale
        MethodSpec {
            name: "postScale",
            proto: "(FF)Z",
            handler: post_scale,
        },
        // cite: frameworks-base Matrix.java#postScale
        MethodSpec {
            name: "postScale",
            proto: "(FFFF)Z",
            handler: post_scale,
        },
        // cite: frameworks-base Matrix.java#postRotate
        MethodSpec {
            name: "postRotate",
            proto: "(F)Z",
            handler: post_rotate,
        },
        // cite: frameworks-base Matrix.java#postRotate
        MethodSpec {
            name: "postRotate",
            proto: "(FFF)Z",
            handler: post_rotate,
        },
        // cite: frameworks-base Matrix.java#postConcat
        MethodSpec {
            name: "postConcat",
            proto: "(Landroid/graphics/Matrix;)Z",
            handler: post_concat,
        },
        // cite: frameworks-base Matrix.java#invert
        MethodSpec {
            name: "invert",
            proto: "(Landroid/graphics/Matrix;)Z",
            handler: invert,
        },
        // cite: frameworks-base Matrix.java#mapPoints
        MethodSpec {
            name: "mapPoints",
            proto: "([F)V",
            handler: map_points,
        },
        // cite: frameworks-base Matrix.java#mapVectors
        MethodSpec {
            name: "mapVectors",
            proto: "([F)V",
            handler: map_vectors,
        },
        // cite: frameworks-base Matrix.java#mapRect
        MethodSpec {
            name: "mapRect",
            proto: "(Landroid/graphics/RectF;)Z",
            handler: map_rect,
        },
        // cite: frameworks-base Matrix.java#setValues
        MethodSpec {
            name: "setValues",
            proto: "([F)V",
            handler: set_values,
        },
        // cite: frameworks-base Matrix.java#getValues
        MethodSpec {
            name: "getValues",
            proto: "([F)V",
            handler: get_values,
        },
    ],
}];

pub(crate) fn matrix_of(call: &FrameworkCall<'_>, matrix: &DexValue) -> Matrix {
    let mut skia_matrix = Matrix::new_identity();
    skia_matrix.set_9(&call.vm().matrix_values(matrix));
    skia_matrix
}

pub(crate) fn store_matrix(call: &FrameworkCall<'_>, target: &DexValue, matrix: &Matrix) {
    let mut values = [0.0; 9];
    matrix.get_9(&mut values);
    call.vm().set_matrix_values(target, values);
}

fn float_arguments(call: &FrameworkCall<'_>) -> Option<Vec<f32>> {
    call.args()?
        .iter()
        .skip(1)
        .map(canvas_float_argument)
        .collect()
}

fn pivot(rest: &[f32]) -> Option<(f32, f32)> {
    match rest {
        [x, y] => Some((*x, *y)),
        _ => None,
    }
}

fn change(call: &mut FrameworkCall<'_>, apply: impl FnOnce(&mut Matrix, &[f32])) -> Option<()> {
    let receiver = call.arg(0)?.clone();
    let arguments = float_arguments(call)?;
    let mut matrix = matrix_of(call, &receiver);
    apply(&mut matrix, &arguments);
    store_matrix(call, &receiver, &matrix);
    Some(())
}

fn void(changed: Option<()>) -> Result<Option<DexExecutionResult>> {
    Ok(changed.map(|()| DexExecutionResult::Void))
}

fn always_true(changed: Option<()>) -> Result<Option<DexExecutionResult>> {
    Ok(changed.map(|()| DexExecutionResult::Int(1)))
}

fn reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void(change(call, |matrix, _| {
        matrix.reset();
    }))
}

fn set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, source]) = call.args() else {
        return Ok(None);
    };
    let matrix = if call.value_is_object_like(source) {
        matrix_of(call, source)
    } else {
        Matrix::new_identity()
    };
    store_matrix(call, receiver, &matrix);
    Ok(Some(DexExecutionResult::Void))
}

fn is_identity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        matrix_of(call, receiver).is_identity(),
    ))))
}

fn set_translate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void(change(call, |matrix, arguments| {
        matrix.set_translate((arguments[0], arguments[1]));
    }))
}

fn set_scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void(change(call, |matrix, arguments| {
        matrix.set_scale(
            (arguments[0], arguments[1]),
            pivot(&arguments[2..]).map(Into::into),
        );
    }))
}

fn set_rotate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void(change(call, |matrix, arguments| {
        matrix.set_rotate(arguments[0], pivot(&arguments[1..]).map(Into::into));
    }))
}

fn pre_translate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(change(call, |matrix, arguments| {
        matrix.pre_translate((arguments[0], arguments[1]));
    }))
}

fn pre_scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(change(call, |matrix, arguments| {
        matrix.pre_scale(
            (arguments[0], arguments[1]),
            pivot(&arguments[2..]).map(Into::into),
        );
    }))
}

fn pre_rotate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(change(call, |matrix, arguments| {
        matrix.pre_rotate(arguments[0], pivot(&arguments[1..]).map(Into::into));
    }))
}

fn post_translate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(change(call, |matrix, arguments| {
        matrix.post_translate((arguments[0], arguments[1]));
    }))
}

fn post_scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(change(call, |matrix, arguments| {
        matrix.post_scale(
            (arguments[0], arguments[1]),
            pivot(&arguments[2..]).map(Into::into),
        );
    }))
}

fn post_rotate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(change(call, |matrix, arguments| {
        matrix.post_rotate(arguments[0], pivot(&arguments[1..]).map(Into::into));
    }))
}

fn concat(call: &FrameworkCall<'_>, apply: fn(&mut Matrix, &Matrix)) -> Option<()> {
    let [receiver, other] = call.args()? else {
        return None;
    };
    if !call.value_is_object_like(other) {
        return None;
    }
    let mut matrix = matrix_of(call, receiver);
    apply(&mut matrix, &matrix_of(call, other));
    store_matrix(call, receiver, &matrix);
    Some(())
}

fn pre_concat(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(concat(call, |matrix, other| {
        matrix.pre_concat(other);
    }))
}

fn post_concat(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    always_true(concat(call, |matrix, other| {
        matrix.post_concat(other);
    }))
}

fn invert(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, inverse]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(inverse) {
        return Ok(None);
    }
    let inverted = matrix_of(call, receiver).invert();
    if let Some(matrix) = &inverted {
        store_matrix(call, inverse, matrix);
    }
    Ok(Some(DexExecutionResult::Int(i32::from(inverted.is_some()))))
}

fn map_pairs(call: &FrameworkCall<'_>, map: fn(&Matrix, f32, f32) -> (f32, f32)) -> Option<()> {
    let [receiver, points] = call.args()? else {
        return None;
    };
    let matrix = matrix_of(call, receiver);
    let coordinates = call
        .vm()
        .array_to_vec(points)?
        .iter()
        .map(canvas_float_argument)
        .collect::<Option<Vec<_>>>()?;
    for (index, pair) in coordinates.chunks_exact(2).enumerate() {
        let (x, y) = map(&matrix, pair[0], pair[1]);
        call.vm()
            .array_set(points, index * 2, DexValue::Float(x))
            .then_some(())?;
        call.vm()
            .array_set(points, index * 2 + 1, DexValue::Float(y))
            .then_some(())?;
    }
    Some(())
}

fn map_points(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void(map_pairs(call, |matrix, x, y| {
        let mapped = matrix.map_point((x, y));
        (mapped.x, mapped.y)
    }))
}

fn map_vectors(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void(map_pairs(call, |matrix, x, y| {
        let mapped = matrix.map_vector((x, y));
        (mapped.x, mapped.y)
    }))
}

fn map_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, rect]) = call.args() else {
        return Ok(None);
    };
    let Some([left, top, right, bottom]) = call.vm().rect_edges(rect) else {
        return Ok(None);
    };
    let (mapped, stays_rect) =
        matrix_of(call, receiver).map_rect(skia_safe::Rect::new(left, top, right, bottom));
    write_rectf_edges(
        call,
        rect,
        [mapped.left, mapped.top, mapped.right, mapped.bottom],
    );
    Ok(Some(DexExecutionResult::Int(i32::from(stays_rect))))
}

fn set_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .matrix_set_values(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .matrix_get_values(invocation)
        .map(|()| DexExecutionResult::Void))
}
