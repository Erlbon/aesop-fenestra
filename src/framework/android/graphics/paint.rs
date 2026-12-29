use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::graphics::impls::{
    paint_font_feature_settings_field, paint_shadow_field, paint_text_locales_field,
    PAINT_STRIKE_THRU_TEXT_FLAG, PAINT_UNDERLINE_TEXT_FLAG,
};
use crate::framework::android::os::locale_list::{default_locale_list, first_locale};
use crate::framework::android::view::impls::helpers::{
    canvas_float_argument, paint_color_filter_field, paint_flags_field, paint_shader_field,
    paint_style_field, paint_text_locale_field,
};
use crate::framework::java::text::impls::paint_font_metrics_int_field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, InstanceFieldSpec, MethodSpec,
    ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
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
            // cite: frameworks-base Paint.java#getShader
            MethodSpec {
                name: "getShader",
                proto: "()Landroid/graphics/Shader;",
                handler: get_shader,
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
                handler: set_flag,
            },
            MethodSpec {
                name: "setSubpixelText",
                proto: "(Z)V",
                handler: set_flag,
            },
            MethodSpec {
                name: "setFilterBitmap",
                proto: "(Z)V",
                handler: set_flag,
            },
            MethodSpec {
                name: "setDither",
                proto: "(Z)V",
                handler: set_flag,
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
            // cite: frameworks-base Paint.java#getStyle
            MethodSpec {
                name: "getStyle",
                proto: "()Landroid/graphics/Paint$Style;",
                handler: get_style,
            },
            // cite: frameworks-base Paint.java#getColorFilter
            MethodSpec {
                name: "getColorFilter",
                proto: "()Landroid/graphics/ColorFilter;",
                handler: get_color_filter,
            },
            // cite: frameworks-base Paint.java#setPathEffect
            MethodSpec {
                name: "setPathEffect",
                proto: "(Landroid/graphics/PathEffect;)Landroid/graphics/PathEffect;",
                handler: clear_effect,
            },
            // cite: frameworks-base Paint.java#setMaskFilter
            MethodSpec {
                name: "setMaskFilter",
                proto: "(Landroid/graphics/MaskFilter;)Landroid/graphics/MaskFilter;",
                handler: clear_effect,
            },
            // cite: frameworks-base Paint.java#setShadowLayer
            MethodSpec {
                name: "setShadowLayer",
                proto: "(FFFI)V",
                handler: set_shadow_layer,
            },
            // cite: frameworks-base Paint.java#clearShadowLayer
            MethodSpec {
                name: "clearShadowLayer",
                proto: "()V",
                handler: clear_shadow_layer,
            },
            // cite: frameworks-base Paint.java#setUnderlineText
            MethodSpec {
                name: "setUnderlineText",
                proto: "(Z)V",
                handler: set_flag,
            },
            // cite: frameworks-base Paint.java#setStrikeThruText
            MethodSpec {
                name: "setStrikeThruText",
                proto: "(Z)V",
                handler: set_flag,
            },
            // cite: frameworks-base Paint.java#getFontFeatureSettings
            MethodSpec {
                name: "getFontFeatureSettings",
                proto: "()Ljava/lang/String;",
                handler: get_font_feature_settings,
            },
            // cite: frameworks-base Paint.java#setFontFeatureSettings
            MethodSpec {
                name: "setFontFeatureSettings",
                proto: "(Ljava/lang/String;)V",
                handler: set_font_feature_settings,
            },
            // cite: frameworks-base Paint.java#getTextLocales
            MethodSpec {
                name: "getTextLocales",
                proto: "()Landroid/os/LocaleList;",
                handler: get_text_locales,
            },
            // cite: frameworks-base Paint.java#setTextLocales
            MethodSpec {
                name: "setTextLocales",
                proto: "(Landroid/os/LocaleList;)V",
                handler: set_text_locales,
            },
            // cite: frameworks-base Paint.java#isElegantTextHeight
            MethodSpec {
                name: "isElegantTextHeight",
                proto: "()Z",
                handler: is_elegant_text_height,
            },
            // cite: frameworks-base Paint.java#hasGlyph
            MethodSpec {
                name: "hasGlyph",
                proto: "(Ljava/lang/String;)Z",
                handler: has_glyph,
            },
            // cite: frameworks-base Paint.java#ascent
            MethodSpec {
                name: "ascent",
                proto: "()F",
                handler: ascent,
            },
            // cite: frameworks-base Paint.java#getFontMetricsInt
            MethodSpec {
                name: "getFontMetricsInt",
                proto: "()Landroid/graphics/Paint$FontMetricsInt;",
                handler: get_font_metrics_int,
            },
            // cite: frameworks-base Paint.java#getFontMetricsInt
            MethodSpec {
                name: "getFontMetricsInt",
                proto: "(Landroid/graphics/Paint$FontMetricsInt;)I",
                handler: get_font_metrics_int_into,
            },
            // cite: frameworks-base Paint.java#reset
            MethodSpec {
                name: "reset",
                proto: "()V",
                handler: reset,
            },
            // cite: frameworks-base Paint.java#set
            MethodSpec {
                name: "set",
                proto: "(Landroid/graphics/Paint;)V",
                handler: set,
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
        instance_fields: &[
            InstanceFieldSpec {
                name: "top",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "ascent",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "descent",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "bottom",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "leading",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
        ],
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

struct FontMetrics {
    top: f32,
    ascent: f32,
    descent: f32,
    bottom: f32,
    leading: f32,
}

impl FontMetrics {
    fn of_size(text_size: f32) -> Self {
        Self {
            top: -text_size * 1.056,
            ascent: -text_size * 0.928,
            descent: text_size * 0.244,
            bottom: text_size * 0.271,
            leading: 0.0,
        }
    }
}

fn write_font_metrics_fields(call: &FrameworkCall<'_>, metrics: &DexValue, text_size: f32) {
    let values = FontMetrics::of_size(text_size);
    for (name, val) in [
        ("top", values.top),
        ("ascent", values.ascent),
        ("descent", values.descent),
        ("bottom", values.bottom),
        ("leading", values.leading),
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

fn get_shader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.read_field(paint, &paint_shader_field())
            .unwrap_or(DexValue::Null),
    )))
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

pub(crate) fn paint_fake_bold_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "fakeBoldText".to_owned(),
    }
}

