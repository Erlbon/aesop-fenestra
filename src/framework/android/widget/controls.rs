use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::adapter_view_selected_position_field;
use crate::framework::android::view::saved_state;
use crate::framework::android::view::view::create_checkable_drawable_state;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base Checkable.java#Checkable, setChecked, isChecked, toggle
// cite: frameworks-base CompoundButton.java#CompoundButton, isChecked, setChecked, toggle, setOnCheckedChangeListener, OnCheckedChangeListener, setStateDescription
// cite: frameworks-base CheckBox.java#CheckBox
// cite: frameworks-base RadioButton.java#RadioButton
// cite: frameworks-base RadioGroup.java#RadioGroup, setOnCheckedChangeListener, OnCheckedChangeListener, getCheckedRadioButtonId, check, clearCheck
// cite: frameworks-base ProgressBar.java#ProgressBar, getProgress, setProgress, getMax, setMax
// cite: frameworks-base AbsSeekBar.java#AbsSeekBar
// cite: frameworks-base SeekBar.java#SeekBar, setOnSeekBarChangeListener, OnSeekBarChangeListener
// cite: frameworks-base AbsSpinner.java#AbsSpinner, setAdapter, setSelection
// cite: frameworks-base Spinner.java#Spinner, setAdapter
// cite: frameworks-base Toast.java#Toast, makeText, show, cancel, LENGTH_SHORT, LENGTH_LONG
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/Checkable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "setChecked",
                proto: "(Z)V",
                handler: compound_set_checked,
            },
            MethodSpec {
                name: "isChecked",
                proto: "()Z",
                handler: compound_is_checked,
            },
            MethodSpec {
                name: "toggle",
                proto: "()V",
                handler: compound_toggle,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/CompoundButton$OnCheckedChangeListener;",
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
        descriptor: "Landroid/widget/CompoundButton;",
        superclass: Some("Landroid/widget/Button;"),
        interfaces: &["Landroid/widget/Checkable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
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
            MethodSpec {
                name: "isChecked",
                proto: "()Z",
                handler: compound_is_checked,
            },
            MethodSpec {
                name: "setChecked",
                proto: "(Z)V",
                handler: compound_set_checked,
            },
            MethodSpec {
                name: "toggle",
                proto: "()V",
                handler: compound_toggle,
            },
            MethodSpec {
                name: "onCreateDrawableState",
                proto: "(I)[I",
                handler: compound_on_create_drawable_state,
            },
            MethodSpec {
                name: "setOnCheckedChangeListener",
                proto: "(Landroid/widget/CompoundButton$OnCheckedChangeListener;)V",
                handler: compound_set_listener,
            },
            MethodSpec {
                name: "setStateDescription",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: noop_void,
            },
            // cite: frameworks-base CompoundButton.java#onSaveInstanceState, onRestoreInstanceState
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "()Landroid/os/Parcelable;",
                handler: saved_state::save_compound_button,
            },
            MethodSpec {
                name: "onRestoreInstanceState",
                proto: "(Landroid/os/Parcelable;)V",
                handler: saved_state::restore_compound_button,
            },
        ],
    },
    // cite: frameworks-base CheckedTextView.java#CheckedTextView, setChecked, isChecked, toggle
    FrameworkClassSpec {
        descriptor: "Landroid/widget/CheckedTextView;",
        superclass: Some("Landroid/widget/TextView;"),
        interfaces: &["Landroid/widget/Checkable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "setChecked",
                proto: "(Z)V",
                handler: checked_text_view_set_checked,
            },
            MethodSpec {
                name: "isChecked",
                proto: "()Z",
                handler: checked_text_view_is_checked,
            },
            MethodSpec {
                name: "toggle",
                proto: "()V",
                handler: checked_text_view_toggle,
            },
            MethodSpec {
                name: "onCreateDrawableState",
                proto: "(I)[I",
                handler: checked_text_view_on_create_drawable_state,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/CheckBox;",
        superclass: Some("Landroid/widget/CompoundButton;"),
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
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/RadioButton;",
        superclass: Some("Landroid/widget/CompoundButton;"),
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
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/RadioGroup$OnCheckedChangeListener;",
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
        descriptor: "Landroid/widget/RadioGroup;",
        superclass: Some("Landroid/widget/LinearLayout;"),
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
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setOnCheckedChangeListener",
                proto: "(Landroid/widget/RadioGroup$OnCheckedChangeListener;)V",
                handler: radio_group_set_listener,
            },
            MethodSpec {
                name: "getCheckedRadioButtonId",
                proto: "()I",
                handler: radio_group_get_checked_id,
            },
            MethodSpec {
                name: "check",
                proto: "(I)V",
                handler: radio_group_check,
            },
            MethodSpec {
                name: "clearCheck",
                proto: "()V",
                handler: radio_group_clear_check,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/ProgressBar;",
        superclass: Some("Landroid/view/View;"),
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
            MethodSpec {
                name: "getProgress",
                proto: "()I",
                handler: progress_bar_get_progress,
            },
            MethodSpec {
                name: "setProgress",
                proto: "(I)V",
                handler: progress_bar_set_progress,
            },
            MethodSpec {
                name: "getMax",
                proto: "()I",
                handler: progress_bar_get_max,
            },
            MethodSpec {
                name: "setMax",
                proto: "(I)V",
                handler: progress_bar_set_max,
            },
            // cite: frameworks-base ProgressBar.java#onSaveInstanceState, onRestoreInstanceState
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "()Landroid/os/Parcelable;",
                handler: saved_state::save_progress_bar,
            },
            MethodSpec {
                name: "onRestoreInstanceState",
                proto: "(Landroid/os/Parcelable;)V",
                handler: saved_state::restore_progress_bar,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/AbsSeekBar;",
        superclass: Some("Landroid/widget/ProgressBar;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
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
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/SeekBar$OnSeekBarChangeListener;",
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
        descriptor: "Landroid/widget/SeekBar;",
        superclass: Some("Landroid/widget/AbsSeekBar;"),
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
            MethodSpec {
                name: "setOnSeekBarChangeListener",
                proto: "(Landroid/widget/SeekBar$OnSeekBarChangeListener;)V",
                handler: seek_bar_set_listener,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/AbsSpinner;",
        superclass: Some("Landroid/widget/AdapterView;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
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
            MethodSpec {
                name: "setAdapter",
                proto: "(Landroid/widget/SpinnerAdapter;)V",
                handler: spinner_set_adapter,
            },
            MethodSpec {
                name: "setSelection",
                proto: "(I)V",
                handler: spinner_set_selection,
            },
            // cite: frameworks-base AbsSpinner.java#onSaveInstanceState, onRestoreInstanceState
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "()Landroid/os/Parcelable;",
                handler: saved_state::save_spinner,
            },
            MethodSpec {
                name: "onRestoreInstanceState",
                proto: "(Landroid/os/Parcelable;)V",
                handler: saved_state::restore_spinner,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/Spinner;",
        superclass: Some("Landroid/widget/AbsSpinner;"),
        interfaces: &["Landroid/content/DialogInterface$OnClickListener;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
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
            MethodSpec {
                name: "setAdapter",
                proto: "(Landroid/widget/SpinnerAdapter;)V",
                handler: spinner_set_adapter,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/Toast;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "LENGTH_SHORT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "LENGTH_LONG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Toast.java#makeText, show, cancel, setText, setDuration, getDuration, setGravity, getGravity, getXOffset, getYOffset, setView, getView
            MethodSpec {
                name: "makeText",
                proto: "(Landroid/content/Context;Ljava/lang/CharSequence;I)Landroid/widget/Toast;",
                handler: toast_make_text,
            },
            MethodSpec {
                name: "makeText",
                proto: "(Landroid/content/Context;II)Landroid/widget/Toast;",
                handler: toast_make_text_res,
            },
            MethodSpec {
                name: "show",
                proto: "()V",
                handler: toast_show,
            },
            MethodSpec {
                name: "cancel",
                proto: "()V",
                handler: toast_cancel,
            },
            MethodSpec {
                name: "setText",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: toast_set_text,
            },
            MethodSpec {
                name: "setText",
                proto: "(I)V",
                handler: toast_set_text_res,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(I)V",
                handler: toast_set_duration,
            },
            MethodSpec {
                name: "getDuration",
                proto: "()I",
                handler: toast_get_duration,
            },
            MethodSpec {
                name: "setGravity",
                proto: "(III)V",
                handler: toast_set_gravity,
            },
            MethodSpec {
                name: "getGravity",
                proto: "()I",
                handler: toast_get_gravity,
            },
            MethodSpec {
                name: "getXOffset",
                proto: "()I",
                handler: toast_get_x_offset,
            },
            MethodSpec {
                name: "getYOffset",
                proto: "()I",
                handler: toast_get_y_offset,
            },
            MethodSpec {
                name: "setView",
                proto: "(Landroid/view/View;)V",
                handler: toast_set_view,
            },
            MethodSpec {
                name: "getView",
                proto: "()Landroid/view/View;",
                handler: toast_get_view,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn compound_checked_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/CompoundButton;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "mChecked".to_owned(),
    }
}

fn checked_text_view_checked(call: &FrameworkCall<'_>, receiver: &DexValue) -> bool {
    matches!(
        call.read_field(receiver, &checked_text_view_checked_field()),
        Some(DexValue::Int(value)) if value != 0
    )
}

fn checked_text_view_set_checked(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(checked)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, checked) = (receiver.clone(), i32::from(*checked != 0));
    call.write_field(
        &receiver,
        &checked_text_view_checked_field(),
        DexValue::Int(checked),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn checked_text_view_is_checked(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let checked = checked_text_view_checked(call, receiver);
    Ok(Some(DexExecutionResult::Int(i32::from(checked))))
}

// cite: frameworks-base CheckedTextView.java#onCreateDrawableState
fn checked_text_view_on_create_drawable_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(extra_space)]) = call.args() else {
        return Ok(None);
    };
    let checked = checked_text_view_checked(call, receiver);
    let states = create_checkable_drawable_state(call, receiver, *extra_space, checked);
    Ok(Some(DexExecutionResult::Value(states)))
}

fn checked_text_view_toggle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let toggled = i32::from(!checked_text_view_checked(call, &receiver));
    call.write_field(
        &receiver,
        &checked_text_view_checked_field(),
        DexValue::Int(toggled),
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn checked_text_view_checked_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/CheckedTextView;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "mChecked".to_owned(),
    }
}

fn compound_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/CompoundButton;".to_owned(),
        type_descriptor: "Landroid/widget/CompoundButton$OnCheckedChangeListener;".to_owned(),
        name: "mOnCheckedChangeListener".to_owned(),
    }
}

// cite: frameworks-base CompoundButton.java#onCreateDrawableState
fn compound_on_create_drawable_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(extra_space)]) = call.args() else {
        return Ok(None);
    };
    let checked = matches!(
        call.read_field(receiver, &compound_checked_field()),
        Some(DexValue::Int(value)) if value != 0
    );
    let states = create_checkable_drawable_state(call, receiver, *extra_space, checked);
    Ok(Some(DexExecutionResult::Value(states)))
}

