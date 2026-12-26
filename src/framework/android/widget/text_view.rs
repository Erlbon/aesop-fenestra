use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::{
    text_view_freezes_text_field, text_view_text_size_field,
};
use crate::framework::android::view::saved_state;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base TextView.java#TextView, OnEditorActionListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/TextView;",
        superclass: Some("Landroid/view/View;"),
        interfaces: &["Landroid/view/ViewTreeObserver$OnPreDrawListener;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base TextView.java#TextView
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;II)V",
                handler: noop_void,
            },
            // cite: frameworks-base TextView.java#setText
            MethodSpec {
                name: "setText",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_text_char_sequence,
            },
            // cite: frameworks-base TextView.java#setText
            MethodSpec {
                name: "setText",
                proto: "(I)V",
                handler: set_text_res_id,
            },
            // cite: frameworks-base TextView.java#setGravity, getGravity
            MethodSpec {
                name: "setGravity",
                proto: "(I)V",
                handler: set_gravity,
            },
            MethodSpec {
                name: "getGravity",
                proto: "()I",
                handler: get_gravity,
            },
            // cite: frameworks-base TextView.java#setMovementMethod
            MethodSpec {
                name: "setMovementMethod",
                proto: "(Landroid/text/method/MovementMethod;)V",
                handler: noop_void,
            },
            // cite: frameworks-base TextView.java#getTransformationMethod, setTransformationMethod
            MethodSpec {
                name: "getTransformationMethod",
                proto: "()Landroid/text/method/TransformationMethod;",
                handler: get_transformation_method,
            },
            MethodSpec {
                name: "setTransformationMethod",
                proto: "(Landroid/text/method/TransformationMethod;)V",
                handler: set_transformation_method,
            },
            // cite: frameworks-base TextView.java#setInputType
            MethodSpec {
                name: "setInputType",
                proto: "(I)V",
                handler: set_input_type,
            },
            // cite: frameworks-base TextView.java#getFilters, setFilters
            MethodSpec {
                name: "getFilters",
                proto: "()[Landroid/text/InputFilter;",
                handler: get_filters,
            },
            MethodSpec {
                name: "setFilters",
                proto: "([Landroid/text/InputFilter;)V",
                handler: set_filters,
            },
            // cite: frameworks-base TextView.java#getText
            MethodSpec {
                name: "getText",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_text,
            },
            // cite: frameworks-base TextView.java#getPaint
            MethodSpec {
                name: "getPaint",
                proto: "()Landroid/text/TextPaint;",
                handler: get_paint,
            },
            // cite: frameworks-base TextView.java#length
            MethodSpec {
                name: "length",
                proto: "()I",
                handler: length,
            },
            // cite: frameworks-base TextView.java#getSelectionStart
            MethodSpec {
                name: "getSelectionStart",
                proto: "()I",
                handler: get_selection_start,
            },
            // cite: frameworks-base TextView.java#getSelectionEnd
            MethodSpec {
                name: "getSelectionEnd",
                proto: "()I",
                handler: get_selection_end,
            },
            // cite: frameworks-base TextView.java#onSaveInstanceState, onRestoreInstanceState
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "()Landroid/os/Parcelable;",
                handler: saved_state::save_text_view,
            },
            MethodSpec {
                name: "onRestoreInstanceState",
                proto: "(Landroid/os/Parcelable;)V",
                handler: saved_state::restore_text_view,
            },
            // cite: frameworks-base TextView.java#getFreezesText
            MethodSpec {
                name: "getFreezesText",
                proto: "()Z",
                handler: get_freezes_text,
            },
            // cite: frameworks-base TextView.java#setCursorVisible
            MethodSpec {
                name: "setCursorVisible",
                proto: "(Z)V",
                handler: set_cursor_visible,
            },
            // cite: frameworks-base TextView.java#isCursorVisible
            MethodSpec {
                name: "isCursorVisible",
                proto: "()Z",
                handler: is_cursor_visible,
            },
            // cite: frameworks-base TextView.java#setMaxWidth
            MethodSpec {
                name: "setMaxWidth",
                proto: "(I)V",
                handler: set_max_width,
            },
            // cite: frameworks-base TextView.java#getTextSize
            MethodSpec {
                name: "getTextSize",
                proto: "()F",
                handler: get_text_size,
            },
            // cite: frameworks-base TextView.java#setIncludeFontPadding
            MethodSpec {
                name: "setIncludeFontPadding",
                proto: "(Z)V",
                handler: noop_void,
            },
            // cite: frameworks-base TextView.java#setTypeface
            MethodSpec {
                name: "setTypeface",
                proto: "(Landroid/graphics/Typeface;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setTypeface",
                proto: "(Landroid/graphics/Typeface;I)V",
                handler: set_typeface_with_style,
            },
            // cite: frameworks-base TextView.java#setEnabled
            // cite: frameworks-base View.java#setEnabled
            MethodSpec {
                name: "setEnabled",
                proto: "(Z)V",
                handler: set_enabled,
            },
            // cite: frameworks-base TextView.java#setMinWidth
            MethodSpec {
                name: "setMinWidth",
                proto: "(I)V",
                handler: noop_void,
            },
            // cite: frameworks-base TextView.java#setWidth
            MethodSpec {
                name: "setWidth",
                proto: "(I)V",
                handler: set_width,
            },
            // cite: frameworks-base TextView.java#setTextSize
            MethodSpec {
                name: "setTextSize",
                proto: "(IF)V",
                handler: set_text_size_unit,
            },
            // cite: frameworks-base TextView.java#setTextSize
            MethodSpec {
                name: "setTextSize",
                proto: "(F)V",
                handler: set_text_size_sp,
            },
            // cite: frameworks-base TextView.java#setTextColor, getTextColors
            MethodSpec {
                name: "setTextColor",
                proto: "(I)V",
                handler: set_text_color,
            },
            MethodSpec {
                name: "setTextColor",
                proto: "(Landroid/content/res/ColorStateList;)V",
                handler: set_text_color_list,
            },
            MethodSpec {
                name: "getTextColors",
                proto: "()Landroid/content/res/ColorStateList;",
                handler: get_text_colors,
            },
            // cite: frameworks-base TextView.java#getCurrentTextColor
            MethodSpec {
                name: "getCurrentTextColor",
                proto: "()I",
                handler: get_current_text_color,
            },
            // cite: frameworks-base TextView.java#setTextAppearance
            MethodSpec {
                name: "setTextAppearance",
                proto: "(I)V",
                handler: set_text_appearance,
            },
            // cite: frameworks-base TextView.java#setTextAppearance
            MethodSpec {
                name: "setTextAppearance",
                proto: "(Landroid/content/Context;I)V",
                handler: set_text_appearance,
            },
            // cite: frameworks-base TextView.java#setShowSoftInputOnFocus
            MethodSpec {
                name: "setShowSoftInputOnFocus",
                proto: "(Z)V",
                handler: noop_void,
            },
            // cite: frameworks-base TextView.java#setSingleLine, setEllipsize, getEllipsize
            MethodSpec {
                name: "setSingleLine",
                proto: "()V",
                handler: set_single_line,
            },
            MethodSpec {
                name: "setSingleLine",
                proto: "(Z)V",
                handler: set_single_line,
            },
            MethodSpec {
                name: "setEllipsize",
                proto: "(Landroid/text/TextUtils$TruncateAt;)V",
                handler: set_ellipsize,
            },
            MethodSpec {
                name: "getEllipsize",
                proto: "()Landroid/text/TextUtils$TruncateAt;",
                handler: get_ellipsize,
            },
            // cite: frameworks-base TextView.java#setCompoundDrawablesWithIntrinsicBounds
            MethodSpec {
                name: "setCompoundDrawablesWithIntrinsicBounds",
                proto: "(Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;Landroid/graphics/drawable/Drawable;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setCompoundDrawablesWithIntrinsicBounds",
                proto: "(IIII)V",
                handler: noop_void,
            },
            // cite: frameworks-base TextView.java#addTextChangedListener
            MethodSpec {
                name: "addTextChangedListener",
                proto: "(Landroid/text/TextWatcher;)V",
                handler: add_text_changed_listener,
            },
            // cite: frameworks-base TextView.java#setOnEditorActionListener
            MethodSpec {
                name: "setOnEditorActionListener",
                proto: "(Landroid/widget/TextView$OnEditorActionListener;)V",
                handler: set_on_editor_action_listener,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/TextView$OnEditorActionListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base Chronometer.java#Chronometer, init, setBase, getBase, setFormat, getFormat, start, stop, setOnChronometerTickListener, getOnChronometerTickListener, updateText, dispatchChronometerTick
    FrameworkClassSpec {
        descriptor: "Landroid/widget/Chronometer;",
        superclass: Some("Landroid/widget/TextView;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: chronometer_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: chronometer_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
                handler: chronometer_init,
            },
            MethodSpec {
                name: "setBase",
                proto: "(J)V",
                handler: chronometer_set_base,
            },
            MethodSpec {
                name: "getBase",
                proto: "()J",
                handler: chronometer_get_base,
            },
            MethodSpec {
                name: "setFormat",
                proto: "(Ljava/lang/String;)V",
                handler: chronometer_set_format,
            },
            MethodSpec {
                name: "getFormat",
                proto: "()Ljava/lang/String;",
                handler: chronometer_get_format,
            },
            MethodSpec {
                name: "start",
                proto: "()V",
                handler: chronometer_start,
            },
            MethodSpec {
                name: "stop",
                proto: "()V",
                handler: chronometer_stop,
            },
            MethodSpec {
                name: "setOnChronometerTickListener",
                proto: "(Landroid/widget/Chronometer$OnChronometerTickListener;)V",
                handler: chronometer_set_tick_listener,
            },
            MethodSpec {
                name: "getOnChronometerTickListener",
                proto: "()Landroid/widget/Chronometer$OnChronometerTickListener;",
                handler: chronometer_get_tick_listener,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/Chronometer$OnChronometerTickListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn chronometer_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/Chronometer;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

// cite: frameworks-base Chronometer.java#updateText
fn chronometer_update_text(call: &FrameworkCall<'_>, receiver: &DexValue, now: i64) {
    let base = match call.read_field(receiver, &chronometer_field("mBase", "J")) {
        Some(DexValue::Long(v)) => v,
        _ => now,
    };
    let count_down = matches!(
        call.read_field(receiver, &chronometer_field("mCountDown", "Z")),
        Some(DexValue::Int(v)) if v != 0
    );
    let mut seconds = if count_down { base - now } else { now - base } / 1000;
    let negative = seconds < 0;
    if negative {
        seconds = seconds.saturating_neg();
    }
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    let mut formatted = if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    };
    if negative {
        formatted = format!("-{formatted}");
    }
    if let Some(DexValue::String(fmt)) = call.read_field(
        receiver,
        &chronometer_field("mFormat", "Ljava/lang/String;"),
    ) {
        formatted = fmt.replacen("%s", &formatted, 1);
    }
    call.write_field(
        receiver,
        &crate::framework::android::view::impls::helpers::text_view_text_field(),
        DexValue::String(std::rc::Rc::from(formatted)),
    );
}

// cite: frameworks-base Chronometer.java#dispatchChronometerTick
fn chronometer_dispatch_tick(call: &mut FrameworkCall<'_>, receiver: &DexValue) -> Result<()> {
    let Some(listener) = call.read_field(
        receiver,
        &chronometer_field(
            "mOnChronometerTickListener",
            "Landroid/widget/Chronometer$OnChronometerTickListener;",
        ),
    ) else {
        return Ok(());
    };
    if matches!(listener, DexValue::Null) {
        return Ok(());
    }
    let Some(desc) = call.value_class_descriptor(&listener).map(str::to_owned) else {
        return Ok(());
    };
    let method = crate::dex::DexMethodId {
        class_descriptor: desc.clone(),
        name: "onChronometerTick".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/widget/Chronometer;".to_owned()],
        },
    };
    if let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&desc, &method)?
    {
        let _ = call.vm().execute_method(
            None,
            &resolved,
            Some(&[listener, receiver.clone()]),
            call.depth() + 1,
        )?;
    }
    Ok(())
}

