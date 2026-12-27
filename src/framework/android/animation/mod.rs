pub(crate) mod engine;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};
use engine::{duration_field, interpolator_field};

// cite: frameworks-base TimeInterpolator.java#TimeInterpolator, getInterpolation
// cite: frameworks-base Animator.java#Animator, AnimatorListener, AnimatorPauseListener
// cite: frameworks-base AnimatorListenerAdapter.java#AnimatorListenerAdapter
// cite: frameworks-base LayoutTransition.java#LayoutTransition
// cite: frameworks-base ValueAnimator.java#ValueAnimator, setDuration, getDuration
// cite: frameworks-base ObjectAnimator.java#ObjectAnimator, ofFloat, ofInt, setDuration
// cite: frameworks-base StateListAnimator.java#StateListAnimator, addState
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/animation/TimeInterpolator;",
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
        descriptor: "Landroid/animation/Animator;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Animator.java#setTarget
            MethodSpec {
                name: "setTarget",
                proto: "(Ljava/lang/Object;)V",
                handler: noop_void,
            },
            // cite: frameworks-base Animator.java#start, cancel, end, addListener, setInterpolator
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "start",
                proto: "()V",
                handler: engine::start,
            },
            MethodSpec {
                name: "cancel",
                proto: "()V",
                handler: engine::cancel,
            },
            MethodSpec {
                name: "end",
                proto: "()V",
                handler: engine::end,
            },
            MethodSpec {
                name: "isRunning",
                proto: "()Z",
                handler: engine::is_running,
            },
            MethodSpec {
                name: "isStarted",
                proto: "()Z",
                handler: engine::is_running,
            },
            MethodSpec {
                name: "addListener",
                proto: "(Landroid/animation/Animator$AnimatorListener;)V",
                handler: engine::add_listener,
            },
            MethodSpec {
                name: "removeListener",
                proto: "(Landroid/animation/Animator$AnimatorListener;)V",
                handler: engine::remove_listener,
            },
            MethodSpec {
                name: "setInterpolator",
                proto: "(Landroid/animation/TimeInterpolator;)V",
                handler: engine::set_interpolator,
            },
            MethodSpec {
                name: "setStartDelay",
                proto: "(J)V",
                handler: engine::set_start_delay,
            },
            MethodSpec {
                name: "getStartDelay",
                proto: "()J",
                handler: engine::get_start_delay,
            },
            MethodSpec {
                name: "doFrame",
                proto: "(J)V",
                handler: engine::do_frame,
            },
        ],
    },
    // cite: frameworks-base AnimatorSet.java#AnimatorSet, play, setDuration, Builder, with
    FrameworkClassSpec {
        descriptor: "Landroid/animation/AnimatorSet;",
        superclass: Some("Landroid/animation/Animator;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: engine::set_init,
            },
            MethodSpec {
                name: "play",
                proto: "(Landroid/animation/Animator;)Landroid/animation/AnimatorSet$Builder;",
                handler: engine::set_play,
            },
            MethodSpec {
                name: "setTarget",
                proto: "(Ljava/lang/Object;)V",
                handler: engine::set_target,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(J)Landroid/animation/AnimatorSet;",
                handler: animator_set_duration,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/animation/AnimatorSet$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "with",
            proto: "(Landroid/animation/Animator;)Landroid/animation/AnimatorSet$Builder;",
            handler: engine::builder_with,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/animation/ValueAnimator;",
        superclass: Some("Landroid/animation/Animator;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ValueAnimator.java#setDurationScale, sDurationScale
            MethodSpec {
                name: "setDurationScale",
                proto: "(F)V",
                handler: set_duration_scale,
            },
            // cite: frameworks-base ValueAnimator.java#ValueAnimator, setDuration, getDuration, setFloatValues, setIntValues, addUpdateListener
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(J)Landroid/animation/ValueAnimator;",
                handler: animator_set_duration,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(J)Landroid/animation/Animator;",
                handler: animator_set_duration,
            },
            MethodSpec {
                name: "getInterpolator",
                proto: "()Landroid/animation/TimeInterpolator;",
                handler: animator_get_interpolator,
            },
            MethodSpec {
                name: "getDuration",
                proto: "()J",
                handler: animator_get_duration,
            },
            MethodSpec {
                name: "ofFloat",
                proto: "([F)Landroid/animation/ValueAnimator;",
                handler: engine::of_values,
            },
            MethodSpec {
                name: "ofArgb",
                proto: "([I)Landroid/animation/ValueAnimator;",
                handler: engine::of_argb,
            },
            MethodSpec {
                name: "ofInt",
                proto: "([I)Landroid/animation/ValueAnimator;",
                handler: engine::of_values,
            },
            MethodSpec {
                name: "setFloatValues",
                proto: "([F)V",
                handler: engine::set_values,
            },
            MethodSpec {
                name: "setIntValues",
                proto: "([I)V",
                handler: engine::set_values,
            },
            MethodSpec {
                name: "addUpdateListener",
                proto: "(Landroid/animation/ValueAnimator$AnimatorUpdateListener;)V",
                handler: engine::add_update_listener,
            },
            MethodSpec {
                name: "removeUpdateListener",
                proto: "(Landroid/animation/ValueAnimator$AnimatorUpdateListener;)V",
                handler: engine::remove_update_listener,
            },
            MethodSpec {
                name: "setRepeatCount",
                proto: "(I)V",
                handler: engine::set_repeat_count,
            },
            MethodSpec {
                name: "setRepeatMode",
                proto: "(I)V",
                handler: engine::set_repeat_mode,
            },
            MethodSpec {
                name: "getAnimatedValue",
                proto: "()Ljava/lang/Object;",
                handler: engine::get_animated_value,
            },
            MethodSpec {
                name: "getAnimatedFraction",
                proto: "()F",
                handler: engine::get_animated_fraction,
            },
        ],
    },
    // cite: frameworks-base ValueAnimator.java#AnimatorUpdateListener
    FrameworkClassSpec {
        descriptor: "Landroid/animation/ValueAnimator$AnimatorUpdateListener;",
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
        descriptor: "Landroid/animation/ObjectAnimator;",
        superclass: Some("Landroid/animation/ValueAnimator;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ObjectAnimator.java#ObjectAnimator, ofFloat, ofInt, setDuration
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "ofFloat",
                proto: "(Ljava/lang/Object;Ljava/lang/String;[F)Landroid/animation/ObjectAnimator;",
                handler: engine::of_values,
            },
            MethodSpec {
                name: "ofFloat",
                proto: "(Ljava/lang/Object;Landroid/util/Property;[F)Landroid/animation/ObjectAnimator;",
                handler: engine::of_values,
            },
            MethodSpec {
                name: "setAutoCancel",
                proto: "(Z)V",
                handler: engine::set_auto_cancel,
            },
            MethodSpec {
                name: "ofArgb",
                proto: "(Ljava/lang/Object;Ljava/lang/String;[I)Landroid/animation/ObjectAnimator;",
                handler: engine::of_argb,
            },
            MethodSpec {
                name: "ofInt",
                proto: "(Ljava/lang/Object;Ljava/lang/String;[I)Landroid/animation/ObjectAnimator;",
                handler: engine::of_values,
            },
            MethodSpec {
                name: "setTarget",
                proto: "(Ljava/lang/Object;)V",
                handler: engine::set_target,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(J)Landroid/animation/ObjectAnimator;",
                handler: animator_set_duration,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(J)Landroid/animation/ValueAnimator;",
                handler: animator_set_duration,
            },
            MethodSpec {
                name: "setDuration",
                proto: "(J)Landroid/animation/Animator;",
                handler: animator_set_duration,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/animation/StateListAnimator;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base StateListAnimator.java#StateListAnimator, addState
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "addState",
                proto: "([ILandroid/animation/Animator;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/animation/Animator$AnimatorListener;",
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
        descriptor: "Landroid/animation/Animator$AnimatorPauseListener;",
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
        descriptor: "Landroid/animation/AnimatorListenerAdapter;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Landroid/animation/Animator$AnimatorListener;",
            "Landroid/animation/Animator$AnimatorPauseListener;",
        ],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AnimatorListenerAdapter.java#AnimatorListenerAdapter
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/animation/LayoutTransition;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base LayoutTransition.java#LayoutTransition
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base LayoutTransition.java#disableTransitionType
            MethodSpec {
                name: "disableTransitionType",
                proto: "(I)V",
                handler: disable_transition_type,
            },
        ],
    },
];

