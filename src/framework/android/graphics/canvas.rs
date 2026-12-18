use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base BaseCanvas.java#BaseCanvas
// cite: frameworks-base Canvas.java#Canvas
// cite: frameworks-base BaseRecordingCanvas.java#BaseRecordingCanvas
// cite: frameworks-base RecordingCanvas.java#RecordingCanvas
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/BaseCanvas;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Canvas;",
        superclass: Some("Landroid/graphics/BaseCanvas;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Canvas.java#Canvas
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_empty,
            },
            // cite: frameworks-base Canvas.java#Canvas
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/Bitmap;)V",
                handler: init_with_bitmap,
            },
            // cite: frameworks-base Canvas.java#translate
            MethodSpec {
                name: "translate",
                proto: "(FF)V",
                handler: translate,
            },
            // cite: frameworks-base Canvas.java#scale
            MethodSpec {
                name: "scale",
                proto: "(FF)V",
                handler: scale,
            },
            // cite: frameworks-base Canvas.java#rotate
            MethodSpec {
                name: "rotate",
                proto: "(F)V",
                handler: rotate,
            },
            // cite: frameworks-base Canvas.java#save
            MethodSpec {
                name: "save",
                proto: "()I",
                handler: save,
            },
            // cite: frameworks-base Canvas.java#saveLayer
            MethodSpec {
                name: "saveLayer",
                proto: "(FFFFLandroid/graphics/Paint;)I",
                handler: save_layer,
            },
            // cite: frameworks-base Canvas.java#restore, getSaveCount, restoreToCount, getWidth, getHeight
            MethodSpec {
                name: "restore",
                proto: "()V",
                handler: restore,
            },
            MethodSpec {
                name: "getSaveCount",
                proto: "()I",
                handler: get_save_count,
            },
            MethodSpec {
                name: "restoreToCount",
                proto: "(I)V",
                handler: restore_to_count,
            },
            MethodSpec {
                name: "getWidth",
                proto: "()I",
                handler: get_width,
            },
            MethodSpec {
                name: "getHeight",
                proto: "()I",
                handler: get_height,
            },
            // cite: frameworks-base Canvas.java#enableZ
            MethodSpec {
                name: "enableZ",
                proto: "()V",
                handler: enable_z,
            },
            // cite: frameworks-base Canvas.java#disableZ
            MethodSpec {
                name: "disableZ",
                proto: "()V",
                handler: disable_z,
            },
            // cite: frameworks-base Canvas.java#concat
            MethodSpec {
                name: "concat",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: concat,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(FFFFLandroid/graphics/Region$Op;)Z",
                handler: clip_rect_region_op,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(FFFF)Z",
                handler: clip_rect,
            },
            // cite: frameworks-base Canvas.java#clipPath
            MethodSpec {
                name: "clipPath",
                proto: "(Landroid/graphics/Path;)Z",
                handler: clip_path,
            },
            // cite: frameworks-base Canvas.java#clipPath
            MethodSpec {
                name: "clipPath",
                proto: "(Landroid/graphics/Path;Landroid/graphics/Region$Op;)Z",
                handler: clip_path_region_op,
            },
            // cite: frameworks-base Canvas.java#isHardwareAccelerated
            MethodSpec {
                name: "isHardwareAccelerated",
                proto: "()Z",
                handler: is_hardware_accelerated,
            },
            // cite: frameworks-base Canvas.java#getClipBounds
            MethodSpec {
                name: "getClipBounds",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: get_clip_bounds,
            },
            // cite: frameworks-base Canvas.java#drawLine
            MethodSpec {
                name: "drawLine",
                proto: "(FFFFLandroid/graphics/Paint;)V",
                handler: draw_line,
            },
            // cite: frameworks-base Canvas.java#drawRect
            MethodSpec {
                name: "drawRect",
                proto: "(FFFFLandroid/graphics/Paint;)V",
                handler: draw_rect,
            },
            // cite: frameworks-base Canvas.java#drawCircle
            MethodSpec {
                name: "drawCircle",
                proto: "(FFFLandroid/graphics/Paint;)V",
                handler: draw_circle,
            },
            // cite: frameworks-base Canvas.java#drawRoundRect
            MethodSpec {
                name: "drawRoundRect",
                proto: "(FFFFFFLandroid/graphics/Paint;)V",
                handler: draw_round_rect,
            },
            // cite: frameworks-base Canvas.java#drawRoundRect
            MethodSpec {
                name: "drawRoundRect",
                proto: "(Landroid/graphics/RectF;FFLandroid/graphics/Paint;)V",
                handler: draw_round_rect_rectf,
            },
            // cite: frameworks-base Canvas.java#drawText
            MethodSpec {
                name: "drawText",
                proto: "(Ljava/lang/String;FFLandroid/graphics/Paint;)V",
                handler: draw_text,
            },
            MethodSpec {
                name: "drawText",
                proto: "(Ljava/lang/String;IIFFLandroid/graphics/Paint;)V",
                handler: draw_text_range,
            },
            // cite: frameworks-base Canvas.java#drawPath
            MethodSpec {
                name: "drawPath",
                proto: "(Landroid/graphics/Path;Landroid/graphics/Paint;)V",
                handler: draw_path,
            },
            // cite: frameworks-base Canvas.java#drawBitmap
            MethodSpec {
                name: "drawBitmap",
                proto: "(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/Rect;Landroid/graphics/Paint;)V",
                handler: draw_bitmap_rect,
            },
            // cite: frameworks-base Canvas.java#drawBitmap
            MethodSpec {
                name: "drawBitmap",
                proto: "(Landroid/graphics/Bitmap;FFLandroid/graphics/Paint;)V",
                handler: draw_bitmap_at,
            },
            // cite: frameworks-base Canvas.java#drawRenderNode
            MethodSpec {
                name: "drawRenderNode",
                proto: "(Landroid/graphics/RenderNode;)V",
                handler: draw_render_node,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/BaseRecordingCanvas;",
        superclass: Some("Landroid/graphics/Canvas;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/RecordingCanvas;",
        superclass: Some("Landroid/graphics/BaseRecordingCanvas;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn init_empty(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn init_with_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_init_with_bitmap(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn translate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_translate(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_scale(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn rotate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_rotate(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn save(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_save(invocation)
        .map(DexExecutionResult::Int))
}

fn save_layer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_save_layer(invocation)
        .map(DexExecutionResult::Int))
}

