use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::{FenestraError, Result};
use crate::framework::java::lang::reflect_impl::box_reflected_field_value;
use crate::framework::prelude::*;
use crate::framework::state::{AnimatedProperty, AnimatorKind, AnimatorState};
use crate::framework::FrameworkCall;

const ANIMATOR: &str = "Landroid/animation/ValueAnimator;";
const DEFAULT_DURATION_MILLIS: i64 = 300;
const REPEAT_INFINITE: i32 = -1;
const REPEAT_REVERSE: i32 = 2;

pub(crate) fn duration_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: ANIMATOR.to_owned(),
        name: "mDuration".to_owned(),
        type_descriptor: "J".to_owned(),
    }
}

pub(super) fn interpolator_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: ANIMATOR.to_owned(),
        name: "mInterpolator".to_owned(),
        type_descriptor: "Landroid/animation/TimeInterpolator;".to_owned(),
    }
}

fn shorty_char(descriptor: &str) -> char {
    match descriptor.as_bytes()[0] {
        b'L' | b'[' => 'L',
        other => other as char,
    }
}

fn float_of(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(value) => Some(*value),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

// cite: frameworks-base ValueAnimator.java#animateValue, notifyStartListeners, notifyEndListeners
fn invoke_method(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    name: &str,
    parameters: &[&str],
    return_type: &str,
    arguments: Vec<DexValue>,
) -> Result<Option<DexExecutionResult>> {
    let Some(class_descriptor) = value_class_descriptor(receiver) else {
        return Ok(None);
    };
    let mut shorty = shorty_char(return_type).to_string();
    shorty.extend(parameters.iter().map(|parameter| shorty_char(parameter)));
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: name.to_owned(),
        proto: DexProto {
            shorty,
            return_type: return_type.to_owned(),
            parameters: parameters
                .iter()
                .map(|parameter| (*parameter).to_owned())
                .collect(),
        },
    };
    let mut initial_arguments = Vec::with_capacity(arguments.len() + 1);
    initial_arguments.push(receiver.clone());
    initial_arguments.extend(arguments);
    let result = if let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    {
        call.vm()
            .execute_method(None, &resolved, Some(&initial_arguments), call.depth() + 1)?
    } else {
        let invocation = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: initial_arguments.into_iter().collect(),
        };
        let Some(result) = call.vm().invoke_builtin_method_in_hierarchy_at_depth(
            &method,
            &invocation,
            call.depth() + 1,
            None,
        )?
        else {
            return Ok(None);
        };
        result
    };
    match result {
        DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
            "animation callback `{name}` threw uncaught {}",
            call.vm().describe_uncaught_throw(&exception)
        ))),
        DexExecutionResult::Parked(execution) => {
            call.vm().discard_parked_execution(&execution);
            Err(FenestraError::new(format!(
                "animation callback `{name}` did not complete normally"
            )))
        }
        result => Ok(Some(result)),
    }
}

