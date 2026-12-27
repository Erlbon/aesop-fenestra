use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::saved_state;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base ViewGroup.java#ViewGroup, LayoutParams, MarginLayoutParams, OnHierarchyChangeListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewGroup;",
        superclass: Some("Landroid/view/View;"),
        interfaces: &["Landroid/view/ViewParent;", "Landroid/view/ViewManager;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base ViewGroup.java#FOCUS_BEFORE_DESCENDANTS, FOCUS_AFTER_DESCENDANTS, FOCUS_BLOCK_DESCENDANTS
            StaticFieldSpec {
                name: "FOCUS_BEFORE_DESCENDANTS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x20000),
            },
            StaticFieldSpec {
                name: "FOCUS_AFTER_DESCENDANTS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x40000),
            },
            StaticFieldSpec {
                name: "FOCUS_BLOCK_DESCENDANTS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x60000),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewGroup.java#ViewGroup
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
            // cite: frameworks-base ViewGroup.java#onAttachedToWindow, onDetachedFromWindow
            MethodSpec {
                name: "onAttachedToWindow",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onDetachedFromWindow",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base ViewGroup.java#requestDisallowInterceptTouchEvent, FLAG_DISALLOW_INTERCEPT
            MethodSpec {
                name: "requestDisallowInterceptTouchEvent",
                proto: "(Z)V",
                handler: request_disallow_intercept_touch_event,
            },
            // cite: frameworks-base ViewGroup.java#onStartNestedScroll
            MethodSpec {
                name: "onStartNestedScroll",
                proto: "(Landroid/view/View;Landroid/view/View;I)Z",
                handler: on_start_nested_scroll,
            },
            // cite: frameworks-base ViewGroup.java#dispatchTouchEvent, onInterceptTouchEvent, dispatchHoverEvent, dispatchGenericMotionEvent
            MethodSpec {
                name: "dispatchTouchEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_touch_event,
            },
            MethodSpec {
                name: "onInterceptTouchEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: on_intercept_touch_event,
            },
            MethodSpec {
                name: "dispatchHoverEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_hover_event,
            },
            MethodSpec {
                name: "dispatchGenericMotionEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_generic_motion_event,
            },
            // cite: frameworks-base ViewGroup.java#onDescendantInvalidated
            MethodSpec {
                name: "onDescendantInvalidated",
                proto: "(Landroid/view/View;Landroid/view/View;)V",
                handler: on_descendant_invalidated,
            },
            // cite: frameworks-base ViewGroup.java#onLayout, dispatchDraw
            MethodSpec {
                name: "onLayout",
                proto: "(ZIIII)V",
                handler: on_layout,
            },
            MethodSpec {
                name: "draw",
                proto: "(Landroid/graphics/Canvas;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onDraw",
                proto: "(Landroid/graphics/Canvas;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "dispatchDraw",
                proto: "(Landroid/graphics/Canvas;)V",
                handler: noop_void,
            },
            // cite: frameworks-base ViewGroup.java#generateDefaultLayoutParams, checkLayoutParams
            MethodSpec {
                name: "generateDefaultLayoutParams",
                proto: "()Landroid/view/ViewGroup$LayoutParams;",
                handler: generate_default_layout_params,
            },
            MethodSpec {
                name: "checkLayoutParams",
                proto: "(Landroid/view/ViewGroup$LayoutParams;)Z",
                handler: check_layout_params,
            },
            // cite: frameworks-base ViewGroup.java#requestFocus, clearFocus, focusableViewAvailable, shouldDelayChildPressedState
            MethodSpec {
                name: "requestFocus",
                proto: "()Z",
                handler: request_focus,
            },
            MethodSpec {
                name: "requestFocus",
                proto: "(I)Z",
                handler: request_focus,
            },
            MethodSpec {
                name: "requestFocus",
                proto: "(ILandroid/graphics/Rect;)Z",
                handler: request_focus,
            },
            MethodSpec {
                name: "clearFocus",
                proto: "()V",
                handler: clear_focus,
            },
            // cite: frameworks-base ViewGroup.java#getFocusedChild, hasFocusable
            MethodSpec {
                name: "getFocusedChild",
                proto: "()Landroid/view/View;",
                handler: get_focused_child,
            },
            MethodSpec {
                name: "hasFocusable",
                proto: "()Z",
                handler: view_group_has_focusable,
            },
            MethodSpec {
                name: "focusableViewAvailable",
                proto: "(Landroid/view/View;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "shouldDelayChildPressedState",
                proto: "()Z",
                handler: should_delay_child_pressed_state,
            },
            // cite: frameworks-base ViewGroup.java#setOnHierarchyChangeListener
            MethodSpec {
                name: "setOnHierarchyChangeListener",
                proto: "(Landroid/view/ViewGroup$OnHierarchyChangeListener;)V",
                handler: set_on_hierarchy_change_listener,
            },
            // cite: frameworks-base ViewGroup.java#removeAllViews, removeView, removeViewAt, detachViewFromParent, detachViewsFromParent, detachAllViewsFromParent, attachViewToParent, removeDetachedView
            MethodSpec {
                name: "removeAllViews",
                proto: "()V",
                handler: remove_all_views,
            },
            MethodSpec {
                name: "removeView",
                proto: "(Landroid/view/View;)V",
                handler: remove_view,
            },
            MethodSpec {
                name: "removeViewAt",
                proto: "(I)V",
                handler: remove_view_at,
            },
            MethodSpec {
                name: "detachViewFromParent",
                proto: "(I)V",
                handler: detach_view_from_parent_at,
            },
            MethodSpec {
                name: "detachViewFromParent",
                proto: "(Landroid/view/View;)V",
                handler: detach_view_from_parent_view,
            },
            MethodSpec {
                name: "detachViewsFromParent",
                proto: "(II)V",
                handler: detach_views_from_parent,
            },
            MethodSpec {
                name: "detachAllViewsFromParent",
                proto: "()V",
                handler: detach_all_views_from_parent,
            },
            MethodSpec {
                name: "attachViewToParent",
                proto: "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;)V",
                handler: attach_view_to_parent,
            },
            MethodSpec {
                name: "removeDetachedView",
                proto: "(Landroid/view/View;Z)V",
                handler: remove_detached_view,
            },
            // cite: frameworks-base ViewGroup.java#addView, addViewInLayout
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;)V",
                handler: add_view,
            },
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                handler: add_view_with_layout_params,
            },
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;II)V",
                handler: add_view_with_size,
            },
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;I)V",
                handler: add_view_at_index,
            },
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;)V",
                handler: add_view_at_index_with_params,
            },
            MethodSpec {
                name: "addViewInLayout",
                proto: "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;Z)Z",
                handler: add_view_in_layout,
            },
            // cite: frameworks-base ViewGroup.java#getChildCount, getChildAt
            MethodSpec {
                name: "getChildCount",
                proto: "()I",
                handler: get_child_count,
            },
            MethodSpec {
                name: "getChildAt",
                proto: "(I)Landroid/view/View;",
                handler: get_child_at,
            },
            // cite: frameworks-base ViewGroup.java#indexOfChild
            MethodSpec {
                name: "indexOfChild",
                proto: "(Landroid/view/View;)I",
                handler: index_of_child,
            },
            // cite: frameworks-base ViewGroup.java#dispatchSaveInstanceState, dispatchRestoreInstanceState, dispatchFreezeSelfOnly, dispatchThawSelfOnly
            MethodSpec {
                name: "dispatchSaveInstanceState",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::dispatch_save_to_group,
            },
            MethodSpec {
                name: "dispatchRestoreInstanceState",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::dispatch_restore_to_group,
            },
            MethodSpec {
                name: "dispatchFreezeSelfOnly",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::dispatch_save,
            },
            MethodSpec {
                name: "dispatchThawSelfOnly",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::dispatch_restore,
            },
            // cite: frameworks-base ViewGroup.java#setDescendantFocusability, getDescendantFocusability
            MethodSpec {
                name: "setDescendantFocusability",
                proto: "(I)V",
                handler: set_descendant_focusability,
            },
            MethodSpec {
                name: "getDescendantFocusability",
                proto: "()I",
                handler: get_descendant_focusability,
            },
            // cite: frameworks-base ViewGroup.java#setClipChildren, getClipChildren, setClipToPadding, getClipToPadding
            MethodSpec {
                name: "setClipChildren",
                proto: "(Z)V",
                handler: set_clip_flag,
            },
            MethodSpec {
                name: "setClipToPadding",
                proto: "(Z)V",
                handler: set_clip_flag,
            },
            MethodSpec {
                name: "getClipChildren",
                proto: "()Z",
                handler: get_clip_flag,
            },
            MethodSpec {
                name: "getClipToPadding",
                proto: "()Z",
                handler: get_clip_flag,
            },
            // cite: frameworks-base ViewGroup.java#requestLayout, setLayoutTransition
            MethodSpec {
                name: "requestLayout",
                proto: "()V",
                handler: request_layout,
            },
            MethodSpec {
                name: "setLayoutTransition",
                proto: "(Landroid/animation/LayoutTransition;)V",
                handler: set_layout_transition,
            },
            // cite: frameworks-base ViewGroup.java#getLayoutTransition
            MethodSpec {
                name: "getLayoutTransition",
                proto: "()Landroid/animation/LayoutTransition;",
                handler: get_layout_transition,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewGroup$LayoutParams;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewGroup.java#LayoutParams
            MethodSpec {
                name: "<init>",
                proto: "(II)V",
                handler: layout_params_init_size,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewGroup$MarginLayoutParams;",
        superclass: Some("Landroid/view/ViewGroup$LayoutParams;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewGroup.java#MarginLayoutParams
            MethodSpec {
                name: "<init>",
                proto: "(II)V",
                handler: layout_params_init_size,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: margin_layout_params_init_from_attributes,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/view/ViewGroup$MarginLayoutParams;)V",
                handler: margin_layout_params_init_copy,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/view/ViewGroup$LayoutParams;)V",
                handler: margin_layout_params_init_from_layout_params,
            },
            // cite: frameworks-base ViewGroup.java#setMargins
            MethodSpec {
                name: "setMargins",
                proto: "(IIII)V",
                handler: set_margins,
            },
            // cite: frameworks-base ViewGroup.java#setMarginStart, setMarginEnd, doResolveMargins
            MethodSpec {
                name: "setMarginStart",
                proto: "(I)V",
                handler: set_margin_start,
            },
            MethodSpec {
                name: "setMarginEnd",
                proto: "(I)V",
                handler: set_margin_end,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewGroup$OnHierarchyChangeListener;",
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

fn view_group_field(type_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn clip_field(method_name: &str) -> DexFieldId {
    let name = if method_name.ends_with("ClipChildren") {
        "clipChildren"
    } else {
        "clipToPadding"
    };
    view_group_field("Z", name)
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn on_start_nested_scroll(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

pub(super) fn request_disallow_intercept_touch_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(disallow) = args[1] else {
        return Ok(None);
    };
    let field = view_group_field("Z", "disallowIntercept");
    let current = call.vm().read_stored_instance_field(&args[0], &field);
    if matches!(current, Some(DexValue::Int(value)) if value != 0) == (disallow != 0) {
        return Ok(Some(DexExecutionResult::Void));
    }
    call.write_field(&args[0], &field, DexValue::Int(i32::from(disallow != 0)));
    if let Some(parent) = call.vm().view_ancestors(&args[0]).first() {
        if call
            .vm()
            .value_matches_type(parent, "Landroid/view/ViewParent;")
        {
            call.vm().call_java_method(
                parent,
                "requestDisallowInterceptTouchEvent",
                &["Z"],
                "V",
                &[DexValue::Int(i32::from(disallow != 0))],
                call.depth(),
            )?;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn on_intercept_touch_event(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn dispatch_touch_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let handled = crate::input_dispatcher::dispatch_view_touch_event_default(
        call.vm(),
        &args[0],
        &args[1],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn dispatch_hover_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let handled = crate::input_dispatcher::dispatch_view_hover_event_default(
        call.vm(),
        &args[0],
        &args[1],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn dispatch_generic_motion_event(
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
    let handled = crate::input_dispatcher::dispatch_view_generic_motion_event_default(
        call.vm(),
        &args[0],
        &args[1],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn on_descendant_invalidated(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_parent_on_descendant_invalidated(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn on_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_on_layout(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn generate_default_layout_params(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().generate_default_layout_params(),
    )))
}

fn check_layout_params(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_check_layout_params(invocation)
        .map(DexExecutionResult::Int))
}

fn request_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(view) = args.first() else {
        return Ok(None);
    };
    if !call.value_is_object_like(view) {
        return Ok(None);
    }
    let direction = match args.get(1) {
        Some(DexValue::Int(dir)) => *dir,
        _ => crate::input_dispatcher::FOCUS_DOWN,
    };
    let _ = crate::input_dispatcher::set_focused_view_with_callbacks(
        call.vm(),
        Some(view.clone()),
        direction,
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(1)))
}

fn clear_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(view) = args.first() else {
        return Ok(None);
    };
    if !call.value_is_object_like(view) {
        return Ok(None);
    }
    let is_focused = call.vm().focused_view().is_some_and(|focused| {
        crate::framework::helpers::map_identity_key(&focused)
            == crate::framework::helpers::map_identity_key(view)
    });
    if is_focused {
        let _ = crate::input_dispatcher::set_focused_view_with_callbacks(
            call.vm(),
            None,
            crate::input_dispatcher::FOCUS_DOWN,
            call.depth(),
        )?;
    } else {
        call.vm().write_stored_instance_field(
            view,
            &DexFieldId {
                class_descriptor: "Landroid/view/View;".to_owned(),
                type_descriptor: "Z".to_owned(),
                name: "focused".to_owned(),
            },
            DexValue::Int(0),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#indexOfChild
fn index_of_child(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, child]) = call.args() else {
        return Ok(None);
    };
    let idx = call
        .vm()
        .framework()
        .view
        .borrow()
        .view_group_children
        .get_value(receiver)
        .and_then(|children| children.iter().position(|entry| entry == child))
        .map_or(-1, |pos| pos as i32);
    Ok(Some(DexExecutionResult::Int(idx)))
}

// cite: frameworks-base ViewGroup.java#getFocusedChild
fn get_focused_child(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let receiver_key = crate::framework::helpers::map_identity_key(receiver);
    let view_state = call.vm().framework().view.borrow();
    let Some(mut cursor) = view_state.focused_view.clone() else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let mut visited = std::collections::HashSet::new();
    while visited.insert(crate::framework::helpers::map_identity_key(&cursor)) {
        let Some(parent) = view_state.view_parents.get_value(&cursor) else {
            break;
        };
        if crate::framework::helpers::map_identity_key(parent) == receiver_key {
            return Ok(Some(DexExecutionResult::Value(cursor)));
        }
        cursor = parent.clone();
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base ViewGroup.java#hasFocusable
fn view_group_has_focusable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let vis_field = DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "visibility".to_owned(),
    };
    let focus_field = DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "focusable".to_owned(),
    };
    let mut stack = vec![receiver];
    let mut visited = std::collections::HashSet::new();
    while let Some(node) = stack.pop() {
        let node_key = crate::framework::helpers::map_identity_key(&node);
        if !visited.insert(node_key) {
            continue;
        }
        let visibility = match call.read_field(&node, &vis_field) {
            Some(DexValue::Int(v)) => v,
            _ => 0,
        };
        if visibility != 0 {
            continue;
        }
        if matches!(call.read_field(&node, &focus_field), Some(DexValue::Int(v)) if v != 0) {
            return Ok(Some(DexExecutionResult::Int(1)));
        }
        if let Some(children) = call.view().view_group_children.get_value(&node) {
            stack.extend(children.iter().cloned());
        }
    }
    Ok(Some(DexExecutionResult::Int(0)))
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

fn set_on_hierarchy_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_hierarchy_change_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_all_views(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().view_group_remove_all_views(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn remove_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_remove_view(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_view_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_remove_view_at(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#detachViewFromParent
fn detach_view_from_parent_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([group, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let index = *index;
    let group_key = crate::framework::helpers::map_identity_key(group);
    let mut view = call.vm().framework().view.borrow_mut();
    let len = view.view_group_children.get(&group_key).map_or(0, Vec::len);
    let Ok(idx) = usize::try_from(index) else {
        drop(view);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    if idx >= len {
        drop(view);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    }
    if let Some(children) = view.view_group_children.get_mut(&group_key) {
        let child = children.remove(idx);
        view.view_parents
            .remove(&crate::framework::helpers::map_identity_key(&child));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#detachViewFromParent
fn detach_view_from_parent_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([group, child]) = call.args() else {
        return Ok(None);
    };
    let group_key = crate::framework::helpers::map_identity_key(group);
    let child_key = crate::framework::helpers::map_identity_key(child);
    let mut view = call.vm().framework().view.borrow_mut();
    let mut removed = false;
    if let Some(children) = view.view_group_children.get_mut(&group_key) {
        if let Some(pos) = children
            .iter()
            .position(|c| crate::framework::helpers::map_identity_key(c) == child_key)
        {
            children.remove(pos);
            removed = true;
        }
    }
    if removed {
        view.view_parents.remove(&child_key);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#detachViewsFromParent
fn detach_views_from_parent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([group, DexValue::Int(start), DexValue::Int(count)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(start), Ok(count)) = (usize::try_from(*start), usize::try_from(*count)) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let group_key = crate::framework::helpers::map_identity_key(group);
    let mut view = call.vm().framework().view.borrow_mut();
    let mut removed = Vec::new();
    if let Some(children) = view.view_group_children.get_mut(&group_key) {
        if start < children.len() {
            let end = start.saturating_add(count).min(children.len());
            removed.extend(children.drain(start..end));
        }
    }
    for child in removed {
        view.view_parents
            .remove(&crate::framework::helpers::map_identity_key(&child));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#detachAllViewsFromParent
fn detach_all_views_from_parent(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([group]) = call.args() else {
        return Ok(None);
    };
    let group_key = crate::framework::helpers::map_identity_key(group);
    let mut view = call.vm().framework().view.borrow_mut();
    let removed = view
        .view_group_children
        .get_mut(&group_key)
        .map(std::mem::take)
        .unwrap_or_default();
    for child in removed {
        view.view_parents
            .remove(&crate::framework::helpers::map_identity_key(&child));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#attachViewToParent
fn attach_view_to_parent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([group, child, DexValue::Int(index), params]) = call.args() else {
        return Ok(None);
    };
    if matches!(child, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let group = group.clone();
    let child = child.clone();
    let index = *index;
    let params = params.clone();
    let group_key = crate::framework::helpers::map_identity_key(&group);
    let child_key = crate::framework::helpers::map_identity_key(&child);
    {
        let mut view = call.vm().framework().view.borrow_mut();
        if view.view_parents.contains_key(&child_key) {
            drop(view);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        let siblings = view.view_group_children.entry(group_key).or_default();
        if siblings
            .iter()
            .any(|c| crate::framework::helpers::map_identity_key(c) == child_key)
        {
            drop(view);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        let insert_index = if index < 0 {
            if index != -1 {
                drop(view);
                return Ok(Some(DexExecutionResult::Throw(
                    call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
                )));
            }
            siblings.len()
        } else {
            let idx = index as usize;
            if idx > siblings.len() {
                drop(view);
                return Ok(Some(DexExecutionResult::Throw(
                    call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
                )));
            }
            idx
        };
        siblings.insert(insert_index, child.clone());
        view.view_parents.insert(child_key, group);
        view.request_layout_traversal();
    }
    if crate::framework::helpers::dex_value_is_object_like(&params) {
        call.vm().write_stored_instance_field(
            &child,
            &crate::framework::android::view::impls::helpers::view_layout_params_field(),
            params,
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#removeDetachedView
fn remove_detached_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([group, child, _]) = call.args() else {
        return Ok(None);
    };
    if matches!(child, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let group_key = crate::framework::helpers::map_identity_key(group);
    let child_key = crate::framework::helpers::map_identity_key(child);
    let mut view = call.vm().framework().view.borrow_mut();
    if view
        .view_parents
        .get(&child_key)
        .is_some_and(|p| crate::framework::helpers::map_identity_key(p) == group_key)
    {
        view.view_parents.remove(&child_key);
    }
    let clear_focus = view.focused_view.as_ref().is_some_and(|focused| {
        let mut cursor = focused.clone();
        let mut visited = std::collections::HashSet::new();
        while visited.insert(crate::framework::helpers::map_identity_key(&cursor)) {
            if crate::framework::helpers::map_identity_key(&cursor) == child_key {
                return true;
            }
            let Some(parent) = view.view_parents.get_value(&cursor).cloned() else {
                break;
            };
            cursor = parent;
        }
        false
    });
    if clear_focus {
        view.focused_view = None;
    }
    view.request_draw_traversal();
    Ok(Some(DexExecutionResult::Void))
}

fn add_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().view_group_add_view(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn add_view_with_layout_params(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_add_view_with_layout_params(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#addView
fn add_view_with_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation().cloned() else {
        return Ok(None);
    };
    let [group, child, DexValue::Int(width), DexValue::Int(height)] =
        invocation.arguments.as_slice()
    else {
        return Ok(None);
    };
    let params = call.alloc_object("Landroid/view/ViewGroup$LayoutParams;");
    call.write_field(
        &params,
        &DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "width".to_owned(),
        },
        DexValue::Int(*width),
    );
    call.write_field(
        &params,
        &DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "height".to_owned(),
        },
        DexValue::Int(*height),
    );
    let forward = crate::dex_interpreter::DexInvocation {
        arguments: smallvec::smallvec![group.clone(), child.clone(), params],
        ..invocation
    };
    Ok(call
        .vm()
        .view_group_add_view_with_layout_params(&forward)
        .map(|()| DexExecutionResult::Void))
}

fn add_view_at_index(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_add_view_at_index(invocation, false)
        .map(|()| DexExecutionResult::Void))
}

fn add_view_at_index_with_params(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_add_view_at_index(invocation, true)
        .map(|()| DexExecutionResult::Void))
}

fn add_view_in_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_add_view_in_layout(invocation)
        .map(DexExecutionResult::Int))
}

fn get_child_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().view_group_child_count(inv))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

fn get_child_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_group_child_at(invocation)
        .map(DexExecutionResult::Value))
}

fn set_descendant_focusability(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field(invocation, &view_group_field("I", "descendantFocusability"))
        .map(|()| DexExecutionResult::Void))
}

fn get_descendant_focusability(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(
            invocation,
            &view_group_field("I", "descendantFocusability"),
            0,
        )
        .map(DexExecutionResult::Int))
}

fn set_clip_flag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field(invocation, &clip_field(call.method().name.as_str()))
        .map(|()| DexExecutionResult::Void))
}

fn get_clip_flag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(invocation, &clip_field(call.method().name.as_str()), 1)
        .map(DexExecutionResult::Int))
}

fn layout_transition_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        type_descriptor: "Landroid/animation/LayoutTransition;".to_owned(),
        name: "mTransition".to_owned(),
    }
}

// cite: frameworks-base ViewGroup.java#setLayoutTransition
fn set_layout_transition(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, transition]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let transition = match transition {
        DexValue::Int(0) => DexValue::Null,
        other => other.clone(),
    };
    call.write_field(&receiver, &layout_transition_field(), transition);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#getLayoutTransition
fn get_layout_transition(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let transition = match call.read_field(&receiver, &layout_transition_field()) {
        Some(DexValue::Int(0)) | None => DexValue::Null,
        Some(other) => other,
    };
    Ok(Some(DexExecutionResult::Value(transition)))
}

fn request_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().write_view_layout_requested(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn layout_params_init_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_group_layout_params_size(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_margin(call: &mut FrameworkCall<'_>, side: &str) -> Result<Option<DexExecutionResult>> {
    let Some([params, value @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        params,
        &DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup$MarginLayoutParams;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: side.to_owned(),
        },
        value.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn set_margin_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_margin(call, "leftMargin")
}

fn set_margin_end(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_margin(call, "rightMargin")
}

fn set_margins(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_group_margin_layout_params_margins(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#MarginLayoutParams, setBaseAttributes
fn margin_layout_params_init_from_attributes(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _, attrs]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .init_margin_layout_params_from_attributes(receiver, attrs)?
        .then_some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#MarginLayoutParams
fn margin_layout_params_init_from_layout_params(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, source]) = call.args() else {
        return Ok(None);
    };
    if matches!(source, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let receiver = receiver.clone();
    let source = source.clone();
    for name in ["width", "height"] {
        let field = DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: name.to_owned(),
        };
        if let Some(val) = call.read_field(&source, &field) {
            call.write_field(&receiver, &field, val);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ViewGroup.java#MarginLayoutParams
fn margin_layout_params_init_copy(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, source]) = call.args() else {
        return Ok(None);
    };
    if matches!(source, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let receiver = receiver.clone();
    let source = source.clone();
    for name in ["width", "height"] {
        let field = DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: name.to_owned(),
        };
        if let Some(val) = call.read_field(&source, &field) {
            call.write_field(&receiver, &field, val);
        }
    }
    for name in ["leftMargin", "topMargin", "rightMargin", "bottomMargin"] {
        let field = DexFieldId {
            class_descriptor: "Landroid/view/ViewGroup$MarginLayoutParams;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: name.to_owned(),
        };
        if let Some(val) = call.read_field(&source, &field) {
            call.write_field(&receiver, &field, val);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}
