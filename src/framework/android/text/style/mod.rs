use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base UpdateAppearance.java#UpdateAppearance
// cite: frameworks-base UpdateLayout.java#UpdateLayout
// cite: frameworks-base CharacterStyle.java#CharacterStyle
// cite: frameworks-base MetricAffectingSpan.java#MetricAffectingSpan
// cite: frameworks-base ReplacementSpan.java#ReplacementSpan
// cite: frameworks-base ForegroundColorSpan.java#ForegroundColorSpan, getForegroundColor, updateDrawState
// cite: frameworks-base BackgroundColorSpan.java#BackgroundColorSpan, getBackgroundColor, updateDrawState
// cite: frameworks-base ParagraphStyle.java#ParagraphStyle
// cite: frameworks-base LeadingMarginSpan.java#LeadingMarginSpan, Standard
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/UpdateAppearance;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/UpdateLayout;",
        superclass: None,
        interfaces: &["Landroid/text/style/UpdateAppearance;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/CharacterStyle;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_init,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/MetricAffectingSpan;",
        superclass: Some("Landroid/text/style/CharacterStyle;"),
        interfaces: &["Landroid/text/style/UpdateLayout;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_init,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/ReplacementSpan;",
        superclass: Some("Landroid/text/style/MetricAffectingSpan;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_init,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/ForegroundColorSpan;",
        superclass: Some("Landroid/text/style/CharacterStyle;"),
        interfaces: &[
            "Landroid/text/style/UpdateAppearance;",
            "Landroid/text/ParcelableSpan;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: foreground_init,
            },
            MethodSpec {
                name: "getForegroundColor",
                proto: "()I",
                handler: foreground_get_color,
            },
            MethodSpec {
                name: "updateDrawState",
                proto: "(Landroid/text/TextPaint;)V",
                handler: foreground_update_draw_state,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/BackgroundColorSpan;",
        superclass: Some("Landroid/text/style/CharacterStyle;"),
        interfaces: &[
            "Landroid/text/style/UpdateAppearance;",
            "Landroid/text/ParcelableSpan;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: background_init,
            },
            MethodSpec {
                name: "getBackgroundColor",
                proto: "()I",
                handler: background_get_color,
            },
            MethodSpec {
                name: "updateDrawState",
                proto: "(Landroid/text/TextPaint;)V",
                handler: background_update_draw_state,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/ParagraphStyle;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/LeadingMarginSpan;",
        superclass: None,
        interfaces: &["Landroid/text/style/ParagraphStyle;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/style/LeadingMarginSpan$Standard;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Landroid/text/style/LeadingMarginSpan;",
            "Landroid/text/ParcelableSpan;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: margin_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(II)V",
                handler: margin_init,
            },
            MethodSpec {
                name: "getLeadingMargin",
                proto: "(Z)I",
                handler: margin_get,
            },
            MethodSpec {
                name: "drawLeadingMargin",
                proto: "(Landroid/graphics/Canvas;Landroid/graphics/Paint;IIIIILjava/lang/CharSequence;IIZLandroid/text/Layout;)V",
                handler: noop_init,
            },
        ],
    },
];

fn noop_init(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn margin_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/style/LeadingMarginSpan$Standard;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn margin_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (span, first, rest) = match call.args() {
        Some([span, DexValue::Int(every)]) => (span, *every, *every),
        Some([span, DexValue::Int(first), DexValue::Int(rest)]) => (span, *first, *rest),
        _ => return Ok(None),
    };
    let written = call.write_field(span, &margin_field("mFirst"), DexValue::Int(first))
        && call.write_field(span, &margin_field("mRest"), DexValue::Int(rest));
    Ok(written.then_some(DexExecutionResult::Void))
}

fn margin_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([span, DexValue::Int(first)]) = call.args() else {
        return Ok(None);
    };
    let field = margin_field(if *first == 0 { "mRest" } else { "mFirst" });
    match call.read_field(span, &field) {
        Some(DexValue::Int(margin)) => Ok(Some(DexExecutionResult::Int(margin))),
        _ => Ok(None),
    }
}

fn foreground_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/style/ForegroundColorSpan;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "color".to_owned(),
    }
}

fn background_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/style/BackgroundColorSpan;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "color".to_owned(),
    }
}

fn text_paint_bg_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/text/TextPaint;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "bgColor".to_owned(),
    }
}

fn paint_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "color".to_owned(),
    }
}

fn paint_alpha_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "alpha".to_owned(),
    }
}

fn paint_color_long_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: "colorLong".to_owned(),
    }
}

fn foreground_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(color) = args[1] else {
        return Ok(None);
    };
    Ok(call
        .write_field(&args[0], &foreground_color_field(), DexValue::Int(color))
        .then_some(DexExecutionResult::Void))
}

fn foreground_get_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    match call.read_field(&args[0], &foreground_color_field()) {
        Some(DexValue::Int(color)) => Ok(Some(DexExecutionResult::Int(color))),
        _ => Ok(None),
    }
}

fn foreground_update_draw_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let Some(DexValue::Int(color)) = call.read_field(&args[0], &foreground_color_field()) else {
        return Ok(None);
    };
    if !call.write_field(&args[1], &paint_color_field(), DexValue::Int(color)) {
        return Ok(None);
    }
    if !call.write_field(
        &args[1],
        &paint_alpha_field(),
        DexValue::Int(((color as u32) >> 24) as i32),
    ) {
        return Ok(None);
    }
    call.remove_field(&args[1], &paint_color_long_field());
    Ok(Some(DexExecutionResult::Void))
}

fn background_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(color) = args[1] else {
        return Ok(None);
    };
    Ok(call
        .write_field(&args[0], &background_color_field(), DexValue::Int(color))
        .then_some(DexExecutionResult::Void))
}

fn background_get_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    match call.read_field(&args[0], &background_color_field()) {
        Some(DexValue::Int(color)) => Ok(Some(DexExecutionResult::Int(color))),
        _ => Ok(None),
    }
}

fn background_update_draw_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let Some(DexValue::Int(color)) = call.read_field(&args[0], &background_color_field()) else {
        return Ok(None);
    };
    Ok(call
        .write_field(&args[1], &text_paint_bg_color_field(), DexValue::Int(color))
        .then_some(DexExecutionResult::Void))
}
