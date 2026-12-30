use std::ops::Range;

use skia_safe::Matrix;
use skia_safe::QuickReject;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::app::impls::VERSION_CODES_P;
use crate::framework::android::graphics::bitmap::{bitmap_has_alpha, ensure_bitmap_pixels};
use crate::framework::android::graphics::color_filter::blend_mode_of_porter_duff;
use crate::framework::android::graphics::matrix::{matrix_of, store_matrix};
use crate::framework::android::util::display_metrics::BOOTSTRAP_DISPLAY_DENSITY_DPI;
use crate::framework::android::view::impls::helpers::{canvas_bitmap_field, canvas_float_argument};
use crate::framework::state::{CanvasDrawOp, PathOp};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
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
                handler: clip_rect,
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
            // cite: frameworks-base Canvas.java#scale
            MethodSpec {
                name: "scale",
                proto: "(FFFF)V",
                handler: scale_about,
            },
            // cite: frameworks-base Canvas.java#rotate
            MethodSpec {
                name: "rotate",
                proto: "(FFF)V",
                handler: rotate_about,
            },
            // cite: frameworks-base Canvas.java#skew
            MethodSpec {
                name: "skew",
                proto: "(FF)V",
                handler: skew,
            },
            // cite: frameworks-base Canvas.java#setMatrix
            MethodSpec {
                name: "setMatrix",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: set_matrix,
            },
            // cite: frameworks-base Canvas.java#getMatrix
            MethodSpec {
                name: "getMatrix",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: get_matrix,
            },
            // cite: frameworks-base Canvas.java#saveLayer
            MethodSpec {
                name: "saveLayer",
                proto: "(FFFFLandroid/graphics/Paint;I)I",
                handler: save_layer,
            },
            // cite: frameworks-base Canvas.java#saveLayer
            MethodSpec {
                name: "saveLayer",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Paint;)I",
                handler: save_layer,
            },
            // cite: frameworks-base Canvas.java#saveLayer
            MethodSpec {
                name: "saveLayer",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Paint;I)I",
                handler: save_layer,
            },
            // cite: frameworks-base Canvas.java#saveLayerAlpha
            MethodSpec {
                name: "saveLayerAlpha",
                proto: "(FFFFI)I",
                handler: save_layer_alpha,
            },
            // cite: frameworks-base Canvas.java#saveLayerAlpha
            MethodSpec {
                name: "saveLayerAlpha",
                proto: "(FFFFII)I",
                handler: save_layer_alpha,
            },
            // cite: frameworks-base Canvas.java#saveLayerAlpha
            MethodSpec {
                name: "saveLayerAlpha",
                proto: "(Landroid/graphics/RectF;I)I",
                handler: save_layer_alpha,
            },
            // cite: frameworks-base Canvas.java#saveLayerAlpha
            MethodSpec {
                name: "saveLayerAlpha",
                proto: "(Landroid/graphics/RectF;II)I",
                handler: save_layer_alpha,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(IIII)Z",
                handler: clip_rect,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: clip_rect,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(Landroid/graphics/Rect;Landroid/graphics/Region$Op;)Z",
                handler: clip_rect,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(Landroid/graphics/RectF;)Z",
                handler: clip_rect,
            },
            // cite: frameworks-base Canvas.java#clipRect
            MethodSpec {
                name: "clipRect",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Region$Op;)Z",
                handler: clip_rect,
            },
            // cite: frameworks-base Canvas.java#clipOutRect
            MethodSpec {
                name: "clipOutRect",
                proto: "(FFFF)Z",
                handler: clip_out_rect,
            },
            // cite: frameworks-base Canvas.java#clipOutRect
            MethodSpec {
                name: "clipOutRect",
                proto: "(IIII)Z",
                handler: clip_out_rect,
            },
            // cite: frameworks-base Canvas.java#clipOutRect
            MethodSpec {
                name: "clipOutRect",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: clip_out_rect,
            },
            // cite: frameworks-base Canvas.java#clipOutRect
            MethodSpec {
                name: "clipOutRect",
                proto: "(Landroid/graphics/RectF;)Z",
                handler: clip_out_rect,
            },
            // cite: frameworks-base Canvas.java#clipOutPath
            MethodSpec {
                name: "clipOutPath",
                proto: "(Landroid/graphics/Path;)Z",
                handler: clip_out_path,
            },
            // cite: frameworks-base Canvas.java#quickReject
            MethodSpec {
                name: "quickReject",
                proto: "(FFFF)Z",
                handler: quick_reject,
            },
            // cite: frameworks-base Canvas.java#quickReject
            MethodSpec {
                name: "quickReject",
                proto: "(FFFFLandroid/graphics/Canvas$EdgeType;)Z",
                handler: quick_reject,
            },
            // cite: frameworks-base Canvas.java#quickReject
            MethodSpec {
                name: "quickReject",
                proto: "(Landroid/graphics/RectF;)Z",
                handler: quick_reject,
            },
            // cite: frameworks-base Canvas.java#quickReject
            MethodSpec {
                name: "quickReject",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Canvas$EdgeType;)Z",
                handler: quick_reject,
            },
            // cite: frameworks-base Canvas.java#quickReject
            MethodSpec {
                name: "quickReject",
                proto: "(Landroid/graphics/Path;)Z",
                handler: quick_reject_path,
            },
            // cite: frameworks-base Canvas.java#quickReject
            MethodSpec {
                name: "quickReject",
                proto: "(Landroid/graphics/Path;Landroid/graphics/Canvas$EdgeType;)Z",
                handler: quick_reject_path,
            },
            // cite: frameworks-base Canvas.java#isOpaque
            MethodSpec {
                name: "isOpaque",
                proto: "()Z",
                handler: is_opaque,
            },
            // cite: frameworks-base Canvas.java#getDensity
            MethodSpec {
                name: "getDensity",
                proto: "()I",
                handler: get_density,
            },
            // cite: frameworks-base Canvas.java#setDensity
            MethodSpec {
                name: "setDensity",
                proto: "(I)V",
                handler: set_density,
            },
            // cite: frameworks-base Canvas.java#getMaximumBitmapWidth
            MethodSpec {
                name: "getMaximumBitmapWidth",
                proto: "()I",
                handler: get_maximum_bitmap_size,
            },
            // cite: frameworks-base Canvas.java#getMaximumBitmapHeight
            MethodSpec {
                name: "getMaximumBitmapHeight",
                proto: "()I",
                handler: get_maximum_bitmap_size,
            },
            // cite: frameworks-base Canvas.java#setBitmap
            MethodSpec {
                name: "setBitmap",
                proto: "(Landroid/graphics/Bitmap;)V",
                handler: set_bitmap,
            },
            // cite: frameworks-base Canvas.java#getDrawFilter
            MethodSpec {
                name: "getDrawFilter",
                proto: "()Landroid/graphics/DrawFilter;",
                handler: get_draw_filter,
            },
            // cite: frameworks-base Canvas.java#setDrawFilter
            MethodSpec {
                name: "setDrawFilter",
                proto: "(Landroid/graphics/DrawFilter;)V",
                handler: set_draw_filter,
            },
            // cite: frameworks-base BaseCanvas.java#drawARGB
            MethodSpec {
                name: "drawARGB",
                proto: "(IIII)V",
                handler: draw_argb,
            },
            // cite: frameworks-base BaseCanvas.java#drawRGB
            MethodSpec {
                name: "drawRGB",
                proto: "(III)V",
                handler: draw_argb,
            },
            // cite: frameworks-base BaseCanvas.java#drawColor
            MethodSpec {
                name: "drawColor",
                proto: "(I)V",
                handler: draw_color,
            },
            // cite: frameworks-base BaseCanvas.java#drawColor
            MethodSpec {
                name: "drawColor",
                proto: "(ILandroid/graphics/BlendMode;)V",
                handler: draw_color,
            },
            // cite: frameworks-base BaseCanvas.java#drawColor
            MethodSpec {
                name: "drawColor",
                proto: "(ILandroid/graphics/PorterDuff$Mode;)V",
                handler: draw_color,
            },
            // cite: frameworks-base BaseCanvas.java#drawColor
            MethodSpec {
                name: "drawColor",
                proto: "(J)V",
                handler: draw_color,
            },
            // cite: frameworks-base BaseCanvas.java#drawColor
            MethodSpec {
                name: "drawColor",
                proto: "(JLandroid/graphics/BlendMode;)V",
                handler: draw_color,
            },
            // cite: frameworks-base BaseCanvas.java#drawPaint
            MethodSpec {
                name: "drawPaint",
                proto: "(Landroid/graphics/Paint;)V",
                handler: draw_paint,
            },
            // cite: frameworks-base BaseCanvas.java#drawArc
            MethodSpec {
                name: "drawArc",
                proto: "(FFFFFFZLandroid/graphics/Paint;)V",
                handler: draw_arc,
            },
            // cite: frameworks-base BaseCanvas.java#drawArc
            MethodSpec {
                name: "drawArc",
                proto: "(Landroid/graphics/RectF;FFZLandroid/graphics/Paint;)V",
                handler: draw_arc,
            },
            // cite: frameworks-base BaseCanvas.java#drawOval
            MethodSpec {
                name: "drawOval",
                proto: "(FFFFLandroid/graphics/Paint;)V",
                handler: draw_oval,
            },
            // cite: frameworks-base BaseCanvas.java#drawOval
            MethodSpec {
                name: "drawOval",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Paint;)V",
                handler: draw_oval,
            },
            // cite: frameworks-base BaseCanvas.java#drawLines
            MethodSpec {
                name: "drawLines",
                proto: "([FIILandroid/graphics/Paint;)V",
                handler: draw_lines,
            },
            // cite: frameworks-base BaseCanvas.java#drawLines
            MethodSpec {
                name: "drawLines",
                proto: "([FLandroid/graphics/Paint;)V",
                handler: draw_lines,
            },
            // cite: frameworks-base BaseCanvas.java#drawPoint
            MethodSpec {
                name: "drawPoint",
                proto: "(FFLandroid/graphics/Paint;)V",
                handler: draw_point,
            },
            // cite: frameworks-base BaseCanvas.java#drawPoints
            MethodSpec {
                name: "drawPoints",
                proto: "([FIILandroid/graphics/Paint;)V",
                handler: draw_points,
            },
            // cite: frameworks-base BaseCanvas.java#drawPoints
            MethodSpec {
                name: "drawPoints",
                proto: "([FLandroid/graphics/Paint;)V",
                handler: draw_points,
            },
            // cite: frameworks-base BaseCanvas.java#drawRect
            MethodSpec {
                name: "drawRect",
                proto: "(Landroid/graphics/Rect;Landroid/graphics/Paint;)V",
                handler: draw_rect,
            },
            // cite: frameworks-base BaseCanvas.java#drawRect
            MethodSpec {
                name: "drawRect",
                proto: "(Landroid/graphics/RectF;Landroid/graphics/Paint;)V",
                handler: draw_rect,
            },
            // cite: frameworks-base BaseCanvas.java#drawDoubleRoundRect
            MethodSpec {
                name: "drawDoubleRoundRect",
                proto: "(Landroid/graphics/RectF;FFLandroid/graphics/RectF;FFLandroid/graphics/Paint;)V",
                handler: draw_double_round_rect,
            },
            // cite: frameworks-base BaseCanvas.java#drawDoubleRoundRect
            MethodSpec {
                name: "drawDoubleRoundRect",
                proto: "(Landroid/graphics/RectF;[FLandroid/graphics/RectF;[FLandroid/graphics/Paint;)V",
                handler: draw_double_round_rect,
            },
            // cite: frameworks-base BaseCanvas.java#drawText
            MethodSpec {
                name: "drawText",
                proto: "(Ljava/lang/CharSequence;IIFFLandroid/graphics/Paint;)V",
                handler: draw_text_range,
            },
            // cite: frameworks-base BaseCanvas.java#drawText
            MethodSpec {
                name: "drawText",
                proto: "([CIIFFLandroid/graphics/Paint;)V",
                handler: draw_text_range,
            },
            // cite: frameworks-base BaseCanvas.java#drawTextRun
            MethodSpec {
                name: "drawTextRun",
                proto: "(Ljava/lang/CharSequence;IIIIFFZLandroid/graphics/Paint;)V",
                handler: draw_text_run,
            },
            // cite: frameworks-base BaseCanvas.java#drawTextRun
            MethodSpec {
                name: "drawTextRun",
                proto: "([CIIIIFFZLandroid/graphics/Paint;)V",
                handler: draw_text_run,
            },
            // cite: frameworks-base BaseCanvas.java#drawPosText
            MethodSpec {
                name: "drawPosText",
                proto: "(Ljava/lang/String;[FLandroid/graphics/Paint;)V",
                handler: draw_pos_text,
            },
            // cite: frameworks-base BaseCanvas.java#drawPosText
            MethodSpec {
                name: "drawPosText",
                proto: "([CII[FLandroid/graphics/Paint;)V",
                handler: draw_pos_text,
            },
            // cite: frameworks-base BaseCanvas.java#drawBitmap
            MethodSpec {
                name: "drawBitmap",
                proto: "(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/RectF;Landroid/graphics/Paint;)V",
                handler: draw_bitmap_rect,
            },
            // cite: frameworks-base BaseCanvas.java#drawBitmap
            MethodSpec {
                name: "drawBitmap",
                proto: "(Landroid/graphics/Bitmap;Landroid/graphics/Matrix;Landroid/graphics/Paint;)V",
                handler: draw_bitmap_matrix,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Canvas$EdgeType;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["BW", "AA"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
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

// the previous canvas's drawing reaches the pixels only while that canvas still owns the bitmap
fn paint_previous_canvas(call: &FrameworkCall<'_>, bitmap: &DexValue) {
    let key = call.value_identity_key(bitmap);
    let has_owner = call.graphics().bitmap_canvas_owners.contains_key(&key);
    if has_owner {
        ensure_bitmap_pixels(call, bitmap);
    }
}

fn init_with_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(invocation), Some([_, bitmap])) = (call.invocation(), call.args()) else {
        return Ok(None);
    };
    paint_previous_canvas(call, bitmap);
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
    Ok(call.arg(0).map(|canvas| {
        DexExecutionResult::Int(i32::from(call.vm().canvas_is_hardware_accelerated(canvas)))
    }))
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

fn throw(call: &FrameworkCall<'_>, class_descriptor: &str) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Throw(
        call.alloc_object(class_descriptor),
    )))
}