fn call_float_method(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    name: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> Result<Option<f32>> {
    Ok(
        match invoke_method(call, receiver, name, parameters, "F", arguments)? {
            Some(DexExecutionResult::Value(value)) => float_of(&value),
            Some(DexExecutionResult::Int(bits)) => Some(f32::from_bits(bits as u32)),
            _ => None,
        },
    )
}

fn animator_key(call: &FrameworkCall<'_>, animator: &DexValue) -> String {
    call.value_identity_key(animator)
}

pub(crate) fn state_of(call: &FrameworkCall<'_>, animator: &DexValue) -> Option<AnimatorState> {
    call.animation()
        .animators
        .get(&animator_key(call, animator))
        .cloned()
}

pub(crate) fn with_state<T>(
    call: &FrameworkCall<'_>,
    animator: &DexValue,
    update: impl FnOnce(&mut AnimatorState) -> T,
) -> T {
    let key = animator_key(call, animator);
    let mut animation = call.animation_mut();
    let state = animation
        .animators
        .entry(key)
        .or_insert_with(|| AnimatorState::new(AnimatorKind::Value));
    update(state)
}

pub(crate) fn new_animator(
    call: &FrameworkCall<'_>,
    descriptor: &str,
    kind: AnimatorKind,
    values: Vec<f32>,
    is_int: bool,
) -> DexValue {
    let animator = call.alloc_object(descriptor);
    let mut state = AnimatorState::new(kind);
    state.values = values;
    state.is_int = is_int;
    call.animation_mut()
        .animators
        .insert(animator_key(call, &animator), state);
    animator
}

fn duration_millis(call: &FrameworkCall<'_>, animator: &DexValue) -> i64 {
    match call.read_field(animator, &duration_field()) {
        Some(DexValue::Long(millis)) => millis,
        _ => DEFAULT_DURATION_MILLIS,
    }
}

fn interpolate(
    call: &FrameworkCall<'_>,
    state: &AnimatorState,
    animator: &DexValue,
    fraction: f32,
) -> Result<Option<f32>> {
    let interpolator = state
        .interpolator
        .clone()
        .or_else(|| call.read_field(animator, &interpolator_field()))
        .filter(|value| call.value_is_object_like(value));
    let interpolator = match interpolator {
        Some(interpolator) => interpolator,
        None => call.alloc_object("Landroid/view/animation/AccelerateDecelerateInterpolator;"),
    };
    call_float_method(
        call,
        &interpolator,
        "getInterpolation",
        &["F"],
        vec![DexValue::Float(fraction)],
    )
}

// cite: frameworks-base ValueAnimator.java#animateValue
fn value_at(values: &[f32], fraction: f32) -> f32 {
    match values {
        [] => 0.0,
        [only] => *only,
        _ => {
            let segments = (values.len() - 1) as f32;
            let scaled = (fraction * segments).clamp(0.0, segments);
            let index = (scaled.floor() as usize).min(values.len() - 2);
            let local = scaled - index as f32;
            values[index] + (values[index + 1] - values[index]) * local
        }
    }
}

fn property_setter(property: &str) -> String {
    let mut chars = property.chars();
    let first = chars.next().map(|ch| ch.to_ascii_uppercase());
    format!(
        "set{}{}",
        first.map(String::from).unwrap_or_default(),
        chars.as_str()
    )
}

fn property_getter(property: &str) -> String {
    property_setter(property).replacen("set", "get", 1)
}

// cite: frameworks-base ArgbEvaluator.java#evaluate
fn argb_at(colors: &[i32], position: f32) -> i32 {
    let Some(last) = colors.len().checked_sub(1) else {
        return 0;
    };
    let index = (position.floor().max(0.0) as usize).min(last.saturating_sub(1));
    let fraction = position - index as f32;
    let start = colors[index] as u32;
    let end = colors[(index + 1).min(last)] as u32;
    [24, 16, 8, 0].into_iter().fold(0u32, |color, shift| {
        let gamma: f32 = if shift == 24 { 1.0 } else { 2.2 };
        let channel = |value: u32| (((value >> shift) & 0xff) as f32 / 255.0).powf(gamma);
        let mixed = channel(start) + fraction * (channel(end) - channel(start));
        let byte = (mixed.max(0.0).powf(1.0 / gamma) * 255.0)
            .round()
            .min(255.0);
        color | ((byte as u32) << shift)
    }) as i32
}

fn int_value(state: &AnimatorState, value: f32) -> Option<i32> {
    if !state.is_int {
        return None;
    }
    Some(if state.colors.is_empty() {
        value as i32
    } else {
        argb_at(&state.colors, value)
    })
}

fn boxed_float_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        name: "value".to_owned(),
        type_descriptor: "F".to_owned(),
    }
}

// cite: frameworks-base PropertyValuesHolder.java#setupValue
// cite: frameworks-base Property.java#get
fn read_property_object(
    call: &FrameworkCall<'_>,
    target: &DexValue,
    property: &DexValue,
) -> Result<Option<f32>> {
    let result = invoke_method(
        call,
        property,
        "get",
        &["Ljava/lang/Object;"],
        "Ljava/lang/Object;",
        vec![target.clone()],
    )?;
    let Some(DexExecutionResult::Value(value)) = result else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unbox_reflected_field_value(&boxed_float_field(), &value)
        .as_ref()
        .and_then(float_of))
}

// cite: frameworks-base PropertyValuesHolder.java#setAnimatedValue
// cite: frameworks-base Property.java#set
fn set_property_object(
    call: &FrameworkCall<'_>,
    target: &DexValue,
    property: &DexValue,
    value: f32,
) -> Result<bool> {
    let Some(boxed) = box_reflected_field_value(&boxed_float_field(), DexValue::Float(value))
    else {
        return Ok(false);
    };
    let result = invoke_method(
        call,
        property,
        "set",
        &["Ljava/lang/Object;", "Ljava/lang/Object;"],
        "V",
        vec![target.clone(), boxed],
    )?;
    Ok(result.is_some())
}

