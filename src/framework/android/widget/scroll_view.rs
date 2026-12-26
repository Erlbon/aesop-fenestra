use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::saved_state;
use crate::framework::helpers::map_identity_key;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base ScrollView.java#ScrollView
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/widget/ScrollView;",
    superclass: Some("Landroid/widget/FrameLayout;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base ScrollView.java#ScrollView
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
        // cite: frameworks-base ScrollView.java#shouldDelayChildPressedState
        MethodSpec {
            name: "shouldDelayChildPressedState",
            proto: "()Z",
            handler: should_delay_child_pressed_state,
        },
        // cite: frameworks-base ScrollView.java#smoothScrollBy, smoothScrollTo, fullScroll, onGenericMotionEvent
        MethodSpec {
            name: "smoothScrollBy",
            proto: "(II)V",
            handler: smooth_scroll_by,
        },
        MethodSpec {
            name: "smoothScrollTo",
            proto: "(II)V",
            handler: smooth_scroll_to,
        },
        MethodSpec {
            name: "fullScroll",
            proto: "(I)Z",
            handler: full_scroll,
        },
        MethodSpec {
            name: "onGenericMotionEvent",
            proto: "(Landroid/view/MotionEvent;)Z",
            handler: on_generic_motion_event,
        },
        // cite: frameworks-base ScrollView.java#onSaveInstanceState, onRestoreInstanceState
        MethodSpec {
            name: "onSaveInstanceState",
            proto: "()Landroid/os/Parcelable;",
            handler: saved_state::save_scroll_view,
        },
        MethodSpec {
            name: "onRestoreInstanceState",
            proto: "(Landroid/os/Parcelable;)V",
            handler: saved_state::restore_scroll_view,
        },
    ],
}];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn should_delay_child_pressed_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn smooth_scroll_by(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 3 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let (DexValue::Int(dx), DexValue::Int(dy)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let key = map_identity_key(&args[0]);
    let mut input = call.vm().framework().input.borrow_mut();
    let entry = input.view_scroll_offsets.entry(key).or_insert((0, 0));
    entry.0 = entry.0.saturating_add(*dx).max(0);
    entry.1 = entry.1.saturating_add(*dy).max(0);
    Ok(Some(DexExecutionResult::Void))
}

fn smooth_scroll_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 3 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let (DexValue::Int(x), DexValue::Int(y)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let key = map_identity_key(&args[0]);
    call.vm()
        .framework()
        .input
        .borrow_mut()
        .view_scroll_offsets
        .insert(key, ((*x).max(0), (*y).max(0)));
    Ok(Some(DexExecutionResult::Void))
}

fn full_scroll(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(direction) = args[1] else {
        return Ok(None);
    };
    let key = map_identity_key(&args[0]);
    let mut input = call.vm().framework().input.borrow_mut();
    let entry = input.view_scroll_offsets.entry(key).or_insert((0, 0));
    if direction == 33 {
        entry.1 = 0;
    } else if direction == 130 {
        entry.1 = entry.1.saturating_add(1000);
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn on_generic_motion_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let handled = crate::input_dispatcher::builtin_view_on_generic_motion_event(
        call.vm(),
        &args[0],
        &args[1],
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
}