fn record(call: &FrameworkCall<'_>, op: CanvasDrawOp) -> Option<DexExecutionResult> {
    call.vm().record_canvas_draw_op(call.arg(0)?, op);
    Some(DexExecutionResult::Void)
}

fn paint_argument(call: &FrameworkCall<'_>, index: usize) -> Option<DexValue> {
    let paint = call.arg(index)?;
    call.value_is_object_like(paint).then(|| paint.clone())
}

fn float_arguments<const N: usize>(call: &FrameworkCall<'_>, from: usize) -> Option<[f32; N]> {
    let mut values = [0.0; N];
    for (offset, value) in values.iter_mut().enumerate() {
        *value = canvas_float_argument(call.arg(from + offset)?)?;
    }
    Some(values)
}

fn edges(call: &FrameworkCall<'_>) -> Option<([f32; 4], usize)> {
    match call.method().proto.parameters.first()?.as_str() {
        "F" => Some((float_arguments(call, 1)?, 5)),
        "I" => {
            let mut values = [0.0; 4];
            for (offset, value) in values.iter_mut().enumerate() {
                let DexValue::Int(edge) = call.arg(1 + offset)? else {
                    return None;
                };
                *value = *edge as f32;
            }
            Some((values, 5))
        }
        _ => {
            let rect = call.arg(1)?;
            if !call.value_is_object_like(rect) {
                return None;
            }
            Some((call.vm().rect_edges(rect)?, 2))
        }
    }
}