// cite: frameworks-base ObjectAnimator.java#setupSetter, animateValue
fn set_property(
    call: &FrameworkCall<'_>,
    target: &DexValue,
    property: &str,
    value: f32,
    int_value: Option<i32>,
) -> Result<bool> {
    let setter = property_setter(property);
    let result = if let Some(int_value) = int_value {
        invoke_method(
            call,
            target,
            &setter,
            &["I"],
            "V",
            vec![DexValue::Int(int_value)],
        )?
    } else {
        invoke_method(
            call,
            target,
            &setter,
            &["F"],
            "V",
            vec![DexValue::Float(value)],
        )?
    };
    Ok(result.is_some())
}

fn notify(
    call: &FrameworkCall<'_>,
    listeners: &[DexValue],
    method: &str,
    argument: &DexValue,
    argument_type: &str,
) -> Result<()> {
    for listener in listeners {
        call.vm().dispatch_optional_object_void_method(
            listener,
            method,
            DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![argument_type.to_owned()],
            },
            vec![argument.clone()],
            call.depth(),
        )?;
    }
    Ok(())
}

fn run_action(call: &FrameworkCall<'_>, action: &DexValue) -> Result<()> {
    call.vm().dispatch_optional_object_void_method(
        action,
        "run",
        DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
        Vec::new(),
        call.depth(),
    )?;
    Ok(())
}

fn schedule_frame(call: &FrameworkCall<'_>, animator: &DexValue) {
    if with_state(call, animator, |state| {
        std::mem::replace(&mut state.scheduled, true)
    }) {
        return;
    }
    call.vm()
        .vm_post_choreographer_frame_callback(animator.clone(), 0);
}

fn notify_start(call: &FrameworkCall<'_>, animator: &DexValue) -> Result<()> {
    let started = with_state(call, animator, |state| {
        (!std::mem::replace(&mut state.start_notified, true))
            .then(|| (state.start_action.take(), state.listeners.clone()))
    });
    let Some((start_action, listeners)) = started else {
        return Ok(());
    };
    // cite: frameworks-base ViewPropertyAnimator.java#onAnimationStart, mAnimatorOnStartMap
    if let Some(action) = start_action {
        run_action(call, &action)?;
    }
    notify(
        call,
        &listeners,
        "onAnimationStart",
        animator,
        "Landroid/animation/Animator;",
    )
}

pub(crate) fn begin(call: &FrameworkCall<'_>, animator: &DexValue) {
    with_state(call, animator, |state| {
        state.running = true;
        state.start_nanos = None;
        state.start_notified = false;
        state.fraction = 0.0;
    });
    schedule_frame(call, animator);
}

// cite: frameworks-base ObjectAnimator.java#start, shouldAutoCancel, hasSameTargetAndProperties
// cite: frameworks-base AnimationHandler.java#autoCancelBasedOn
fn cancel_replaced_animators(call: &FrameworkCall<'_>, animator: &DexValue) -> Result<()> {
    let Some(kind @ AnimatorKind::Object { .. }) = state_of(call, animator).map(|state| state.kind)
    else {
        return Ok(());
    };
    let replaced: Vec<DexValue> = call
        .animation()
        .animators
        .values()
        .filter(|state| state.running && state.kind == kind)
        .filter_map(|state| state.auto_cancelled.clone())
        .collect();
    for animator in &replaced {
        cancel_animator(call, animator)?;
    }
    Ok(())
}