pub(crate) fn paint_text_skew_x_field() -> DexFieldId {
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

// cite: frameworks-base Paint.java#ANTI_ALIAS_FLAG, FILTER_BITMAP_FLAG, DITHER_FLAG, UNDERLINE_TEXT_FLAG, STRIKE_THRU_TEXT_FLAG, SUBPIXEL_TEXT_FLAG
fn set_flag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, DexValue::Int(enabled)]) = call.args() else {
        return Ok(None);
    };
    let bit = match call.method().name.as_str() {
        "setAntiAlias" => 0x01,
        "setFilterBitmap" => 0x02,
        "setDither" => 0x04,
        "setUnderlineText" => PAINT_UNDERLINE_TEXT_FLAG,
        "setStrikeThruText" => PAINT_STRIKE_THRU_TEXT_FLAG,
        "setSubpixelText" => 0x80,
        _ => return Ok(None),
    };
    let flags = match call.read_field(paint, &paint_flags_field()) {
        Some(DexValue::Int(flags)) => flags,
        _ => 0,
    };
    let flags = if *enabled != 0 {
        flags | bit
    } else {
        flags & !bit
    };
    call.write_field(paint, &paint_flags_field(), DexValue::Int(flags));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Paint.java#getStyle, sStyleArray
fn get_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).map(|paint| {
        let style = call
            .read_field(paint, &paint_style_field())
            .unwrap_or_else(|| {
                DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Style;.FILL"))
            });
        DexExecutionResult::Value(style)
    }))
}

fn get_color_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(stored_object(call, &paint_color_filter_field()))
}

fn stored_object(call: &FrameworkCall<'_>, field: &DexFieldId) -> Option<DexExecutionResult> {
    let stored = call.read_field(call.arg(0)?, field);
    Some(DexExecutionResult::Value(stored.unwrap_or(DexValue::Null)))
}

fn clear_effect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let clears = call
        .arg(1)
        .is_some_and(|effect| !call.value_is_object_like(effect));
    Ok(clears.then_some(DexExecutionResult::Value(DexValue::Null)))
}

fn set_shadow_layer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, radius, dx, dy, DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    let (Some(radius), Some(dx), Some(dy)) = (
        canvas_float_argument(radius),
        canvas_float_argument(dx),
        canvas_float_argument(dy),
    ) else {
        return Ok(None);
    };
    write_shadow_layer(call, paint, [radius, dx, dy], *color);
    Ok(Some(DexExecutionResult::Void))
}