// cite: frameworks-base Chronometer.java#Chronometer, init
fn chronometer_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first().cloned() else {
        return Ok(None);
    };
    if let Some(context) = args.get(1).cloned() {
        call.write_field(
            &receiver,
            &DexFieldId {
                class_descriptor: "Landroid/view/View;".to_owned(),
                name: "mContext".to_owned(),
                type_descriptor: "Landroid/content/Context;".to_owned(),
            },
            context,
        );
    }
    let now = call.vm().main_thread_uptime_millis() as i64;
    call.write_field(
        &receiver,
        &chronometer_field("mBase", "J"),
        DexValue::Long(now),
    );
    chronometer_update_text(call, &receiver, now);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Chronometer.java#setBase
fn chronometer_set_base(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, base) = match args {
        [r, DexValue::Long(b)] | [r, DexValue::Long(b), _] => (r.clone(), *b),
        _ => return Ok(None),
    };
    call.write_field(
        &receiver,
        &chronometer_field("mBase", "J"),
        DexValue::Long(base),
    );
    chronometer_dispatch_tick(call, &receiver)?;
    let now = call.vm().main_thread_uptime_millis() as i64;
    chronometer_update_text(call, &receiver, now);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Chronometer.java#getBase
fn chronometer_get_base(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let base = match call.read_field(receiver, &chronometer_field("mBase", "J")) {
        Some(DexValue::Long(v)) => v,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(base))))
}