// cite: frameworks-base ObjectAnimator.java#setAutoCancel
pub(super) fn set_auto_cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, DexValue::Int(cancel)]) = call.args() else {
        return Ok(None);
    };
    let auto_cancelled = (*cancel != 0).then(|| animator.clone());
    with_state(call, animator, |state| {
        state.auto_cancelled = auto_cancelled
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ValueAnimator.java#start, startAnimation, notifyStartListeners
// cite: frameworks-base AnimatorSet.java#start, updateAnimatorsDuration
fn start_animator(call: &FrameworkCall<'_>, animator: &DexValue) -> Result<()> {
    cancel_replaced_animators(call, animator)?;
    begin(call, animator);
    let Some(state) = state_of(call, animator) else {
        return Ok(());
    };
    if state.start_delay_millis == 0 && !matches!(state.kind, AnimatorKind::ViewProperty { .. }) {
        notify_start(call, animator)?;
    }
    if let AnimatorKind::Set { children } = &state.kind {
        let duration = call.read_field(animator, &duration_field());
        for child in children {
            if let Some(duration) = &duration {
                call.write_field(child, &duration_field(), duration.clone());
            }
            start_animator(call, child)?;
        }
    }
    Ok(())
}

pub(crate) fn start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0).cloned() else {
        return Ok(None);
    };
    start_animator(call, &animator)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewPropertyAnimator.java#startAnimation
// cite: frameworks-base PropertyValuesHolder.java#setupSetterAndGetter
fn read_start_values(call: &FrameworkCall<'_>, animator: &DexValue) -> Result<bool> {
    let Some(state) = state_of(call, animator) else {
        return Ok(true);
    };
    let (view, mut targets) = match state.kind {
        AnimatorKind::ViewProperty { view, targets } => (view, targets),
        AnimatorKind::Object {
            target,
            property: AnimatedProperty::Property(property),
        } if state.values.len() == 1 => {
            let Some(start) = read_property_object(call, &target, &property)? else {
                return Ok(false);
            };
            with_state(call, animator, |state| state.values.insert(0, start));
            return Ok(true);
        }
        _ => return Ok(true),
    };
    for target in &mut targets {
        let Some(start) =
            call_float_method(call, &view, &property_getter(&target.property), &[], vec![])?
        else {
            return Ok(false);
        };
        target.start = start;
    }
    with_state(call, animator, |state| {
        state.kind = AnimatorKind::ViewProperty { view, targets }
    });
    Ok(true)
}

fn apply_fraction(
    call: &FrameworkCall<'_>,
    animator: &DexValue,
    state: &AnimatorState,
    fraction: f32,
) -> Result<bool> {
    let Some(eased) = interpolate(call, state, animator, fraction)? else {
        return Ok(false);
    };
    match &state.kind {
        AnimatorKind::Value | AnimatorKind::Set { .. } => {}
        AnimatorKind::Object { target, property } => {
            let value = value_at(&state.values, eased);
            let applied = match property {
                AnimatedProperty::Name(name) => {
                    set_property(call, target, name, value, int_value(state, value))?
                }
                AnimatedProperty::Property(property) => {
                    set_property_object(call, target, property, value)?
                }
            };
            if !applied {
                return Ok(false);
            }
        }
        AnimatorKind::ViewProperty { view, targets } => {
            for target in targets {
                let value = target.start + (target.end - target.start) * eased;
                if !set_property(call, view, &target.property, value, None)? {
                    return Ok(false);
                }
            }
        }
    }
    with_state(call, animator, |state| state.fraction = eased);
    Ok(true)
}

// cite: frameworks-base ValueAnimator.java#doAnimationFrame, animateBasedOnTime, animateValue, endAnimation
pub(crate) fn do_frame(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, DexValue::Long(frame_nanos), ..]) = call.args() else {
        return Ok(None);
    };
    let (animator, frame_nanos) = (animator.clone(), *frame_nanos);
    with_state(call, &animator, |state| state.scheduled = false);
    let Some(state) = state_of(call, &animator).filter(|state| state.running) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if let AnimatorKind::Set { children } = &state.kind {
        let running = |child| state_of(call, child).is_some_and(|state| state.running);
        if children.iter().any(running) {
            schedule_frame(call, &animator);
        } else {
            finish(call, &animator, false)?;
        }
        return Ok(Some(DexExecutionResult::Void));
    }
    let start_nanos = state.start_nanos.unwrap_or(frame_nanos);
    if state.start_nanos.is_none() {
        with_state(call, &animator, |state| {
            state.start_nanos = Some(frame_nanos)
        });
        if !read_start_values(call, &animator)? {
            return Ok(None);
        }
    }
    let elapsed_millis = (frame_nanos - start_nanos) / 1_000_000;
    if elapsed_millis < state.start_delay_millis {
        schedule_frame(call, &animator);
        return Ok(Some(DexExecutionResult::Void));
    }
    notify_start(call, &animator)?;
    let Some(state) = state_of(call, &animator).filter(|state| state.running) else {
        return Ok(Some(DexExecutionResult::Void));
    };

    let duration = duration_millis(call, &animator);
    let raw = if duration <= 0 {
        f32::INFINITY
    } else {
        (elapsed_millis - state.start_delay_millis) as f32 / duration as f32
    };
    let total_iterations = if state.repeat_count == REPEAT_INFINITE {
        f32::INFINITY
    } else {
        (state.repeat_count + 1) as f32
    };
    let finished = raw >= total_iterations;
    let (iteration, within) = if finished {
        let last = (total_iterations as i32 - 1).max(0);
        (last, 1.0)
    } else {
        let iteration = raw.floor();
        (iteration as i32, raw - iteration)
    };
    let reversed = state.repeat_mode == REPEAT_REVERSE && iteration % 2 == 1;
    let fraction = if reversed { 1.0 - within } else { within };

    if !apply_fraction(call, &animator, &state, fraction)? {
        return Ok(None);
    }
    let listeners = state_of(call, &animator).map_or_else(Vec::new, |state| state.update_listeners);
    notify(
        call,
        &listeners,
        "onAnimationUpdate",
        &animator,
        "Landroid/animation/ValueAnimator;",
    )?;
    if !state_of(call, &animator).is_some_and(|state| state.running) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if !finished {
        schedule_frame(call, &animator);
        return Ok(Some(DexExecutionResult::Void));
    }
    finish(call, &animator, false)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ValueAnimator.java#endAnimation, cancel