fn compound_is_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let checked = match call
        .vm()
        .read_stored_instance_field(receiver, &compound_checked_field())
    {
        Some(DexValue::Int(value)) if value != 0 => 1,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(checked)))
}

fn compound_set_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let receiver = args[0].clone();
    let DexValue::Int(checked_raw) = args[1] else {
        return Ok(None);
    };
    let checked = if checked_raw != 0 { 1 } else { 0 };
    let previous = match call
        .vm()
        .read_stored_instance_field(&receiver, &compound_checked_field())
    {
        Some(DexValue::Int(value)) if value != 0 => 1,
        _ => 0,
    };
    call.vm().write_stored_instance_field(
        &receiver,
        &compound_checked_field(),
        DexValue::Int(checked),
    );
    if previous != checked {
        if let Some(listener) = call
            .vm()
            .read_stored_instance_field(&receiver, &compound_listener_field())
        {
            if let Some(class_descriptor) = call.value_class_descriptor(&listener) {
                let method = DexMethodId {
                    class_descriptor: class_descriptor.to_owned(),
                    name: "onCheckedChanged".to_owned(),
                    proto: DexProto {
                        shorty: "VLZ".to_owned(),
                        return_type: "V".to_owned(),
                        parameters: vec![
                            "Landroid/widget/CompoundButton;".to_owned(),
                            "Z".to_owned(),
                        ],
                    },
                };
                if let Some(resolved) = call
                    .vm()
                    .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
                {
                    let depth = call.depth();
                    let _ = call.vm().execute_method(
                        None,
                        &resolved,
                        Some(&[listener, receiver, DexValue::Int(checked)]),
                        depth + 1,
                    )?;
                }
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn compound_toggle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first().cloned() else {
        return Ok(None);
    };
    let current = match call
        .vm()
        .read_stored_instance_field(&receiver, &compound_checked_field())
    {
        Some(DexValue::Int(value)) if value != 0 => 1,
        _ => 0,
    };
    let toggled = if current == 0 { 1 } else { 0 };
    call.vm().write_stored_instance_field(
        &receiver,
        &compound_checked_field(),
        DexValue::Int(toggled),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn compound_set_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    call.vm()
        .write_stored_instance_field(&args[0], &compound_listener_field(), args[1].clone());
    Ok(Some(DexExecutionResult::Void))
}

fn radio_group_checked_id_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/RadioGroup;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mCheckedId".to_owned(),
    }
}

fn radio_group_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/RadioGroup;".to_owned(),
        type_descriptor: "Landroid/widget/RadioGroup$OnCheckedChangeListener;".to_owned(),
        name: "mOnCheckedChangeListener".to_owned(),
    }
}