fn restore(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_restore(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_save_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_get_save_count(invocation)
        .map(DexExecutionResult::Int))
}

fn restore_to_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_restore_to_count(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_get_width(invocation)
        .map(DexExecutionResult::Int))
}

fn get_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_get_height(invocation)
        .map(DexExecutionResult::Int))
}

fn enable_z(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_set_z_enabled(invocation, true)
        .map(|()| DexExecutionResult::Void))
}

fn disable_z(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_set_z_enabled(invocation, false)
        .map(|()| DexExecutionResult::Void))
}

fn concat(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_concat_matrix(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn clip_rect_region_op(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_clip_rect_region_op(invocation)
        .map(DexExecutionResult::Int))
}

fn clip_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_clip_rect(invocation)
        .map(DexExecutionResult::Int))
}

fn clip_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_clip_path(invocation)
        .map(DexExecutionResult::Int))
}

fn clip_path_region_op(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_clip_path_region_op(invocation)
        .map(DexExecutionResult::Int))
}

fn is_hardware_accelerated(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_is_hardware_accelerated(invocation)
        .map(DexExecutionResult::Int))
}

fn get_clip_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_get_clip_bounds(invocation)
        .map(DexExecutionResult::Int))
}

fn draw_line(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_line(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_circle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_circle(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_round_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_round_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_round_rect_rectf(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_round_rect_rectf(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_text(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Canvas.java#drawText
fn draw_text_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([canvas, text_arg, DexValue::Int(start), DexValue::Int(end), x, y, paint]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(full) = call.vm().string_text(text_arg) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let units: Vec<u16> = full.encode_utf16().collect();
    let s = (*start).max(0) as usize;
    let e = (*end).max(0) as usize;
    let slice = if s <= e && e <= units.len() {
        String::from_utf16_lossy(&units[s..e])
    } else {
        String::new()
    };
    let delegated = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![
            canvas.clone(),
            DexValue::String(std::rc::Rc::from(slice)),
            x.clone(),
            y.clone(),
            paint.clone(),
        ],
    };
    Ok(call
        .vm()
        .canvas_draw_text(&delegated)
        .map(|()| DexExecutionResult::Void))
}

fn draw_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_path(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_bitmap_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_bitmap_rect(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_bitmap_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_bitmap_at(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn draw_render_node(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_draw_render_node(invocation)
        .map(|()| DexExecutionResult::Void))
}