fn clear_shadow_layer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(paint) = call.arg(0) else {
        return Ok(None);
    };
    write_shadow_layer(call, paint, [0.0; 3], 0);
    Ok(Some(DexExecutionResult::Void))
}

fn write_shadow_layer(call: &FrameworkCall<'_>, paint: &DexValue, layer: [f32; 3], color: i32) {
    for (part, value) in ["Radius", "Dx", "Dy"].into_iter().zip(layer) {
        call.write_field(paint, &paint_shadow_field(part), DexValue::Float(value));
    }
    call.write_field(paint, &paint_shadow_field("Color"), DexValue::Int(color));
}

fn get_font_feature_settings(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(stored_object(call, &paint_font_feature_settings_field()))
}

fn set_font_feature_settings(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, settings]) = call.args() else {
        return Ok(None);
    };
    let settings = match call.vm().string_text(settings) {
        Some(text) if !text.is_empty() => settings.clone(),
        _ => DexValue::Null,
    };
    call.write_field(paint, &paint_font_feature_settings_field(), settings);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Paint.java#getTextLocales
// cite: frameworks-base LocaleList.java#getAdjustedDefault
fn get_text_locales(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(paint) = call.arg(0) else {
        return Ok(None);
    };
    let locales = call
        .read_field(paint, &paint_text_locales_field())
        .unwrap_or_else(default_locale_list);
    Ok(Some(DexExecutionResult::Value(locales)))
}

// cite: frameworks-base Paint.java#setTextLocales, getTextLocale
fn set_text_locales(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, locales]) = call.args() else {
        return Ok(None);
    };
    let first = if call.value_is_object_like(locales) {
        first_locale(call, locales)?
    } else {
        None
    };
    let Some(first) = first else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    call.write_field(paint, &paint_text_locales_field(), locales.clone());
    call.write_field(paint, &paint_text_locale_field(), first);
    Ok(Some(DexExecutionResult::Void))
}

fn is_elegant_text_height(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn has_glyph(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(text) = call.arg(1).and_then(|text| call.vm().string_text(text)) else {
        return Ok(None);
    };
    let mut characters = text.chars();
    let (Some(character), None) = (characters.next(), characters.next()) else {
        return Ok(None);
    };
    let has_glyph = crate::skia_renderer::label_font_has_glyph(character);
    Ok(Some(DexExecutionResult::Int(i32::from(has_glyph))))
}

fn ascent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).map(|paint| {
        let metrics = FontMetrics::of_size(read_paint_text_size(call, paint));
        DexExecutionResult::Value(DexValue::Float(metrics.ascent))
    }))
}

fn get_font_metrics_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(paint) = call.arg(0) else {
        return Ok(None);
    };
    let metrics = call.alloc_object("Landroid/graphics/Paint$FontMetricsInt;");
    write_font_metrics_int(call, paint, &metrics);
    Ok(Some(DexExecutionResult::Value(metrics)))
}

fn get_font_metrics_int_into(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, metrics]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(write_font_metrics_int(
        call, paint, metrics,
    ))))
}

// cite: frameworks-base Paint.java#FontMetrics, FontMetricsInt
fn write_font_metrics_int(call: &FrameworkCall<'_>, paint: &DexValue, target: &DexValue) -> i32 {
    let metrics = FontMetrics::of_size(read_paint_text_size(call, paint));
    let ascent = metrics.ascent.round() as i32;
    let descent = metrics.descent.round() as i32;
    let leading = metrics.leading.round() as i32;
    if call.value_is_object_like(target) {
        for (name, value) in [
            ("top", metrics.top.floor() as i32),
            ("ascent", ascent),
            ("descent", descent),
            ("bottom", metrics.bottom.ceil() as i32),
            ("leading", leading),
        ] {
            call.write_field(
                target,
                &paint_font_metrics_int_field(name),
                DexValue::Int(value),
            );
        }
    }
    descent - ascent + leading
}

fn reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|paint| call.vm().paint_reset(paint))
        .map(|()| DexExecutionResult::Void))
}

fn set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([paint, source]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(source) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.vm().paint_copy(paint, source);
    Ok(Some(DexExecutionResult::Void))
}
