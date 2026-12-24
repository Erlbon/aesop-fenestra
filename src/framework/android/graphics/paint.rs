use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ENUM, ACC_FINAL,
    ACC_PUBLIC,
};

// cite: frameworks-base Paint.java#Paint, Style, Cap, Join, Align, FontMetrics, FontMetricsInt
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Paint.java#Paint
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_default,
            },
            // cite: frameworks-base Paint.java#Paint
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init_with_flags,
            },
            // cite: frameworks-base Paint.java#Paint
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/Paint;)V",
                handler: init_from_paint,
            },
            // cite: frameworks-base Paint.java#getTextBounds
            MethodSpec {
                name: "getTextBounds",
                proto: "(Ljava/lang/String;IILandroid/graphics/Rect;)V",
                handler: get_text_bounds,
            },
            // cite: frameworks-base Paint.java#getTextBounds
            MethodSpec {
                name: "getTextBounds",
                proto: "(Ljava/lang/CharSequence;IILandroid/graphics/Rect;)V",
                handler: get_text_bounds,
            },
            // cite: frameworks-base Paint.java#getFlags
            MethodSpec {
                name: "getFlags",
                proto: "()I",
                handler: get_flags,
            },
            // cite: frameworks-base Paint.java#getColor
            MethodSpec {
                name: "getColor",
                proto: "()I",
                handler: get_color,
            },
            // cite: frameworks-base Paint.java#getColorLong
            MethodSpec {
                name: "getColorLong",
                proto: "()J",
                handler: get_color_long,
            },
            // cite: frameworks-base Paint.java#getAlpha
            MethodSpec {
                name: "getAlpha",
                proto: "()I",
                handler: get_alpha,
            },
            // cite: frameworks-base Paint.java#isFilterBitmap
            MethodSpec {
                name: "isFilterBitmap",
                proto: "()Z",
                handler: is_filter_bitmap,
            },
            // cite: frameworks-base Paint.java#getTextSize
            MethodSpec {
                name: "getTextSize",
                proto: "()F",
                handler: get_text_size,
            },
            // cite: frameworks-base Paint.java#getTextScaleX
            MethodSpec {
                name: "getTextScaleX",
                proto: "()F",
                handler: get_text_scale_x,
            },
            // cite: frameworks-base Paint.java#getLetterSpacing
            MethodSpec {
                name: "getLetterSpacing",
                proto: "()F",
                handler: get_letter_spacing,
            },
            // cite: frameworks-base Paint.java#getTextLocale
            MethodSpec {
                name: "getTextLocale",
                proto: "()Ljava/util/Locale;",
                handler: get_text_locale,
            },
            // cite: frameworks-base Paint.java#getStrokeWidth
            MethodSpec {
                name: "getStrokeWidth",
                proto: "()F",
                handler: get_stroke_width,
            },
            // cite: frameworks-base Paint.java#getStrokeMiter
            MethodSpec {
                name: "getStrokeMiter",
                proto: "()F",
                handler: get_stroke_miter,
            },
            // cite: frameworks-base Paint.java#getStrokeCap
            MethodSpec {
                name: "getStrokeCap",
                proto: "()Landroid/graphics/Paint$Cap;",
                handler: get_stroke_cap,
            },
            // cite: frameworks-base Paint.java#getStrokeJoin
            MethodSpec {
                name: "getStrokeJoin",
                proto: "()Landroid/graphics/Paint$Join;",
                handler: get_stroke_join,
            },
            // cite: frameworks-base Paint.java#setFlags
            MethodSpec {
                name: "setFlags",
                proto: "(I)V",
                handler: set_flags,
            },
            // cite: frameworks-base Paint.java#setHinting
            MethodSpec {
                name: "setHinting",
                proto: "(I)V",
                handler: set_hinting,
            },
            // cite: frameworks-base Paint.java#setColor
            MethodSpec {
                name: "setColor",
                proto: "(I)V",
                handler: set_color,
            },
            // cite: frameworks-base Paint.java#setARGB
            MethodSpec {
                name: "setARGB",
                proto: "(IIII)V",
                handler: set_argb,
            },
            // cite: frameworks-base Paint.java#setColor
            MethodSpec {
                name: "setColor",
                proto: "(J)V",
                handler: set_color_long,
            },
            // cite: frameworks-base Paint.java#setAlpha
            MethodSpec {
                name: "setAlpha",
                proto: "(I)V",
                handler: set_alpha,
            },
            // cite: frameworks-base Paint.java#setTextSize
            MethodSpec {
                name: "setTextSize",
                proto: "(F)V",
                handler: set_text_size,
            },
            // cite: frameworks-base Paint.java#setTextScaleX
            MethodSpec {
                name: "setTextScaleX",
                proto: "(F)V",
                handler: set_text_scale_x,
            },
            // cite: frameworks-base Paint.java#setLetterSpacing
            MethodSpec {
                name: "setLetterSpacing",
                proto: "(F)V",
                handler: set_letter_spacing,
            },
            // cite: frameworks-base Paint.java#setStrokeWidth
            MethodSpec {
                name: "setStrokeWidth",
                proto: "(F)V",
                handler: set_stroke_width,
            },
            // cite: frameworks-base Paint.java#setStrokeMiter
            MethodSpec {
                name: "setStrokeMiter",
                proto: "(F)V",
                handler: set_stroke_miter,
            },
            // cite: frameworks-base Paint.java#setStrokeCap
            MethodSpec {
                name: "setStrokeCap",
                proto: "(Landroid/graphics/Paint$Cap;)V",
                handler: set_stroke_cap,
            },
            // cite: frameworks-base Paint.java#setStrokeJoin
            MethodSpec {
                name: "setStrokeJoin",
                proto: "(Landroid/graphics/Paint$Join;)V",
                handler: set_stroke_join,
            },
            // cite: frameworks-base Paint.java#setShader
            MethodSpec {
                name: "setShader",
                proto: "(Landroid/graphics/Shader;)Landroid/graphics/Shader;",
                handler: set_shader,
            },
            // cite: frameworks-base Paint.java#setStyle
            MethodSpec {
                name: "setStyle",
                proto: "(Landroid/graphics/Paint$Style;)V",
                handler: set_style,
            },
            // cite: frameworks-base Paint.java#setBlendMode
            MethodSpec {
                name: "setBlendMode",
                proto: "(Landroid/graphics/BlendMode;)V",
                handler: set_blend_mode,
            },
            // cite: frameworks-base Paint.java#setColorFilter
            MethodSpec {
                name: "setColorFilter",
                proto: "(Landroid/graphics/ColorFilter;)Landroid/graphics/ColorFilter;",
                handler: set_color_filter,
            },
            // cite: frameworks-base Paint.java#getTextAlign
            MethodSpec {
                name: "getTextAlign",
                proto: "()Landroid/graphics/Paint$Align;",
                handler: get_text_align,
            },
            // cite: frameworks-base Paint.java#setTextAlign
            MethodSpec {
                name: "setTextAlign",
                proto: "(Landroid/graphics/Paint$Align;)V",
                handler: set_text_align,
            },
            // cite: frameworks-base Paint.java#setTypeface, getTypeface
            MethodSpec {
                name: "setTypeface",
                proto: "(Landroid/graphics/Typeface;)Landroid/graphics/Typeface;",
                handler: set_typeface,
            },
            MethodSpec {
                name: "getTypeface",
                proto: "()Landroid/graphics/Typeface;",
                handler: get_typeface,
            },
            // cite: frameworks-base Paint.java#setFakeBoldText, isFakeBoldText, setTextSkewX, getTextSkewX
            MethodSpec {
                name: "setFakeBoldText",
                proto: "(Z)V",
                handler: set_fake_bold_text,
            },
            MethodSpec {
                name: "isFakeBoldText",
                proto: "()Z",
                handler: is_fake_bold_text,
            },
            MethodSpec {
                name: "setTextSkewX",
                proto: "(F)V",
                handler: set_text_skew_x,
            },
            MethodSpec {
                name: "getTextSkewX",
                proto: "()F",
                handler: get_text_skew_x,
            },
            // cite: frameworks-base Paint.java#setAntiAlias, setSubpixelText, setFilterBitmap, setDither, measureText, getFontMetrics
            MethodSpec {
                name: "setAntiAlias",
                proto: "(Z)V",
                handler: set_flag_noop,
            },
            MethodSpec {
                name: "setSubpixelText",
                proto: "(Z)V",
                handler: set_flag_noop,
            },
            MethodSpec {
                name: "setFilterBitmap",
                proto: "(Z)V",
                handler: set_flag_noop,
            },
            MethodSpec {
                name: "setDither",
                proto: "(Z)V",
                handler: set_flag_noop,
            },
            // cite: frameworks-base Paint.java#setXfermode, getXfermode
            MethodSpec {
                name: "setXfermode",
                proto: "(Landroid/graphics/Xfermode;)Landroid/graphics/Xfermode;",
                handler: set_xfermode,
            },
            MethodSpec {
                name: "getXfermode",
                proto: "()Landroid/graphics/Xfermode;",
                handler: get_xfermode,
            },
            MethodSpec {
                name: "measureText",
                proto: "(Ljava/lang/String;)F",
                handler: measure_text,
            },
            MethodSpec {
                name: "measureText",
                proto: "(Ljava/lang/String;II)F",
                handler: measure_text_range,
            },
            MethodSpec {
                name: "getFontMetrics",
                proto: "()Landroid/graphics/Paint$FontMetrics;",
                handler: get_font_metrics,
            },
            MethodSpec {
                name: "getFontMetrics",
                proto: "(Landroid/graphics/Paint$FontMetrics;)F",
                handler: get_font_metrics_into,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint$Style;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["FILL", "STROKE", "FILL_AND_STROKE"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Paint.java#Style
            MethodSpec {
                name: "values",
                proto: "()[Landroid/graphics/Paint$Style;",
                handler: style_values,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint$Cap;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["BUTT", "ROUND", "SQUARE"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Paint.java#Cap
            MethodSpec {
                name: "values",
                proto: "()[Landroid/graphics/Paint$Cap;",
                handler: cap_values,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint$Join;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["MITER", "ROUND", "BEVEL"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Paint.java#Join
            MethodSpec {
                name: "values",
                proto: "()[Landroid/graphics/Paint$Join;",
                handler: join_values,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint$Align;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["LEFT", "CENTER", "RIGHT"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Paint.java#Align
            MethodSpec {
                name: "values",
                proto: "()[Landroid/graphics/Paint$Align;",
                handler: align_values,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint$FontMetrics;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            crate::framework::InstanceFieldSpec {
                name: "top",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
            crate::framework::InstanceFieldSpec {
                name: "ascent",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
            crate::framework::InstanceFieldSpec {
                name: "descent",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
            crate::framework::InstanceFieldSpec {
                name: "bottom",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
            crate::framework::InstanceFieldSpec {
                name: "leading",
                type_descriptor: "F",
                default: default_float_zero,
                writable: true,
            },
        ],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Paint$FontMetricsInt;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn style_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().paint_style_values(),
    )))
}

fn cap_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().paint_cap_values(),
    )))
}

fn join_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().paint_join_values(),
    )))
}