fn radio_group_set_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    call.vm()
        .write_stored_instance_field(&args[0], &radio_group_listener_field(), args[1].clone());
    Ok(Some(DexExecutionResult::Void))
}

fn radio_group_get_checked_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let checked_id = match call
        .vm()
        .read_stored_instance_field(receiver, &radio_group_checked_id_field())
    {
        Some(DexValue::Int(id)) => id,
        _ => -1,
    };
    Ok(Some(DexExecutionResult::Int(checked_id)))
}

fn radio_group_check(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(id) = args[1] else {
        return Ok(None);
    };
    call.vm().write_stored_instance_field(
        &args[0],
        &radio_group_checked_id_field(),
        DexValue::Int(id),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn radio_group_clear_check(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    call.vm().write_stored_instance_field(
        receiver,
        &radio_group_checked_id_field(),
        DexValue::Int(-1),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn progress_bar_progress_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ProgressBar;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mProgress".to_owned(),
    }
}

fn progress_bar_max_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ProgressBar;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mMax".to_owned(),
    }
}

fn progress_bar_get_progress(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let progress = match call
        .vm()
        .read_stored_instance_field(receiver, &progress_bar_progress_field())
    {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(progress)))
}

fn progress_bar_set_progress(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(progress) = args[1] else {
        return Ok(None);
    };
    call.vm().write_stored_instance_field(
        &args[0],
        &progress_bar_progress_field(),
        DexValue::Int(progress),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn progress_bar_get_max(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let max = match call
        .vm()
        .read_stored_instance_field(receiver, &progress_bar_max_field())
    {
        Some(DexValue::Int(value)) => value,
        _ => 100,
    };
    Ok(Some(DexExecutionResult::Int(max)))
}

fn progress_bar_set_max(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(max) = args[1] else {
        return Ok(None);
    };
    call.vm()
        .write_stored_instance_field(&args[0], &progress_bar_max_field(), DexValue::Int(max));
    Ok(Some(DexExecutionResult::Void))
}

fn seek_bar_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/SeekBar;".to_owned(),
        type_descriptor: "Landroid/widget/SeekBar$OnSeekBarChangeListener;".to_owned(),
        name: "mOnSeekBarChangeListener".to_owned(),
    }
}