fn finish(call: &FrameworkCall<'_>, animator: &DexValue, cancelled: bool) -> Result<()> {
    let Some(state) = state_of(call, animator) else {
        return Ok(());
    };
    with_state(call, animator, |state| {
        state.running = false;
        state.start_nanos = None;
        if let AnimatorKind::ViewProperty { targets, .. } = &mut state.kind {
            targets.clear();
        }
    });
    if cancelled {
        notify(
            call,
            &state.listeners,
            "onAnimationCancel",
            animator,
            "Landroid/animation/Animator;",
        )?;
    }
    notify(
        call,
        &state.listeners,
        "onAnimationEnd",
        animator,
        "Landroid/animation/Animator;",
    )?;
    if let (AnimatorKind::ViewProperty { .. }, Some(action), false) =
        (&state.kind, &state.end_action, cancelled)
    {
        run_action(call, action)?;
    }
    Ok(())
}

// cite: frameworks-base ValueAnimator.java#cancel
// cite: frameworks-base AnimatorSet.java#cancel, end
fn cancel_animator(call: &FrameworkCall<'_>, animator: &DexValue) -> Result<()> {
    let Some(state) = state_of(call, animator).filter(|state| state.running) else {
        return Ok(());
    };
    if let AnimatorKind::Set { children } = &state.kind {
        for child in children {
            cancel_animator(call, child)?;
        }
    }
    finish(call, animator, true)
}

pub(crate) fn cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0).cloned() else {
        return Ok(None);
    };
    cancel_animator(call, &animator)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ValueAnimator.java#end
fn end_animator(call: &FrameworkCall<'_>, animator: &DexValue) -> Result<bool> {
    let Some(state) = state_of(call, animator).filter(|state| state.running) else {
        return Ok(true);
    };
    if let AnimatorKind::Set { children } = &state.kind {
        for child in children {
            if !end_animator(call, child)? {
                return Ok(false);
            }
        }
    }
    let reversed = state.repeat_mode == REPEAT_REVERSE
        && state.repeat_count != REPEAT_INFINITE
        && (state.repeat_count + 1) % 2 == 0;
    if !apply_fraction(call, animator, &state, if reversed { 0.0 } else { 1.0 })? {
        return Ok(false);
    }
    finish(call, animator, false)?;
    Ok(true)
}

pub(super) fn end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(end_animator(call, &animator)?.then_some(DexExecutionResult::Void))
}

// cite: frameworks-base AnimatorSet.java#play, with
fn add_to_set(call: &FrameworkCall<'_>, set: &DexValue, child: &DexValue) {
    with_state(call, set, |state| {
        if !matches!(state.kind, AnimatorKind::Set { .. }) {
            state.kind = AnimatorKind::Set {
                children: Vec::new(),
            };
        }
        if let AnimatorKind::Set { children } = &mut state.kind {
            if !children.contains(child) {
                children.push(child.clone());
            }
        }
    });
}

fn builder_set_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/animation/AnimatorSet$Builder;".to_owned(),
        name: "mSet".to_owned(),
        type_descriptor: "Landroid/animation/AnimatorSet;".to_owned(),
    }
}

