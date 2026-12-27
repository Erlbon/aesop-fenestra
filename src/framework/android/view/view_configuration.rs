use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base ViewConfiguration.java#ViewConfiguration
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/view/ViewConfiguration;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base ViewConfiguration.java#get
        MethodSpec {
            name: "get",
            proto: "(Landroid/content/Context;)Landroid/view/ViewConfiguration;",
            handler: get_instance,
        },
        // cite: frameworks-base ViewConfiguration.java#getScaledTouchSlop, getTouchSlop, getScaledPagingTouchSlop, getScaledDoubleTapSlop, getScaledWindowTouchSlop, getScaledHoverSlop, getScaledMinimumFlingVelocity, getMinimumFlingVelocity, getScaledMaximumFlingVelocity, getMaximumFlingVelocity, getTapTimeout, getLongPressTimeout, getDoubleTapTimeout, getJumpTapTimeout, getPressedStateDuration
        MethodSpec {
            name: "getScaledTouchSlop",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getTouchSlop",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getScaledPagingTouchSlop",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getScaledDoubleTapSlop",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getScaledWindowTouchSlop",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getScaledHoverSlop",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getScaledMinimumFlingVelocity",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getMinimumFlingVelocity",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getScaledMaximumFlingVelocity",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getMaximumFlingVelocity",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getTapTimeout",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getLongPressTimeout",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getDoubleTapTimeout",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getJumpTapTimeout",
            proto: "()I",
            handler: int_metric,
        },
        MethodSpec {
            name: "getPressedStateDuration",
            proto: "()I",
            handler: int_metric,
        },
        // cite: frameworks-base ViewConfiguration.java#shouldShowMenuShortcutsWhenKeyboardPresent
        MethodSpec {
            name: "shouldShowMenuShortcutsWhenKeyboardPresent",
            proto: "()Z",
            handler: return_zero,
        },
        // cite: frameworks-base ViewConfiguration.java#getScrollFriction
        MethodSpec {
            name: "getScrollFriction",
            proto: "()F",
            handler: scroll_friction,
        },
        // cite: frameworks-base ViewConfiguration.java#getScaledHorizontalScrollFactor, getScaledVerticalScrollFactor
        MethodSpec {
            name: "getScaledHorizontalScrollFactor",
            proto: "()F",
            handler: scroll_factor,
        },
        MethodSpec {
            name: "getScaledVerticalScrollFactor",
            proto: "()F",
            handler: scroll_factor,
        },
    ],
}];

fn get_instance(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/ViewConfiguration;.bootstrap"),
    ))))
}

fn int_metric(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = match call.method().name.as_str() {
        "getScaledTouchSlop" | "getTouchSlop" => 8,
        "getScaledPagingTouchSlop" | "getScaledWindowTouchSlop" => 16,
        "getScaledDoubleTapSlop" => 100,
        "getScaledHoverSlop" => 4,
        "getScaledMinimumFlingVelocity" | "getMinimumFlingVelocity" => 50,
        "getScaledMaximumFlingVelocity" | "getMaximumFlingVelocity" => 8000,
        "getTapTimeout" => 100,
        "getLongPressTimeout" => crate::input_dispatcher::LONG_PRESS_TIMEOUT_MILLIS as i32,
        "getJumpTapTimeout" => 500,
        "getDoubleTapTimeout" => 300,
        "getPressedStateDuration" => 64,
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn scroll_friction(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Float(0.015))))
}

fn scroll_factor(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Float(64.0))))
}