fn seek_bar_set_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    call.vm()
        .write_stored_instance_field(&args[0], &seek_bar_listener_field(), args[1].clone());
    Ok(Some(DexExecutionResult::Void))
}

fn spinner_set_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [spinner, _] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    if call.vm().write_adapter_view_adapter(invocation).is_none() {
        return Ok(None);
    }
    call.write_field(
        spinner,
        &adapter_view_selected_position_field(),
        DexValue::Int(0),
    );
    call.vm()
        .show_spinner_selection(spinner, call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Void))
}

fn spinner_set_selection(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .write_adapter_view_selected_position(invocation)
        .is_none()
    {
        return Ok(None);
    }
    if let Some(spinner) = invocation.arguments.first() {
        call.vm()
            .show_spinner_selection(spinner, call.depth() + 1)?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn toast_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/Toast;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn toast_init_common(call: &mut FrameworkCall<'_>, text: String, duration: i32) -> DexValue {
    let toast = call
        .vm()
        .allocate_object("Landroid/widget/Toast;".to_owned());
    call.write_field(
        &toast,
        &toast_field("mText", "Ljava/lang/String;"),
        DexValue::String(std::rc::Rc::from(text)),
    );
    call.write_field(
        &toast,
        &toast_field("mDuration", "I"),
        DexValue::Int(duration),
    );
    call.write_field(
        &toast,
        &toast_field("mGravity", "I"),
        DexValue::Int(
            crate::window_manager::GRAVITY_BOTTOM
                | crate::window_manager::GRAVITY_CENTER_HORIZONTAL,
        ),
    );
    call.write_field(&toast, &toast_field("mXOffset", "I"), DexValue::Int(0));
    call.write_field(&toast, &toast_field("mYOffset", "I"), DexValue::Int(64));
    toast
}

fn toast_make_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let text = args
        .get(1)
        .and_then(|v| call.vm().char_sequence_text(v))
        .unwrap_or_default();
    let duration = match args.get(2) {
        Some(DexValue::Int(d)) => *d,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Value(toast_init_common(
        call, text, duration,
    ))))
}