pub(super) fn set_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([set]) = call.args() else {
        return Ok(None);
    };
    with_state(call, set, |state| {
        state.kind = AnimatorKind::Set {
            children: Vec::new(),
        }
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn set_play(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([set, child]) = call.args() else {
        return Ok(None);
    };
    add_to_set(call, set, child);
    let builder = call.alloc_object("Landroid/animation/AnimatorSet$Builder;");
    call.write_field(&builder, &builder_set_field(), set.clone());
    Ok(Some(DexExecutionResult::Value(builder)))
}

pub(super) fn builder_with(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, child]) = call.args() else {
        return Ok(None);
    };
    let Some(set) = call.read_field(builder, &builder_set_field()) else {
        return Ok(None);
    };
    add_to_set(call, &set, child);
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

pub(super) fn is_running(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0) else {
        return Ok(None);
    };
    let running = state_of(call, animator).is_some_and(|state| state.running);
    Ok(Some(DexExecutionResult::Int(i32::from(running))))
}

// cite: frameworks-base ValueAnimator.java#getAnimatedValue, getAnimatedFraction
pub(super) fn get_animated_value(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0) else {
        return Ok(None);
    };
    let Some(state) = state_of(call, animator).filter(|state| !state.values.is_empty()) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let value = value_at(&state.values, state.fraction);
    let boxed = if let Some(int_value) = int_value(&state, value) {
        box_reflected_field_value(
            &DexFieldId {
                class_descriptor: String::new(),
                name: String::new(),
                type_descriptor: "I".to_owned(),
            },
            DexValue::Int(int_value),
        )
    } else {
        box_reflected_field_value(
            &DexFieldId {
                class_descriptor: String::new(),
                name: String::new(),
                type_descriptor: "F".to_owned(),
            },
            DexValue::Float(value),
        )
    };
    Ok(boxed.map(DexExecutionResult::Value))
}

pub(super) fn get_animated_fraction(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0) else {
        return Ok(None);
    };
    let fraction = state_of(call, animator).map_or(0.0, |state| state.fraction);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(fraction))))
}

pub(super) fn set_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, array]) = call.args() else {
        return Ok(None);
    };
    let animator = animator.clone();
    let Some(elements) = call.vm().array_to_vec(array) else {
        return Ok(None);
    };
    let is_int = call.value_class_descriptor(array) == Some("[I");
    let values: Vec<f32> = if is_int {
        elements
            .iter()
            .filter_map(|element| match element {
                DexValue::Int(value) => Some(*value as f32),
                _ => None,
            })
            .collect()
    } else {
        elements.iter().filter_map(float_of).collect()
    };
    with_state(call, &animator, |state| {
        state.values = values;
        state.is_int = is_int;
        state.colors.clear();
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn of_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let (kind, array) = match arguments {
        [array] => (AnimatorKind::Value, array),
        [target, DexValue::String(property), array] => (
            AnimatorKind::Object {
                target: target.clone(),
                property: AnimatedProperty::Name(property.to_string()),
            },
            array,
        ),
        [target, property @ DexValue::Object(_), array] => (
            AnimatorKind::Object {
                target: target.clone(),
                property: AnimatedProperty::Property(property.clone()),
            },
            array,
        ),
        _ => return Ok(None),
    };
    let elements = match array {
        DexValue::Null | DexValue::Int(0) => Vec::new(),
        array => match call.vm().array_to_vec(array) {
            Some(elements) => elements,
            None => return Ok(None),
        },
    };
    let is_int = call.value_class_descriptor(array) == Some("[I");
    let values: Vec<f32> = elements
        .iter()
        .filter_map(|element| match (is_int, element) {
            (true, DexValue::Int(value)) => Some(*value as f32),
            (false, element) => float_of(element),
            _ => None,
        })
        .collect();
    let descriptor = if matches!(kind, AnimatorKind::Value) {
        ANIMATOR
    } else {
        "Landroid/animation/ObjectAnimator;"
    };
    let animator = new_animator(call, descriptor, kind, values, is_int);
    Ok(Some(DexExecutionResult::Value(animator)))
}

pub(crate) fn set_start_delay(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, DexValue::Long(delay), ..]) = call.args() else {
        return Ok(None);
    };
    let (animator, delay) = (animator.clone(), *delay);
    with_state(call, &animator, |state| {
        state.start_delay_millis = delay.max(0)
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn get_start_delay(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(animator) = call.arg(0) else {
        return Ok(None);
    };
    let delay = state_of(call, animator).map_or(0, |state| state.start_delay_millis);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(delay))))
}

