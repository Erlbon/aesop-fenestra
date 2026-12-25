use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::animation::engine;
use crate::framework::state::{AnimatorKind, AnimatorState, ViewPropertyTarget};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const CLASS: &str = "Landroid/view/ViewPropertyAnimator;";

// cite: frameworks-base ViewPropertyAnimator.java#ViewPropertyAnimator, alpha, translationX, translationY, scaleX, scaleY, rotation, setDuration, setStartDelay, setInterpolator, setListener, withStartAction, withEndAction, start, cancel
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: CLASS,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "alpha",
            proto: "(F)Landroid/view/ViewPropertyAnimator;",
            handler: alpha,
        },
        MethodSpec {
            name: "translationX",
            proto: "(F)Landroid/view/ViewPropertyAnimator;",
            handler: translation_x,
        },
        MethodSpec {
            name: "translationY",
            proto: "(F)Landroid/view/ViewPropertyAnimator;",
            handler: translation_y,
        },
        MethodSpec {
            name: "scaleX",
            proto: "(F)Landroid/view/ViewPropertyAnimator;",
            handler: scale_x,
        },
        MethodSpec {
            name: "scaleY",
            proto: "(F)Landroid/view/ViewPropertyAnimator;",
            handler: scale_y,
        },
        MethodSpec {
            name: "rotation",
            proto: "(F)Landroid/view/ViewPropertyAnimator;",
            handler: rotation,
        },
        MethodSpec {
            name: "setDuration",
            proto: "(J)Landroid/view/ViewPropertyAnimator;",
            handler: set_duration,
        },
        MethodSpec {
            name: "setStartDelay",
            proto: "(J)Landroid/view/ViewPropertyAnimator;",
            handler: set_start_delay,
        },
        MethodSpec {
            name: "setInterpolator",
            proto: "(Landroid/animation/TimeInterpolator;)Landroid/view/ViewPropertyAnimator;",
            handler: set_interpolator,
        },
        MethodSpec {
            name: "setListener",
            proto:
                "(Landroid/animation/Animator$AnimatorListener;)Landroid/view/ViewPropertyAnimator;",
            handler: set_listener,
        },
        MethodSpec {
            name: "withStartAction",
            proto: "(Ljava/lang/Runnable;)Landroid/view/ViewPropertyAnimator;",
            handler: with_start_action,
        },
        MethodSpec {
            name: "withEndAction",
            proto: "(Ljava/lang/Runnable;)Landroid/view/ViewPropertyAnimator;",
            handler: with_end_action,
        },
        MethodSpec {
            name: "start",
            proto: "()V",
            handler: engine::start,
        },
        MethodSpec {
            name: "cancel",
            proto: "()V",
            handler: cancel,
        },
        MethodSpec {
            name: "doFrame",
            proto: "(J)V",
            handler: engine::do_frame,
        },
    ],
}];

fn view_animator_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "mAnimator".to_owned(),
        type_descriptor: CLASS.to_owned(),
    }
}

// cite: frameworks-base View.java#animate
pub(crate) fn view_animate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(view) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let existing = call
        .read_field(&view, &view_animator_field())
        .filter(|value| call.value_is_object_like(value));
    let animator = match existing {
        Some(animator) => animator,
        None => {
            let kind = AnimatorKind::ViewProperty {
                view: view.clone(),
                targets: Vec::new(),
            };
            let animator = engine::new_animator(call, CLASS, kind, Vec::new(), false);
            call.write_field(&view, &view_animator_field(), animator.clone());
            animator
        }
    };
    Ok(Some(DexExecutionResult::Value(animator)))
}

// cite: frameworks-base ViewPropertyAnimator.java#animateProperty
fn animate_property(
    call: &mut FrameworkCall<'_>,
    property: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some([animator, value]) = call.args() else {
        return Ok(None);
    };
    let animator = animator.clone();
    let end = match value {
        DexValue::Float(value) => *value,
        DexValue::Int(bits) => f32::from_bits(*bits as u32),
        _ => return Ok(None),
    };
    engine::with_state(call, &animator, |state| {
        if let AnimatorKind::ViewProperty { targets, .. } = &mut state.kind {
            targets.retain(|target| target.property != property);
            targets.push(ViewPropertyTarget {
                property: property.to_owned(),
                start: end,
                end,
            });
        }
    });
    engine::begin(call, &animator);
    Ok(Some(DexExecutionResult::Value(animator)))
}

fn alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    animate_property(call, "alpha")
}

fn translation_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    animate_property(call, "translationX")
}

fn translation_y(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    animate_property(call, "translationY")
}

fn scale_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    animate_property(call, "scaleX")
}

fn scale_y(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    animate_property(call, "scaleY")
}

fn rotation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    animate_property(call, "rotation")
}

fn returning_receiver(
    call: &mut FrameworkCall<'_>,
    handler: fn(&mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>>,
) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(handler(call)?.map(|_| DexExecutionResult::Value(animator)))
}

fn set_start_delay(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    returning_receiver(call, engine::set_start_delay)
}

fn set_interpolator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    returning_receiver(call, engine::set_interpolator)
}

fn set_duration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, DexValue::Long(duration), ..]) = call.args() else {
        return Ok(None);
    };
    let (animator, duration) = (animator.clone(), *duration);
    call.write_field(
        &animator,
        &engine::duration_field(),
        DexValue::Long(duration),
    );
    Ok(Some(DexExecutionResult::Value(animator)))
}

fn set_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, listener]) = call.args() else {
        return Ok(None);
    };
    let (animator, listener) = (animator.clone(), listener.clone());
    let listeners = if call.value_is_object_like(&listener) {
        vec![listener]
    } else {
        Vec::new()
    };
    engine::with_state(call, &animator, |state| state.listeners = listeners);
    Ok(Some(DexExecutionResult::Value(animator)))
}

fn set_action(
    call: &mut FrameworkCall<'_>,
    slot: fn(&mut AnimatorState) -> &mut Option<DexValue>,
) -> Result<Option<DexExecutionResult>> {
    let Some([animator, action]) = call.args() else {
        return Ok(None);
    };
    let (animator, action) = (animator.clone(), action.clone());
    let action = call.value_is_object_like(&action).then_some(action);
    engine::with_state(call, &animator, |state| *slot(state) = action);
    Ok(Some(DexExecutionResult::Value(animator)))
}

fn with_start_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_action(call, |state| &mut state.start_action)
}

fn with_end_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_action(call, |state| &mut state.end_action)
}

// cite: frameworks-base ViewPropertyAnimator.java#cancel, mPendingOnStartAction
fn cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0).cloned() else {
        return Ok(None);
    };
    engine::with_state(call, &animator, |state| state.start_action = None);
    engine::cancel(call)
}