fn float_array(call: &FrameworkCall<'_>, index: usize) -> Option<Vec<f32>> {
    call.vm()
        .array_to_vec(call.arg(index)?)?
        .iter()
        .map(canvas_float_argument)
        .collect()
}

fn canvas_state<R>(
    call: &FrameworkCall<'_>,
    read: impl FnOnce(&skia_safe::Canvas) -> R,
) -> Option<R> {
    let canvas = call.arg(0)?;
    let size = call.vm().canvas_clip_size(canvas);
    call.vm().canvas_state(canvas, size, read)
}

fn scale_about(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([sx, sy, px, py]) = float_arguments(call, 1) else {
        return Ok(None);
    };
    Ok(around(call, px, py, CanvasDrawOp::Scale { sx, sy }))
}

fn rotate_about(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([degrees, px, py]) = float_arguments(call, 1) else {
        return Ok(None);
    };
    Ok(around(call, px, py, CanvasDrawOp::Rotate { degrees }))
}

fn around(
    call: &FrameworkCall<'_>,
    px: f32,
    py: f32,
    op: CanvasDrawOp,
) -> Option<DexExecutionResult> {
    record(call, CanvasDrawOp::Translate { dx: px, dy: py })?;
    record(call, op)?;
    record(call, CanvasDrawOp::Translate { dx: -px, dy: -py })
}

