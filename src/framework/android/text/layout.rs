use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base Layout.java#Layout, Alignment, DIR_LEFT_TO_RIGHT, isRtlCharAt, getLineCount, getDesiredWidth, getHeight, getLineStart, getLineEnd, getLineTop, getLineForOffset, getLineForVertical, getLineAscent, getLineDescent, getLineBaseline, getLineBottom, getLineLeft, getPrimaryHorizontal, getOffsetForHorizontal, getEllipsisCount, getEllipsisStart, getTopPadding, getBottomPadding, getText, draw, getPaint
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/text/Layout;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getLineCount",
                proto: "()I",
                handler: get_line_count,
            },
            MethodSpec {
                name: "getParagraphDirection",
                proto: "(I)I",
                handler: get_paragraph_direction,
            },
            MethodSpec {
                name: "isRtlCharAt",
                proto: "(I)Z",
                handler: is_rtl_char_at,
            },
            MethodSpec {
                name: "getDesiredWidth",
                proto: "(Ljava/lang/CharSequence;IILandroid/text/TextPaint;)F",
                handler: get_desired_width,
            },
            MethodSpec {
                name: "getHeight",
                proto: "()I",
                handler: get_height,
            },
            MethodSpec {
                name: "getLineStart",
                proto: "(I)I",
                handler: get_line_start,
            },
            MethodSpec {
                name: "getLineEnd",
                proto: "(I)I",
                handler: get_line_end,
            },
            MethodSpec {
                name: "getLineTop",
                proto: "(I)I",
                handler: get_line_top,
            },
            MethodSpec {
                name: "getLineForOffset",
                proto: "(I)I",
                handler: get_line_for_offset,
            },
            MethodSpec {
                name: "getLineForVertical",
                proto: "(I)I",
                handler: get_line_for_vertical,
            },
            MethodSpec {
                name: "getLineAscent",
                proto: "(I)I",
                handler: get_line_ascent,
            },
            MethodSpec {
                name: "getLineDescent",
                proto: "(I)I",
                handler: get_line_descent,
            },
            MethodSpec {
                name: "getLineBaseline",
                proto: "(I)I",
                handler: get_line_baseline,
            },
            MethodSpec {
                name: "getLineBottom",
                proto: "(I)I",
                handler: get_line_bottom,
            },
            // cite: frameworks-base Layout.java#getSelectionPath
            MethodSpec {
                name: "getSelectionPath",
                proto: "(IILandroid/graphics/Path;)V",
                handler: get_selection_path,
            },
            MethodSpec {
                name: "getLineLeft",
                proto: "(I)F",
                handler: get_line_left,
            },
            MethodSpec {
                name: "getPrimaryHorizontal",
                proto: "(I)F",
                handler: get_primary_horizontal,
            },
            MethodSpec {
                name: "getOffsetForHorizontal",
                proto: "(IF)I",
                handler: get_offset_for_horizontal,
            },
            MethodSpec {
                name: "getEllipsisCount",
                proto: "(I)I",
                handler: get_ellipsis_count,
            },
            MethodSpec {
                name: "getEllipsisStart",
                proto: "(I)I",
                handler: get_ellipsis_start,
            },
            MethodSpec {
                name: "getTopPadding",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getBottomPadding",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getText",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_text,
            },
            MethodSpec {
                name: "draw",
                proto: "(Landroid/graphics/Canvas;)V",
                handler: draw,
            },
            MethodSpec {
                name: "getPaint",
                proto: "()Landroid/text/TextPaint;",
                handler: get_paint,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/Layout$Alignment;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &["ALIGN_NORMAL", "ALIGN_OPPOSITE", "ALIGN_CENTER"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "values",
            proto: "()[Landroid/text/Layout$Alignment;",
            handler: alignment_values,
        }],
    },
];

fn alignment_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().layout_alignment_values(),
    )))
}

fn get_line_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_count(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base Layout.java#DIR_LEFT_TO_RIGHT
fn get_paragraph_direction(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base Layout.java#isRtlCharAt
fn is_rtl_char_at(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn return_zero(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn get_desired_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([text, DexValue::Int(start), DexValue::Int(end), _]) = call.args() else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    let margins = export!(call
        .vm()
        .paragraph_leading_margins(text, *start, *end, depth));
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_desired_width(invocation, &margins)
        .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
}

fn get_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_height(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_start(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_end(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_top(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_top(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_for_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_for_offset(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_for_vertical(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_for_vertical(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_ascent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_metric(invocation, "ascent")
        .map(DexExecutionResult::Int))
}

fn get_line_descent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_metric(invocation, "descent")
        .map(DexExecutionResult::Int))
}

fn get_line_baseline(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_baseline(invocation)
        .map(DexExecutionResult::Int))
}

fn get_line_bottom(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_bottom(invocation)
        .map(DexExecutionResult::Int))
}

fn get_selection_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([layout, DexValue::Int(start), DexValue::Int(end), path]) = call.args() else {
        return Ok(None);
    };
    let (start, end) = (*start.min(end), *start.max(end));
    let Some(rectangles) = call.vm().text_layout_selection(layout, start, end) else {
        return Ok(None);
    };
    call.vm().path_set_rectangles(path, rectangles);
    Ok(Some(DexExecutionResult::Void))
}

fn get_line_left(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_line_left(invocation)
        .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
}

fn get_primary_horizontal(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_primary_horizontal(invocation)
        .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
}

fn get_offset_for_horizontal(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_offset_for_horizontal(invocation)
        .map(DexExecutionResult::Int))
}

fn get_ellipsis_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_ellipsis_count(invocation)
        .map(DexExecutionResult::Int))
}

fn get_ellipsis_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_ellipsis_start(invocation)
        .map(DexExecutionResult::Int))
}

fn get_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_text(invocation)
        .map(DexExecutionResult::Value))
}

fn draw(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some([layout, canvas]) = call.args() {
        let depth = call.depth() + 1;
        export!(call
            .vm()
            .text_layout_draw_leading_margins(layout, canvas, depth));
    }
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_draw(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_paint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_get_paint(invocation)
        .map(DexExecutionResult::Value))
}
