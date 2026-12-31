use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base StaticLayout.java#StaticLayout, Builder, obtain, build, isFallbackLineSpacingEnabled
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/text/StaticLayout;",
        superclass: Some("Landroid/text/Layout;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "isFallbackLineSpacingEnabled",
            proto: "()Z",
            handler: is_fallback_line_spacing_enabled,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/StaticLayout$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "obtain",
                proto: "(Ljava/lang/CharSequence;IILandroid/text/TextPaint;I)Landroid/text/StaticLayout$Builder;",
                handler: builder_obtain,
            },
            MethodSpec {
                name: "setTextDirection",
                proto: "(Landroid/text/TextDirectionHeuristic;)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_text_direction,
            },
            MethodSpec {
                name: "setAlignment",
                proto: "(Landroid/text/Layout$Alignment;)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_alignment,
            },
            MethodSpec {
                name: "setMaxLines",
                proto: "(I)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_max_lines,
            },
            MethodSpec {
                name: "setEllipsize",
                proto: "(Landroid/text/TextUtils$TruncateAt;)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_ellipsize,
            },
            MethodSpec {
                name: "setEllipsizedWidth",
                proto: "(I)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_ellipsized_width,
            },
            MethodSpec {
                name: "setLineSpacing",
                proto: "(FF)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_line_spacing,
            },
            MethodSpec {
                name: "setIncludePad",
                proto: "(Z)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_include_pad,
            },
            MethodSpec {
                name: "setBreakStrategy",
                proto: "(I)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_break_strategy,
            },
            MethodSpec {
                name: "setHyphenationFrequency",
                proto: "(I)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_hyphenation_frequency,
            },
            MethodSpec {
                name: "setIndents",
                proto: "([I[I)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_indents,
            },
            MethodSpec {
                name: "setJustificationMode",
                proto: "(I)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_justification_mode,
            },
            MethodSpec {
                name: "setUseLineSpacingFromFallbacks",
                proto: "(Z)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_use_line_spacing_from_fallbacks,
            },
            MethodSpec {
                name: "setLineBreakConfig",
                proto: "(Landroid/graphics/text/LineBreakConfig;)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_line_break_config,
            },
            MethodSpec {
                name: "setUseBoundsForWidth",
                proto: "(Z)Landroid/text/StaticLayout$Builder;",
                handler: builder_set_use_bounds_for_width,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/text/StaticLayout;",
                handler: builder_build,
            },
        ],
    },
];

fn is_fallback_line_spacing_enabled(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .text_layout_is_fallback_line_spacing_enabled(invocation)
        .map(DexExecutionResult::Int))
}

fn builder_obtain(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_obtain(invocation)
        .map(DexExecutionResult::Value))
}

fn builder_set_text_direction(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_object(
            invocation,
            "textDirection",
            "Landroid/text/TextDirectionHeuristic;",
        )
        .map(DexExecutionResult::Value))
}

fn builder_set_alignment(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_object(
            invocation,
            "alignment",
            "Landroid/text/Layout$Alignment;",
        )
        .map(DexExecutionResult::Value))
}

fn builder_set_max_lines(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_int(invocation, "maxLines")
        .map(DexExecutionResult::Value))
}

fn builder_set_ellipsize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_nullable_object(
            invocation,
            "ellipsize",
            "Landroid/text/TextUtils$TruncateAt;",
        )
        .map(DexExecutionResult::Value))
}

fn builder_set_ellipsized_width(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_int(invocation, "ellipsizedWidth")
        .map(DexExecutionResult::Value))
}

fn builder_set_line_spacing(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_line_spacing(invocation)
        .map(DexExecutionResult::Value))
}

fn builder_set_include_pad(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_bool(invocation, "includePad")
        .map(DexExecutionResult::Value))
}

fn builder_set_break_strategy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_int(invocation, "breakStrategy")
        .map(DexExecutionResult::Value))
}

fn builder_set_hyphenation_frequency(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_int(invocation, "hyphenationFrequency")
        .map(DexExecutionResult::Value))
}

fn builder_set_indents(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_indents(invocation)
        .map(DexExecutionResult::Value))
}

fn builder_set_justification_mode(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_int(invocation, "justificationMode")
        .map(DexExecutionResult::Value))
}

fn builder_set_use_line_spacing_from_fallbacks(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_bool(invocation, "useLineSpacingFromFallbacks")
        .map(DexExecutionResult::Value))
}

fn builder_set_line_break_config(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_object(
            invocation,
            "lineBreakConfig",
            "Landroid/graphics/text/LineBreakConfig;",
        )
        .map(DexExecutionResult::Value))
}

fn builder_set_use_bounds_for_width(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_set_bool(invocation, "useBoundsForWidth")
        .map(DexExecutionResult::Value))
}

fn builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some([builder]) = call.args() {
        let depth = call.depth() + 1;
        export!(call
            .vm()
            .static_layout_builder_set_leading_margins(builder, depth));
    }
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .static_layout_builder_build(invocation)
        .map(DexExecutionResult::Value))
}