fn skew(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([sx, sy]) = float_arguments(call, 1) else {
        return Ok(None);
    };
    let values = [1.0, sx, 0.0, sy, 1.0, 0.0, 0.0, 0.0, 1.0];
    Ok(record(call, CanvasDrawOp::ConcatMatrix { values }))
}

fn set_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(target) = call.arg(1) else {
        return Ok(None);
    };
    let target = if call.value_is_object_like(target) {
        matrix_of(call, target)
    } else {
        Matrix::new_identity()
    };
    let Some(undo_current) =
        canvas_state(call, |canvas| canvas.local_to_device_as_3x3().invert()).flatten()
    else {
        return Ok(None);
    };
    let mut values = [0.0; 9];
    Matrix::concat(&undo_current, &target).get_9(&mut values);
    Ok(record(call, CanvasDrawOp::ConcatMatrix { values }))
}

fn get_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(target) = call.arg(1).filter(|value| call.value_is_object_like(value)) else {
        return Ok(None);
    };
    let Some(matrix) = canvas_state(call, |canvas| canvas.local_to_device_as_3x3()) else {
        return Ok(None);
    };
    store_matrix(call, target, &matrix);
    Ok(Some(DexExecutionResult::Void))
}

fn layer_bounds(call: &FrameworkCall<'_>) -> Option<(Option<[f32; 4]>, usize)> {
    let whole_clip = call.method().proto.parameters.first()?.starts_with('L')
        && !call.value_is_object_like(call.arg(1)?);
    if whole_clip {
        return Some((None, 2));
    }
    let (bounds, next) = edges(call)?;
    Some((Some(bounds), next))
}