pub(super) fn set_repeat_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, DexValue::Int(count)]) = call.args() else {
        return Ok(None);
    };
    let (animator, count) = (animator.clone(), *count);
    with_state(call, &animator, |state| state.repeat_count = count);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn set_repeat_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    let (animator, mode) = (animator.clone(), *mode);
    with_state(call, &animator, |state| state.repeat_mode = mode);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn add_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, listener]) = call.args() else {
        return Ok(None);
    };
    let (animator, listener) = (animator.clone(), listener.clone());
    with_state(call, &animator, |state| state.listeners.push(listener));
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn remove_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, listener]) = call.args() else {
        return Ok(None);
    };
    let (animator, listener) = (animator.clone(), listener.clone());
    with_state(call, &animator, |state| {
        state.listeners.retain(|existing| *existing != listener)
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn add_update_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([animator, listener]) = call.args() else {
        return Ok(None);
    };
    let (animator, listener) = (animator.clone(), listener.clone());
    with_state(call, &animator, |state| {
        state.update_listeners.push(listener)
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn remove_update_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([animator, listener]) = call.args() else {
        return Ok(None);
    };
    let (animator, listener) = (animator.clone(), listener.clone());
    with_state(call, &animator, |state| {
        state
            .update_listeners
            .retain(|existing| *existing != listener)
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn set_interpolator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, interpolator]) = call.args() else {
        return Ok(None);
    };
    let (animator, interpolator) = (animator.clone(), interpolator.clone());
    call.write_field(&animator, &interpolator_field(), interpolator.clone());
    with_state(call, &animator, |state| {
        state.interpolator = call
            .value_is_object_like(&interpolator)
            .then_some(interpolator)
    });
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn set_target(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([animator, new_target]) = call.args() else {
        return Ok(None);
    };
    retarget(call, animator, new_target);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ObjectAnimator.java#setTarget
// cite: frameworks-base AnimatorSet.java#setTarget
fn retarget(call: &FrameworkCall<'_>, animator: &DexValue, new_target: &DexValue) {
    let children = with_state(call, animator, |state| match &mut state.kind {
        AnimatorKind::Object { target, .. } => {
            *target = new_target.clone();
            Vec::new()
        }
        AnimatorKind::Set { children } => children.clone(),
        _ => Vec::new(),
    });
    for child in children {
        retarget(call, &child, new_target);
    }
}

// cite: frameworks-base ValueAnimator.java#ofArgb
// cite: frameworks-base ObjectAnimator.java#ofArgb
pub(super) fn of_argb(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arguments) = call.args() else {
        return Ok(None);
    };
    let (kind, array) = match arguments {
        [array] => (AnimatorKind::Value, array),
        [target, DexValue::String(property), array] => (
            AnimatorKind::Object {
                target: target.clone(),
                property: AnimatedProperty::Name(property.to_string()),
            },
            array,
        ),
        _ => return Ok(None),
    };
    let Some(elements) = call.vm().array_to_vec(array) else {
        return Ok(None);
    };
    let colors: Vec<i32> = elements
        .iter()
        .filter_map(|element| match element {
            DexValue::Int(color) => Some(*color),
            _ => None,
        })
        .collect();
    let descriptor = if matches!(kind, AnimatorKind::Value) {
        ANIMATOR
    } else {
        "Landroid/animation/ObjectAnimator;"
    };
    let positions = (0..colors.len()).map(|index| index as f32).collect();
    let animator = new_animator(call, descriptor, kind, positions, true);
    with_state(call, &animator, |state| state.colors = colors);
    Ok(Some(DexExecutionResult::Value(animator)))
}

#[cfg(test)]
mod tests {
    use super::argb_at;

    // cite: frameworks-base ArgbEvaluator.java#evaluate
    #[test]
    fn argb_mixes_colour_channels_in_linear_light_and_alpha_directly() {
        let colors = [0x0000_0000, 0xffff_ffffu32 as i32];
        assert_eq!(argb_at(&colors, 0.5) as u32, 0x80ba_baba);
        assert_eq!(argb_at(&colors, 1.0) as u32, 0xffff_ffff);
    }
}