fn align_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().paint_align_values(),
    )))
}

fn default_float_zero(
    _ctx: &crate::framework::FrameworkFieldContext<'_>,
    _object: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Float(0.0))
}

fn set_flag_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn read_paint_text_size(call: &FrameworkCall<'_>, paint: &DexValue) -> f32 {
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "textSize".to_owned(),
        type_descriptor: "F".to_owned(),
    };
    match call.read_field(paint, &field) {
        Some(DexValue::Float(s)) if s > 0.0 => s,
        _ => 12.0,
    }
}

fn write_font_metrics_fields(call: &mut FrameworkCall<'_>, metrics: &DexValue, text_size: f32) {
    let top = -text_size * 1.056;
    let ascent = -text_size * 0.928;
    let descent = text_size * 0.244;
    let bottom = text_size * 0.271;
    let leading = 0.0f32;
    for (name, val) in [
        ("top", top),
        ("ascent", ascent),
        ("descent", descent),
        ("bottom", bottom),
        ("leading", leading),
    ] {
        call.write_field(
            metrics,
            &crate::dex::DexFieldId {
                class_descriptor: "Landroid/graphics/Paint$FontMetrics;".to_owned(),
                name: name.to_owned(),
                type_descriptor: "F".to_owned(),
            },
            DexValue::Float(val),
        );
    }
}