// cite: frameworks-base Canvas.java#checkValidSaveFlags, ALL_SAVE_FLAG
fn has_invalid_save_flags(call: &FrameworkCall<'_>, index: usize) -> bool {
    matches!(call.arg(index), Some(DexValue::Int(flags)) if *flags != 0x1f)
        && call.vm().target_sdk_version() >= VERSION_CODES_P
}

fn save_layer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((bounds, next)) = layer_bounds(call) else {
        return Ok(None);
    };
    if has_invalid_save_flags(call, next + 1) {
        return throw(call, "Ljava/lang/IllegalArgumentException;");
    }
    let (Some(canvas), Some(paint)) = (call.arg(0), call.arg(next)) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .canvas_save_layer(canvas, bounds, paint.clone())
        .map(DexExecutionResult::Int))
}

fn save_layer_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((bounds, next)) = layer_bounds(call) else {
        return Ok(None);
    };
    if has_invalid_save_flags(call, next + 1) {
        return throw(call, "Ljava/lang/IllegalArgumentException;");
    }
    let (Some(canvas), Some(DexValue::Int(alpha))) = (call.arg(0), call.arg(next)) else {
        return Ok(None);
    };
    let color = (*alpha).clamp(0, 255) << 24;
    Ok(call
        .vm()
        .paint_with_color(color, DexValue::Null)
        .and_then(|paint| call.vm().canvas_save_layer(canvas, bounds, paint))
        .map(DexExecutionResult::Int))
}

fn region_op(name: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/Region$Op;.{name}"
    )))
}

fn clip_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(([left, top, right, bottom], next)) = edges(call) else {
        return Ok(None);
    };
    let op = match call.arg(next) {
        Some(op) if call.value_is_object_like(op) => op.clone(),
        Some(_) => return Ok(None),
        None => region_op("INTERSECT"),
    };
    let clip = CanvasDrawOp::ClipRect {
        left,
        top,
        right,
        bottom,
        op,
    };
    Ok(
        record(call, clip)
            .map(|_| DexExecutionResult::Int(i32::from(right > left && bottom > top))),
    )
}

fn clip_out_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(([left, top, right, bottom], _)) = edges(call) else {
        return Ok(None);
    };
    let clip = CanvasDrawOp::ClipRect {
        left,
        top,
        right,
        bottom,
        op: region_op("DIFFERENCE"),
    };
    Ok(clip_out(call, clip))
}

fn clip_out_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(path) = call.arg(1).filter(|value| call.value_is_object_like(value)) else {
        return Ok(None);
    };
    let clip = CanvasDrawOp::ClipPath {
        ops: call.vm().current_path_ops(path),
        op: region_op("DIFFERENCE"),
    };
    Ok(clip_out(call, clip))
}

fn clip_out(call: &FrameworkCall<'_>, clip: CanvasDrawOp) -> Option<DexExecutionResult> {
    record(call, clip)?;
    let is_empty = canvas_state(call, |canvas| canvas.is_clip_empty())?;
    Some(DexExecutionResult::Int(i32::from(!is_empty)))
}

fn quick_reject(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(([left, top, right, bottom], _)) = edges(call) else {
        return Ok(None);
    };
    let rect = skia_safe::Rect::new(left, top, right, bottom);
    Ok(canvas_state(call, |canvas| canvas.quick_reject(&rect))
        .map(|rejected| DexExecutionResult::Int(i32::from(rejected))))
}

