use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base AnimationUtils.java#AnimationUtils
// cite: frameworks-base BaseInterpolator.java#BaseInterpolator
// cite: frameworks-base LinearInterpolator.java#LinearInterpolator, getInterpolation
// cite: frameworks-base DecelerateInterpolator.java#DecelerateInterpolator, getInterpolation
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/animation/AnimationUtils;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AnimationUtils.java#currentAnimationTimeMillis
            MethodSpec {
                name: "currentAnimationTimeMillis",
                proto: "()J",
                handler: current_animation_time_millis,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/animation/Interpolator;",
        superclass: None,
        interfaces: &["Landroid/animation/TimeInterpolator;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/animation/BaseInterpolator;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/view/animation/Interpolator;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base BaseInterpolator.java#BaseInterpolator
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/animation/LinearInterpolator;",
        superclass: Some("Landroid/view/animation/BaseInterpolator;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base LinearInterpolator.java#LinearInterpolator, getInterpolation
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "getInterpolation",
                proto: "(F)F",
                handler: linear_get_interpolation,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/animation/AccelerateDecelerateInterpolator;",
        superclass: Some("Landroid/view/animation/BaseInterpolator;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AccelerateDecelerateInterpolator.java#AccelerateDecelerateInterpolator, getInterpolation
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "getInterpolation",
                proto: "(F)F",
                handler: accelerate_decelerate_get_interpolation,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/animation/DecelerateInterpolator;",
        superclass: Some("Landroid/view/animation/BaseInterpolator;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base DecelerateInterpolator.java#DecelerateInterpolator, getInterpolation
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: decelerate_init_default,
            },
            MethodSpec {
                name: "<init>",
                proto: "(F)V",
                handler: decelerate_init_factor,
            },
            MethodSpec {
                name: "getInterpolation",
                proto: "(F)F",
                handler: decelerate_get_interpolation,
            },
        ],
    },
];

fn decelerate_factor_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/animation/DecelerateInterpolator;".to_owned(),
        name: "mFactor".to_owned(),
        type_descriptor: "F".to_owned(),
    }
}

fn read_f32(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(v) => Some(*v),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn current_animation_time_millis(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(0))))
}

// cite: frameworks-base LinearInterpolator.java#getInterpolation
fn linear_get_interpolation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, input]) = call.args() else {
        return Ok(None);
    };
    let Some(input) = read_f32(input) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Float(input))))
}

// cite: frameworks-base AccelerateDecelerateInterpolator.java#getInterpolation
fn accelerate_decelerate_get_interpolation(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, input]) = call.args() else {
        return Ok(None);
    };
    let Some(input) = read_f32(input) else {
        return Ok(None);
    };
    let result = (((input as f64 + 1.0) * std::f64::consts::PI).cos() / 2.0) as f32 + 0.5;
    Ok(Some(DexExecutionResult::Value(DexValue::Float(result))))
}

// cite: frameworks-base DecelerateInterpolator.java#DecelerateInterpolator
fn decelerate_init_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(&receiver, &decelerate_factor_field(), DexValue::Float(1.0));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base DecelerateInterpolator.java#DecelerateInterpolator
fn decelerate_init_factor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, factor]) = call.args() else {
        return Ok(None);
    };
    let Some(factor) = read_f32(factor) else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(
        &receiver,
        &decelerate_factor_field(),
        DexValue::Float(factor),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base DecelerateInterpolator.java#getInterpolation
fn decelerate_get_interpolation(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, input]) = call.args() else {
        return Ok(None);
    };
    let Some(input) = read_f32(input) else {
        return Ok(None);
    };
    let factor = call
        .read_field(receiver, &decelerate_factor_field())
        .and_then(|v| read_f32(&v))
        .unwrap_or(1.0);
    let result = if factor == 1.0 {
        1.0 - (1.0 - input) * (1.0 - input)
    } else {
        1.0 - (1.0 - input).powf(2.0 * factor)
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Float(result))))
}