// cite: frameworks-base Chronometer.java#setFormat
fn chronometer_set_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, fmt]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let fmt = fmt.clone();
    call.write_field(
        &receiver,
        &chronometer_field("mFormat", "Ljava/lang/String;"),
        fmt,
    );
    let now = call.vm().main_thread_uptime_millis() as i64;
    chronometer_update_text(call, &receiver, now);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Chronometer.java#getFormat
fn chronometer_get_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let fmt = call
        .read_field(
            receiver,
            &chronometer_field("mFormat", "Ljava/lang/String;"),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(fmt)))
}

// cite: frameworks-base Chronometer.java#start
fn chronometer_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(
        &receiver,
        &chronometer_field("mStarted", "Z"),
        DexValue::Int(1),
    );
    let now = call.vm().main_thread_uptime_millis() as i64;
    chronometer_update_text(call, &receiver, now);
    chronometer_dispatch_tick(call, &receiver)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Chronometer.java#stop
fn chronometer_stop(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(
        &receiver,
        &chronometer_field("mStarted", "Z"),
        DexValue::Int(0),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Chronometer.java#setOnChronometerTickListener
fn chronometer_set_tick_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, listener]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let listener = listener.clone();
    call.write_field(
        &receiver,
        &chronometer_field(
            "mOnChronometerTickListener",
            "Landroid/widget/Chronometer$OnChronometerTickListener;",
        ),
        listener,
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Chronometer.java#getOnChronometerTickListener
fn chronometer_get_tick_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let listener = call
        .read_field(
            receiver,
            &chronometer_field(
                "mOnChronometerTickListener",
                "Landroid/widget/Chronometer$OnChronometerTickListener;",
            ),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(listener)))
}