fn quick_reject_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(path) = call.arg(1).filter(|value| call.value_is_object_like(value)) else {
        return Ok(None);
    };
    let path = crate::skia_renderer::runtime_canvas_path(&call.vm().current_path_ops(path));
    Ok(canvas_state(call, |canvas| canvas.quick_reject(&path))
        .map(|rejected| DexExecutionResult::Int(i32::from(rejected))))
}

fn is_opaque(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(canvas) = call.arg(0) else {
        return Ok(None);
    };
    let opaque = call
        .read_field(canvas, &canvas_bitmap_field())
        .is_some_and(|bitmap| !bitmap_has_alpha(call, &bitmap));
    Ok(Some(DexExecutionResult::Int(i32::from(opaque))))
}

fn density_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mDensity".to_owned(),
    }
}

// cite: frameworks-base Bitmap.java#DENSITY_NONE, getDefaultDensity
fn get_density(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(canvas) = call.arg(0) else {
        return Ok(None);
    };
    let density = match call.read_field(canvas, &density_field()) {
        Some(DexValue::Int(density)) => density,
        _ if call.read_field(canvas, &canvas_bitmap_field()).is_some() => {
            BOOTSTRAP_DISPLAY_DENSITY_DPI
        }
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(density)))
}

// cite: frameworks-base Bitmap.java#DENSITY_NONE, getDefaultDensity
fn set_density(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([canvas, DexValue::Int(density @ (0 | BOOTSTRAP_DISPLAY_DENSITY_DPI))]) = call.args()
    else {
        return Ok(None);
    };
    call.write_field(canvas, &density_field(), DexValue::Int(*density));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Canvas.java#MAXMIMUM_BITMAP_SIZE
fn get_maximum_bitmap_size(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(32766)))
}

fn set_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(invocation), Some([canvas, bitmap])) = (call.invocation(), call.args()) else {
        return Ok(None);
    };
    if call.vm().canvas_is_hardware_accelerated(canvas) {
        return throw(call, "Ljava/lang/RuntimeException;");
    }
    let is_bound = call.read_field(canvas, &canvas_bitmap_field()).is_some();
    if !call.value_is_object_like(bitmap) {
        return Ok((!is_bound).then_some(DexExecutionResult::Void));
    }
    let has_drawn = call
        .graphics()
        .canvas_draw_ops
        .get_value(canvas)
        .is_some_and(|ops| !ops.is_empty());
    if is_bound || has_drawn {
        return Ok(None);
    }
    paint_previous_canvas(call, bitmap);
    Ok(call
        .vm()
        .canvas_init_with_bitmap(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_draw_filter(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn set_draw_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let clears = call
        .arg(1)
        .is_some_and(|filter| !call.value_is_object_like(filter));
    Ok(clears.then_some(DexExecutionResult::Void))
}

// cite: frameworks-base Color.java#argb, rgb
fn draw_argb(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let color = match call.args() {
        Some(
            [_, DexValue::Int(alpha), DexValue::Int(red), DexValue::Int(green), DexValue::Int(blue)],
        ) => (alpha << 24) | (red << 16) | (green << 8) | blue,
        Some([_, DexValue::Int(red), DexValue::Int(green), DexValue::Int(blue)]) => {
            (0xff << 24) | (red << 16) | (green << 8) | blue
        }
        _ => return Ok(None),
    };
    Ok(fill_with_color(call, color, DexValue::Null))
}

fn draw_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (color, mode) = match call.args() {
        Some([_, DexValue::Int(color), rest @ ..]) => (*color, rest.first()),
        Some([_, DexValue::Long(color), _, rest @ ..]) => {
            if *color as u64 & 0xffff_ffff != 0 {
                return Ok(None);
            }
            ((*color as u64 >> 32) as i32, rest.first())
        }
        _ => return Ok(None),
    };
    let mode = match mode {
        None => DexValue::Null,
        Some(mode) if call.value_is_object_like(mode) => blend_mode_of_porter_duff(mode),
        Some(_) => return throw(call, "Ljava/lang/NullPointerException;"),
    };
    Ok(fill_with_color(call, color, mode))
}

fn fill_with_color(
    call: &FrameworkCall<'_>,
    color: i32,
    blend_mode: DexValue,
) -> Option<DexExecutionResult> {
    let paint = call.vm().paint_with_color(color, blend_mode)?;
    record(call, CanvasDrawOp::FillClip { paint })
}

fn draw_paint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(paint_argument(call, 1).and_then(|paint| record(call, CanvasDrawOp::FillClip { paint })))
}