// cite: frameworks-base Paint.java#measureText
fn measure_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, text_arg]) = call.args() else {
        return Ok(None);
    };
    let text = call.vm().string_text(text_arg).unwrap_or_default();
    let text_size = read_paint_text_size(call, paint);
    let width = crate::skia_renderer::measured_label_text_width(&text, text_size) as f32;
    Ok(Some(DexExecutionResult::Value(DexValue::Float(width))))
}

// cite: frameworks-base Paint.java#measureText
fn measure_text_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, text_arg, DexValue::Int(start), DexValue::Int(end)]) = call.args() else {
        return Ok(None);
    };
    let text = call.vm().string_text(text_arg).unwrap_or_default();
    let text_size = read_paint_text_size(call, paint);
    let from = (*start).max(0) as usize;
    let len = ((*end).max(0) - (*start).max(0)).max(0) as usize;
    let range: String = text.chars().skip(from).take(len).collect();
    let width = crate::skia_renderer::measured_label_text_width(&range, text_size) as f32;
    Ok(Some(DexExecutionResult::Value(DexValue::Float(width))))
}

// cite: frameworks-base Paint.java#getFontMetrics
fn get_font_metrics(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(paint) = call.arg(0) else {
        return Ok(None);
    };
    let text_size = read_paint_text_size(call, paint);
    let metrics = call.alloc_object("Landroid/graphics/Paint$FontMetrics;");
    write_font_metrics_fields(call, &metrics, text_size);
    Ok(Some(DexExecutionResult::Value(metrics)))
}