// cite: frameworks-base TextView.java#setSingleLine
fn set_single_line(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first().cloned() else {
        return Ok(None);
    };
    let single_line = match args.get(1) {
        Some(DexValue::Int(v)) => *v != 0,
        None => true,
        _ => return Ok(None),
    };
    call.write_field(
        &receiver,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            name: "mSingleLine".to_owned(),
            type_descriptor: "Z".to_owned(),
        },
        DexValue::Int(i32::from(single_line)),
    );
    call.write_field(
        &receiver,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            name: "mMaxLines".to_owned(),
            type_descriptor: "I".to_owned(),
        },
        DexValue::Int(if single_line { 1 } else { i32::MAX }),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#setEllipsize
fn set_ellipsize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, ellipsize]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let ellipsize = ellipsize.clone();
    call.write_field(
        &receiver,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            name: "mEllipsize".to_owned(),
            type_descriptor: "Landroid/text/TextUtils$TruncateAt;".to_owned(),
        },
        ellipsize,
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#getEllipsize
fn get_ellipsize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let value = call
        .read_field(
            receiver,
            &crate::dex::DexFieldId {
                class_descriptor: "Landroid/widget/TextView;".to_owned(),
                name: "mEllipsize".to_owned(),
                type_descriptor: "Landroid/text/TextUtils$TruncateAt;".to_owned(),
            },
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base TextView.java#setGravity
fn set_gravity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "gravity".to_owned(),
    };
    Ok(call
        .vm()
        .write_view_int_field_and_request_layout(invocation, &field)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#getGravity
fn get_gravity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "gravity".to_owned(),
    };
    let gravity = match call.read_field(receiver, &field) {
        Some(DexValue::Int(v)) => v,
        _ => 0x800033,
    };
    Ok(Some(DexExecutionResult::Int(gravity)))
}