fn draw_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(([left, top, right, bottom], next)) = edges(call) else {
        return Ok(None);
    };
    Ok(paint_argument(call, next).and_then(|paint| {
        let rect = CanvasDrawOp::Rect {
            left,
            top,
            right,
            bottom,
            paint,
        };
        record(call, rect)
    }))
}

fn draw_oval(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((oval, next)) = edges(call) else {
        return Ok(None);
    };
    Ok(paint_argument(call, next).and_then(|paint| {
        let whole = CanvasDrawOp::Arc {
            oval,
            start_angle: 0.0,
            sweep_angle: 360.0,
            use_center: false,
            paint,
        };
        record(call, whole)
    }))
}

fn draw_arc(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((oval, next)) = edges(call) else {
        return Ok(None);
    };
    let (Some([start_angle, sweep_angle]), Some(DexValue::Int(use_center)), Some(paint)) = (
        float_arguments(call, next),
        call.arg(next + 2),
        paint_argument(call, next + 3),
    ) else {
        return Ok(None);
    };
    let arc = CanvasDrawOp::Arc {
        oval,
        start_angle,
        sweep_angle,
        use_center: *use_center != 0,
        paint,
    };
    Ok(record(call, arc))
}

fn coordinate_run(call: &FrameworkCall<'_>) -> Option<(Vec<f32>, DexValue)> {
    let coordinates = float_array(call, 1)?;
    if call.args()?.len() == 3 {
        return Some((coordinates, paint_argument(call, 2)?));
    }
    let (DexValue::Int(offset), DexValue::Int(count)) = (call.arg(2)?, call.arg(3)?) else {
        return None;
    };
    let range = text_range(*offset, offset.checked_add(*count)?, coordinates.len())?;
    Some((coordinates[range].to_vec(), paint_argument(call, 4)?))
}

fn draw_lines(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((coordinates, paint)) = coordinate_run(call) else {
        return Ok(None);
    };
    for line in coordinates.chunks_exact(4) {
        let line = CanvasDrawOp::Line {
            x1: line[0],
            y1: line[1],
            x2: line[2],
            y2: line[3],
            paint: paint.clone(),
        };
        record(call, line);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn draw_points(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((coordinates, paint)) = coordinate_run(call) else {
        return Ok(None);
    };
    let points = coordinates
        .chunks_exact(2)
        .map(|point| (point[0], point[1]))
        .collect();
    Ok(record(call, CanvasDrawOp::Points { points, paint }))
}

fn draw_point(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([x, y]), Some(paint)) = (float_arguments(call, 1), paint_argument(call, 3)) else {
        return Ok(None);
    };
    let point = CanvasDrawOp::Points {
        points: vec![(x, y)],
        paint,
    };
    Ok(record(call, point))
}

fn draw_double_round_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let one_radius_per_corner = call.method().proto.parameters[1] == "[F";
    let radii_slots = if one_radius_per_corner { 1 } else { 2 };
    let ring = |first: usize, clockwise: bool| {
        let rect = call.arg(first)?;
        if !call.value_is_object_like(rect) {
            return None;
        }
        let radii = if one_radius_per_corner {
            float_array(call, first + 1)?
        } else {
            float_arguments::<2>(call, first + 1)?.repeat(4)
        };
        let [left, top, right, bottom] = call.vm().rect_edges(rect)?;
        Some(PathOp::RoundRect {
            left,
            top,
            right,
            bottom,
            radii,
            clockwise,
        })
    };
    let inner_first = 2 + radii_slots;
    let (Some(outer), Some(inner), Some(paint)) = (
        ring(1, true),
        ring(inner_first, false),
        paint_argument(call, inner_first + 1 + radii_slots),
    ) else {
        return Ok(None);
    };
    let has_eight_radii =
        |op: &PathOp| matches!(op, PathOp::RoundRect { radii, .. } if radii.len() == 8);
    if !has_eight_radii(&outer) || !has_eight_radii(&inner) {
        return throw(call, "Ljava/lang/IllegalArgumentException;");
    }
    let ops = vec![outer, inner];
    Ok(record(call, CanvasDrawOp::Path { ops, paint }))
}

fn text_units(call: &FrameworkCall<'_>, text: &DexValue) -> Option<Vec<u16>> {
    if let Some(chars) = call.vm().array_to_vec(text) {
        return chars
            .iter()
            .map(|unit| match unit {
                DexValue::Int(unit) => u16::try_from(*unit).ok(),
                _ => None,
            })
            .collect();
    }
    Some(call.char_sequence_text(text)?.encode_utf16().collect())
}