// cite: frameworks-base Paint.java#getFontMetrics
fn get_font_metrics_into(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, metrics]) = call.args() else {
        return Ok(None);
    };
    let text_size = read_paint_text_size(call, paint);
    let metrics = metrics.clone();
    if !matches!(metrics, DexValue::Null) {
        write_font_metrics_fields(call, &metrics, text_size);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Float(
        text_size * 1.172,
    ))))
}

fn init_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_init_default(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_with_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_init_with_flags(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Paint.java#Paint
fn init_from_paint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(invocation.arguments.get(1), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    Ok(call
        .vm()
        .paint_init_from_paint(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Paint.java#setXfermode
fn set_xfermode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_xfermode(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Paint.java#getXfermode
fn get_xfermode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_xfermode(invocation)
        .map(DexExecutionResult::Value))
}

fn get_text_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_text_bounds(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_flags(invocation)
        .map(DexExecutionResult::Int))
}

fn get_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_color(invocation)
        .map(DexExecutionResult::Int))
}

fn get_color_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_color_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn get_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_alpha(invocation)
        .map(DexExecutionResult::Int))
}

fn is_filter_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_is_filter_bitmap(invocation)
        .map(DexExecutionResult::Int))
}

fn get_text_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_text_size(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_text_scale_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_text_scale_x(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_letter_spacing(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_letter_spacing(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_text_locale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(stored) = call.vm().paint_get_text_locale(invocation) else {
        return Ok(None);
    };
    let locale = match stored {
        Some(locale) => locale,
        None => call.vm().default_locale(call.depth())?,
    };
    Ok(Some(DexExecutionResult::Value(locale)))
}

fn get_stroke_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_stroke_width(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_stroke_miter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_stroke_miter(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_stroke_cap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_stroke_cap(invocation)
        .map(DexExecutionResult::Value))
}

fn get_stroke_join(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_stroke_join(invocation)
        .map(DexExecutionResult::Value))
}

fn set_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_flags(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_hinting(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_hinting(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_color(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_argb(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_argb(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_color_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_color_long(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_alpha(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_text_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_text_size(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_text_scale_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_text_scale_x(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_letter_spacing(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_letter_spacing(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_stroke_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_stroke_width(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_stroke_miter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_stroke_miter(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_stroke_cap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_stroke_cap(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_stroke_join(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_stroke_join(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_shader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_shader(invocation)
        .map(DexExecutionResult::Value))
}

fn set_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_style(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_blend_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_blend_mode(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_color_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_color_filter(invocation)
        .map(DexExecutionResult::Value))
}

fn get_text_align(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_get_text_align(invocation)
        .map(DexExecutionResult::Value))
}

fn set_text_align(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_text_align(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_typeface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .paint_set_typeface(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Paint.java#getTypeface
fn get_typeface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let value = call
        .read_field(
            receiver,
            &crate::framework::android::view::impls::helpers::paint_typeface_field(),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn paint_fake_bold_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "fakeBoldText".to_owned(),
    }
}

fn paint_text_skew_x_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: "textSkewX".to_owned(),
    }
}

// cite: frameworks-base Paint.java#setFakeBoldText
fn set_fake_bold_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(flag)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let flag = i32::from(*flag != 0);
    call.write_field(&receiver, &paint_fake_bold_field(), DexValue::Int(flag));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Paint.java#isFakeBoldText
fn is_fake_bold_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let value = match call.read_field(receiver, &paint_fake_bold_field()) {
        Some(DexValue::Int(flag)) => i32::from(flag != 0),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base Paint.java#setTextSkewX
fn set_text_skew_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, skew]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let value = match skew {
        DexValue::Float(f) => *f,
        DexValue::Int(bits) => f32::from_bits(*bits as u32),
        _ => return Ok(None),
    };
    let receiver = receiver.clone();
    call.write_field(
        &receiver,
        &paint_text_skew_x_field(),
        DexValue::Float(value),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Paint.java#getTextSkewX
fn get_text_skew_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let value = match call.read_field(receiver, &paint_text_skew_x_field()) {
        Some(DexValue::Float(f)) => f,
        Some(DexValue::Int(bits)) => f32::from_bits(bits as u32),
        _ => 0.0,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Float(value))))
}