fn get_transformation_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let value = call
        .read_field(
            receiver,
            &DexFieldId {
                class_descriptor: "Landroid/widget/TextView;".to_owned(),
                name: "mTransformation".to_owned(),
                type_descriptor: "Landroid/text/method/TransformationMethod;".to_owned(),
            },
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn set_transformation_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, method]) = call.args() else {
        return Ok(None);
    };
    let stored = match method {
        DexValue::Int(0) => DexValue::Null,
        other => other.clone(),
    };
    call.write_field(
        receiver,
        &DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            name: "mTransformation".to_owned(),
            type_descriptor: "Landroid/text/method/TransformationMethod;".to_owned(),
        },
        stored,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn get_filters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let field = DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        name: "mFilters".to_owned(),
        type_descriptor: "[Landroid/text/InputFilter;".to_owned(),
    };
    let value = match call.read_field(receiver, &field) {
        Some(existing) if !matches!(existing, DexValue::Null | DexValue::Int(0)) => existing,
        _ => match call
            .vm()
            .allocate_array("[Landroid/text/InputFilter;".to_owned(), 0)
        {
            Some(array) => array,
            None => return Ok(None),
        },
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

fn set_filters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, filters]) = call.args() else {
        return Ok(None);
    };
    let stored = match filters {
        DexValue::Int(0) => DexValue::Null,
        other => other.clone(),
    };
    call.write_field(
        receiver,
        &DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            name: "mFilters".to_owned(),
            type_descriptor: "[Landroid/text/InputFilter;".to_owned(),
        },
        stored,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn set_text_char_sequence(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(call.vm().set_text_view_text_and_dispatch(
        invocation,
        call.depth(),
    )?))
}

fn set_text_res_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(call.vm().set_text_view_text_resource_and_dispatch(
        invocation,
        call.depth(),
    )?))
}

fn get_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_text_view_text(invocation)
        .map(DexExecutionResult::Value))
}

fn get_paint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(
        crate::framework::android::view::impls::helpers::text_view_get_paint(invocation)
            .map(DexExecutionResult::Value),
    )
}