fn text_range(start: i32, end: i32, length: usize) -> Option<Range<usize>> {
    let range = usize::try_from(start).ok()?..usize::try_from(end).ok()?;
    (range.start <= range.end && range.end <= length).then_some(range)
}

fn counts_characters(call: &FrameworkCall<'_>) -> bool {
    call.method().proto.parameters[0] == "[C"
}

fn record_text(
    call: &FrameworkCall<'_>,
    units: &[u16],
    [x, y]: [f32; 2],
    paint: DexValue,
) -> Option<DexExecutionResult> {
    let text = String::from_utf16_lossy(units);
    record(call, CanvasDrawOp::Text { text, x, y, paint })
}

fn draw_text_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, text, DexValue::Int(start), DexValue::Int(end), _, _, _]) = call.args() else {
        return Ok(None);
    };
    let (Some(units), Some(position), Some(paint)) = (
        text_units(call, text),
        float_arguments(call, 4),
        paint_argument(call, 6),
    ) else {
        return Ok(None);
    };
    let end = if counts_characters(call) {
        start.saturating_add(*end)
    } else {
        *end
    };
    let Some(range) = text_range(*start, end, units.len()) else {
        return throw(call, "Ljava/lang/IndexOutOfBoundsException;");
    };
    Ok(record_text(call, &units[range], position, paint))
}

fn draw_text_run(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [_, text, DexValue::Int(start), DexValue::Int(end), DexValue::Int(context_start), DexValue::Int(context_end), _, _, DexValue::Int(is_rtl), paint],
    ) = call.args()
    else {
        return Ok(None);
    };
    if !call.value_is_object_like(text) && !matches!(text, DexValue::String(_))
        || !call.value_is_object_like(paint)
    {
        return throw(call, "Ljava/lang/NullPointerException;");
    }
    let (Some(units), Some(position)) = (text_units(call, text), float_arguments(call, 6)) else {
        return Ok(None);
    };
    let (end, context_end) = if counts_characters(call) {
        (
            start.saturating_add(*end),
            context_start.saturating_add(*context_end),
        )
    } else {
        (*end, *context_end)
    };
    let context = text_range(*context_start, context_end, units.len());
    let run = text_range(*start, end, units.len());
    let (Some(context), Some(run)) = (context, run) else {
        return throw(call, "Ljava/lang/IndexOutOfBoundsException;");
    };
    if run.start < context.start || run.end > context.end {
        return throw(call, "Ljava/lang/IndexOutOfBoundsException;");
    }
    if *is_rtl != 0 {
        return Ok(None);
    }
    Ok(record_text(call, &units[run], position, paint.clone()))
}

fn draw_pos_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(units) = call.arg(1).and_then(|text| text_units(call, text)) else {
        return Ok(None);
    };
    let (start, count, positions_index) = if counts_characters(call) {
        let (Some(DexValue::Int(index)), Some(DexValue::Int(count))) = (call.arg(2), call.arg(3))
        else {
            return Ok(None);
        };
        (*index, *count, 4)
    } else {
        (0, units.len() as i32, 2)
    };
    let (Some(positions), Some(paint)) = (
        float_array(call, positions_index),
        paint_argument(call, positions_index + 1),
    ) else {
        return Ok(None);
    };
    let range = text_range(start, start.saturating_add(count), units.len());
    let Some(range) = range.filter(|range| range.len() * 2 <= positions.len()) else {
        return throw(call, "Ljava/lang/IndexOutOfBoundsException;");
    };
    for (unit, position) in units[range].chunks(1).zip(positions.chunks_exact(2)) {
        record_text(call, unit, [position[0], position[1]], paint.clone());
    }
    Ok(Some(DexExecutionResult::Void))
}

fn draw_bitmap_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, bitmap, matrix, _]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(bitmap) || !call.value_is_object_like(matrix) {
        return Ok(None);
    }
    let width = call.vm().bitmap_int_value(bitmap, "width") as f32;
    let height = call.vm().bitmap_int_value(bitmap, "height") as f32;
    let steps = [
        CanvasDrawOp::Save,
        CanvasDrawOp::ConcatMatrix {
            values: call.vm().matrix_values(matrix),
        },
        CanvasDrawOp::Bitmap {
            bitmap: bitmap.clone(),
            source: None,
            destination: [0.0, 0.0, width, height],
            paint: paint_argument(call, 3).unwrap_or(DexValue::Null),
        },
        CanvasDrawOp::Restore,
    ];
    for step in steps {
        record(call, step);
    }
    Ok(Some(DexExecutionResult::Void))
}