// cite: frameworks-base ValueAnimator.java#getInterpolator, ValueAnimator
// cite: frameworks-base ValueAnimator.java#sInterpolator
fn animator_get_interpolator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let interpolator = match call.read_field(receiver, &interpolator_field()) {
        Some(value) => value,
        None => {
            let receiver = receiver.clone();
            let default =
                call.alloc_object("Landroid/view/animation/AccelerateDecelerateInterpolator;");
            call.write_field(&receiver, &interpolator_field(), default.clone());
            default
        }
    };
    Ok(Some(DexExecutionResult::Value(interpolator)))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ValueAnimator.java#setDuration
fn animator_set_duration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, duration) = match args {
        [receiver, DexValue::Long(duration)] => (receiver.clone(), *duration),
        [receiver, DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => (receiver.clone(), *lo),
        _ => return Ok(None),
    };
    if duration < 0 {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    call.write_field(&receiver, &duration_field(), DexValue::Long(duration));
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base ValueAnimator.java#getDuration
fn animator_get_duration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let duration = match call.read_field(receiver, &duration_field()) {
        Some(DexValue::Long(v)) => v,
        _ => 300,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(duration))))
}

fn disable_transition_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(transition_type) = args[1] else {
        return Ok(None);
    };
    if !(0..=4).contains(&transition_type) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_duration_scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let scale = match call.args() {
        Some([DexValue::Float(scale)]) => *scale,
        Some([DexValue::Int(bits)]) => f32::from_bits(*bits as u32),
        _ => return Ok(None),
    };
    Ok((scale == 1.0).then_some(DexExecutionResult::Void))
}