fn length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(raw) = call.vm().read_text_view_text(invocation) else {
        return Ok(None);
    };
    let Some(text) = call.char_sequence_text(&raw) else {
        return Ok(None);
    };
    let Some(value) = i32::try_from(text.encode_utf16().count()).ok() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn get_selection_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_text_view_selection_start(invocation)
        .map(DexExecutionResult::Int))
}

fn get_selection_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_text_view_selection_end(invocation)
        .map(DexExecutionResult::Int))
}

fn get_freezes_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view]) = call.args() else {
        return Ok(None);
    };
    let freezes = call.read_field(view, &text_view_freezes_text_field());
    Ok(Some(DexExecutionResult::Int(i32::from(
        freezes == Some(DexValue::Int(1)),
    ))))
}

fn set_cursor_visible(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_text_view_cursor_visible(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn is_cursor_visible(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_text_view_cursor_visible(invocation)
        .map(DexExecutionResult::Int))
}

fn set_enabled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(
            invocation,
            &crate::framework::android::view::impls::helpers::view_enabled_field(),
        )
        .map(|()| DexExecutionResult::Void))
}

fn set_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field_and_request_layout(
            invocation,
            &crate::framework::android::view::impls::helpers::text_view_width_field(),
        )
        .map(|()| DexExecutionResult::Void))
}

fn set_max_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view, width @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        view,
        &DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            name: "mMaxWidth".to_owned(),
            type_descriptor: "I".to_owned(),
        },
        width.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn get_text_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view]) = call.args() else {
        return Ok(None);
    };
    Ok(match call.read_field(view, &text_view_text_size_field()) {
        Some(size @ DexValue::Float(_)) => Some(DexExecutionResult::Value(size)),
        _ => None,
    })
}

fn set_text_size_unit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_text_view_text_size(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_text_size_sp(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 2 {
        return Ok(None);
    }
    const COMPLEX_UNIT_SP: i32 = 2;
    let sp_invocation = DexInvocation {
        arguments: smallvec::smallvec![
            invocation.arguments[0].clone(),
            DexValue::Int(COMPLEX_UNIT_SP),
            invocation.arguments[1].clone(),
        ],
        ..invocation.clone()
    };
    Ok(call
        .vm()
        .write_text_view_text_size(&sp_invocation)
        .map(|()| DexExecutionResult::Void))
}

pub(crate) fn text_view_text_color_list_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        name: "mTextColor".to_owned(),
    }
}