fn toast_make_text_res(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let text = match args.get(1) {
        Some(DexValue::Int(res_id)) if *res_id > 0 => call
            .vm()
            .resolve_string_resource_text(*res_id as u32)
            .ok()
            .flatten()
            .unwrap_or_default(),
        _ => String::new(),
    };
    let duration = match args.get(2) {
        Some(DexValue::Int(d)) => *d,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Value(toast_init_common(
        call, text, duration,
    ))))
}

fn toast_set_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let text = call.vm().char_sequence_text(&args[1]).unwrap_or_default();
    call.write_field(
        &args[0],
        &toast_field("mText", "Ljava/lang/String;"),
        DexValue::String(std::rc::Rc::from(text)),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn toast_set_text_res(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(res_id) = args[1] else {
        return Ok(None);
    };
    let text = if res_id > 0 {
        call.vm()
            .resolve_string_resource_text(res_id as u32)
            .ok()
            .flatten()
            .unwrap_or_default()
    } else {
        String::new()
    };
    call.write_field(
        &args[0],
        &toast_field("mText", "Ljava/lang/String;"),
        DexValue::String(std::rc::Rc::from(text)),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn toast_set_duration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(duration) = args[1] else {
        return Ok(None);
    };
    call.write_field(
        &args[0],
        &toast_field("mDuration", "I"),
        DexValue::Int(duration),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn toast_get_duration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let value = match call.read_field(&args[0], &toast_field("mDuration", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn toast_set_gravity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let (DexValue::Int(gravity), DexValue::Int(x_off), DexValue::Int(y_off)) =
        (&args[1], &args[2], &args[3])
    else {
        return Ok(None);
    };
    call.write_field(
        &args[0],
        &toast_field("mGravity", "I"),
        DexValue::Int(*gravity),
    );
    call.write_field(
        &args[0],
        &toast_field("mXOffset", "I"),
        DexValue::Int(*x_off),
    );
    call.write_field(
        &args[0],
        &toast_field("mYOffset", "I"),
        DexValue::Int(*y_off),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn toast_get_gravity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let value = match call.read_field(&args[0], &toast_field("mGravity", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => {
            crate::window_manager::GRAVITY_BOTTOM | crate::window_manager::GRAVITY_CENTER_HORIZONTAL
        }
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn toast_get_x_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let value = match call.read_field(&args[0], &toast_field("mXOffset", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn toast_get_y_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let value = match call.read_field(&args[0], &toast_field("mYOffset", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 64,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn toast_set_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let view = if matches!(args[1], DexValue::Null | DexValue::Int(0)) {
        DexValue::Null
    } else if call.value_is_object_like(&args[1]) {
        args[1].clone()
    } else {
        return Ok(None);
    };
    call.write_field(
        &args[0],
        &toast_field("mNextView", "Landroid/view/View;"),
        view,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn toast_get_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let view = call
        .read_field(&args[0], &toast_field("mNextView", "Landroid/view/View;"))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(view)))
}

// cite: frameworks-base Toast.java#show, LENGTH_SHORT, LENGTH_LONG
fn toast_show(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let toast = &args[0];
    let toast_key = call.value_identity_key(toast);
    let text = match call.read_field(toast, &toast_field("mText", "Ljava/lang/String;")) {
        Some(DexValue::String(s)) => s.to_string(),
        _ => String::new(),
    };
    let duration_ms = match call.read_field(toast, &toast_field("mDuration", "I")) {
        Some(DexValue::Int(1)) => crate::window_manager::TOAST_LONG_DURATION_MS,
        _ => crate::window_manager::TOAST_SHORT_DURATION_MS,
    };
    let gravity = match call.read_field(toast, &toast_field("mGravity", "I")) {
        Some(DexValue::Int(g)) => g,
        _ => {
            crate::window_manager::GRAVITY_BOTTOM | crate::window_manager::GRAVITY_CENTER_HORIZONTAL
        }
    };
    let x_offset = match call.read_field(toast, &toast_field("mXOffset", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    let y_offset = match call.read_field(toast, &toast_field("mYOffset", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 64,
    };
    let custom_view = call
        .read_field(toast, &toast_field("mNextView", "Landroid/view/View;"))
        .filter(|v| call.value_is_object_like(v));
    let root_view_key = custom_view.as_ref().map(|v| call.value_identity_key(v));

    let mut params = crate::framework::state::WindowLayoutParams::default();
    params.window_type = crate::window_manager::TYPE_TOAST;
    params.flags = crate::window_manager::FLAG_NOT_FOCUSABLE
        | crate::window_manager::FLAG_NOT_TOUCHABLE
        | crate::window_manager::FLAG_KEEP_SCREEN_ON;
    params.width = crate::window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
    params.height = crate::window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
    params.gravity = gravity;
    params.x = x_offset;
    params.y = y_offset;

    let display_size = call.display_size();
    let now_nanos = call.vm().current_monotonic_time_nanos();
    let owner_activity_key = call
        .vm()
        .active_activity_receiver()
        .map(|receiver| call.value_identity_key(&receiver));
    let est_w = ((text.chars().count() as u32) * 9 + 40)
        .clamp(120, display_size.width().saturating_sub(32).max(120));
    let est_h = 44u32;
    {
        let mut window_state = call.vm().framework().window.borrow_mut();
        window_state.set_display_size(display_size.width(), display_size.height());
        window_state.add_or_update_window(crate::window_manager::WindowRegistration {
            key: toast_key.clone(),
            token_key: toast_key,
            parent_token_key: None,
            owner_activity_key,
            kind: crate::framework::state::WindowKind::Toast,
            layout_params: params,
            measured_size: Some((est_w, est_h)),
            root_view: custom_view,
            root_view_key,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: Some(crate::framework::state::WindowToastContent {
                text,
                duration_ms,
                shown_at_nanos: now_nanos,
            }),
            cancel_on_touch_outside: false,
            cancelable: false,
        });
    }
    call.vm()
        .framework()
        .view
        .borrow_mut()
        .request_draw_traversal();
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Toast.java#cancel
fn toast_cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let toast_key = call.value_identity_key(&args[0]);
    call.vm()
        .framework()
        .window
        .borrow_mut()
        .remove_window(&toast_key);
    call.vm()
        .framework()
        .view
        .borrow_mut()
        .request_draw_traversal();
    Ok(Some(DexExecutionResult::Void))
}