fn set_text_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(()) = call.vm().write_text_view_text_color(invocation) else {
        return Ok(None);
    };
    if let (Some(receiver), Some(DexValue::Int(color))) =
        (invocation.arguments.first(), invocation.arguments.get(1))
    {
        let csl_inv = DexInvocation {
            arguments: smallvec::smallvec![DexValue::Int(*color)],
            ..invocation.clone()
        };
        if let Some(csl) = call.vm().color_state_list_value_of(&csl_inv) {
            call.write_field(receiver, &text_view_text_color_list_field(), csl);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#setTextColor
fn set_text_color_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, colors]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let colors = colors.clone();
    if matches!(colors, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.write_field(&receiver, &text_view_text_color_list_field(), colors);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#getTextColors, TextView
fn get_text_colors(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if let Some(csl) = call.read_field(receiver, &text_view_text_color_list_field()) {
        if !matches!(csl, DexValue::Null | DexValue::Int(0)) {
            return Ok(Some(DexExecutionResult::Value(csl)));
        }
    }
    let color = match call.read_field(
        receiver,
        &DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "textColor".to_owned(),
        },
    ) {
        Some(DexValue::Int(color)) => color,
        _ => 0xff00_0000_u32 as i32,
    };
    let csl_inv = DexInvocation {
        arguments: smallvec::smallvec![DexValue::Int(color)],
        ..invocation.clone()
    };
    let Some(csl) = call.vm().color_state_list_value_of(&csl_inv) else {
        return Ok(None);
    };
    call.write_field(receiver, &text_view_text_color_list_field(), csl.clone());
    Ok(Some(DexExecutionResult::Value(csl)))
}

// cite: frameworks-base View.java#getDrawableState, PFLAG_DRAWABLE_STATE_DIRTY, ENABLED_STATE_SET
// cite: frameworks-base ColorStateList.java#getColorForState
fn color_for_view_state(
    call: &mut FrameworkCall<'_>,
    view: &DexValue,
    colors: DexValue,
    default_color: i32,
) -> Result<Option<DexExecutionResult>> {
    const STATE_ENABLED: i32 = 0x0101_009e;
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let enabled_inv = DexInvocation {
        arguments: smallvec::smallvec![view.clone()],
        ..invocation.clone()
    };
    let enabled = call.vm().read_view_bool_field(
        &enabled_inv,
        &crate::framework::android::view::impls::helpers::view_enabled_field(),
        1,
    );
    let state = if enabled == Some(0) {
        Vec::new()
    } else {
        vec![STATE_ENABLED]
    };
    crate::framework::android::content::res::color_state_list::color_for_state(
        call,
        &colors,
        Some(state),
        default_color,
    )
}

// cite: frameworks-base TextView.java#getCurrentTextColor, updateTextColors
fn get_current_text_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if let Some(colors) = call.read_field(&receiver, &text_view_text_color_list_field()) {
        if matches!(colors, DexValue::Null | DexValue::Int(0)) {
            return Ok(None);
        }
        let state_specs = DexFieldId {
            class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
            type_descriptor: "[[I".to_owned(),
            name: "mStateSpecs".to_owned(),
        };
        let Some(invocation) = call.invocation() else {
            return Ok(None);
        };
        let colors_for_state = colors.clone();
        let default_color_inv = DexInvocation {
            arguments: smallvec::smallvec![colors.clone()],
            ..invocation.clone()
        };
        let Some(default_color) = call
            .vm()
            .color_state_list_get_default_color(&default_color_inv)
        else {
            return Ok(None);
        };
        if !call
            .read_field(&colors, &state_specs)
            .is_some_and(|specs| !matches!(specs, DexValue::Null | DexValue::Int(0)))
        {
            return Ok(Some(DexExecutionResult::Int(default_color)));
        }
        return color_for_view_state(call, &receiver, colors_for_state, default_color);
    }
    let color = call.read_field(
        &receiver,
        &DexFieldId {
            class_descriptor: "Landroid/widget/TextView;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "textColor".to_owned(),
        },
    );
    Ok(match color {
        Some(DexValue::Int(color)) => Some(DexExecutionResult::Int(color)),
        _ => None,
    })
}

fn set_text_appearance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(()) = call.vm().write_text_view_text_appearance(invocation) else {
        return Ok(None);
    };
    if let (Some(receiver), Some(DexValue::Int(style_id))) =
        (invocation.arguments.first(), invocation.arguments.last())
    {
        if let Some(colors) = call.vm().text_appearance_text_colors(*style_id as u32)? {
            call.write_field(receiver, &text_view_text_color_list_field(), colors);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn add_text_changed_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_text_view_text_watcher(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_editor_action_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_listener_field(
            invocation,
            "Landroid/widget/TextView;",
            "Landroid/widget/TextView$OnEditorActionListener;",
            "onEditorActionListener",
        )
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#setInputType
fn set_input_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(input_type)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, input_type) = (receiver.clone(), *input_type);
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/widget/TextView;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mInputType".to_owned(),
    };
    call.write_field(&receiver, &field, DexValue::Int(input_type));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base TextView.java#setTypeface
fn set_typeface_with_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(match call.arg(2) {
        Some(DexValue::Int(style)) if *style <= 0 => Some(DexExecutionResult::Void),
        _ => None,
    })
}
