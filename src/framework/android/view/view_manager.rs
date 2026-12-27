use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::view_group::{
    on_start_nested_scroll, request_disallow_intercept_touch_event,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};
use crate::window_manager;

// cite: frameworks-base ViewParent.java#ViewParent
// cite: frameworks-base ViewManager.java#ViewManager
// cite: frameworks-base WindowManager.java#WindowManager, LayoutParams
// cite: frameworks-base WindowManagerImpl.java#WindowManagerImpl
// cite: frameworks-base ViewOutlineProvider.java#ViewOutlineProvider
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewParent;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewParent.java#getParent
            MethodSpec {
                name: "getParent",
                proto: "()Landroid/view/ViewParent;",
                handler: get_parent,
            },
            // cite: frameworks-base ViewParent.java#requestDisallowInterceptTouchEvent
            MethodSpec {
                name: "requestDisallowInterceptTouchEvent",
                proto: "(Z)V",
                handler: request_disallow_intercept_touch_event,
            },
            // cite: frameworks-base ViewParent.java#onStartNestedScroll
            MethodSpec {
                name: "onStartNestedScroll",
                proto: "(Landroid/view/View;Landroid/view/View;I)Z",
                handler: on_start_nested_scroll,
            },
            // cite: frameworks-base ViewParent.java#onDescendantInvalidated
            MethodSpec {
                name: "onDescendantInvalidated",
                proto: "(Landroid/view/View;Landroid/view/View;)V",
                handler: on_descendant_invalidated,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewManager;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewManager.java#addView
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                handler: view_manager_add_view,
            },
            // cite: frameworks-base ViewManager.java#removeView
            MethodSpec {
                name: "removeView",
                proto: "(Landroid/view/View;)V",
                handler: view_manager_remove_view,
            },
            // cite: frameworks-base ViewManager.java#updateViewLayout
            MethodSpec {
                name: "updateViewLayout",
                proto: "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                handler: view_manager_update_view_layout,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/WindowManager;",
        superclass: None,
        interfaces: &["Landroid/view/ViewManager;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base WindowManager.java#getDefaultDisplay
            MethodSpec {
                name: "getDefaultDisplay",
                proto: "()Landroid/view/Display;",
                handler: get_default_display,
            },
            // cite: frameworks-base WindowManager.java#getCurrentWindowMetrics
            MethodSpec {
                name: "getCurrentWindowMetrics",
                proto: "()Landroid/view/WindowMetrics;",
                handler: get_current_window_metrics,
            },
            // cite: frameworks-base WindowManager.java#getMaximumWindowMetrics
            MethodSpec {
                name: "getMaximumWindowMetrics",
                proto: "()Landroid/view/WindowMetrics;",
                handler: get_current_window_metrics,
            },
            // cite: frameworks-base WindowManager.java#removeViewImmediate
            MethodSpec {
                name: "removeViewImmediate",
                proto: "(Landroid/view/View;)V",
                handler: view_manager_remove_view,
            },
            // cite: frameworks-base ViewManager.java#addView, updateViewLayout, removeView
            MethodSpec {
                name: "addView",
                proto: "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                handler: view_manager_add_view,
            },
            MethodSpec {
                name: "updateViewLayout",
                proto: "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                handler: view_manager_update_view_layout,
            },
            MethodSpec {
                name: "removeView",
                proto: "(Landroid/view/View;)V",
                handler: view_manager_remove_view,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/WindowManager$LayoutParams;",
        superclass: Some("Landroid/view/ViewGroup$LayoutParams;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base WindowManager.java#FIRST_APPLICATION_WINDOW, TYPE_BASE_APPLICATION, TYPE_APPLICATION, TYPE_APPLICATION_STARTING, TYPE_DRAWN_APPLICATION, LAST_APPLICATION_WINDOW
            StaticFieldSpec {
                name: "FIRST_APPLICATION_WINDOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FIRST_APPLICATION_WINDOW),
            },
            StaticFieldSpec {
                name: "TYPE_BASE_APPLICATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_BASE_APPLICATION),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_STARTING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_STARTING),
            },
            StaticFieldSpec {
                name: "TYPE_DRAWN_APPLICATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_DRAWN_APPLICATION),
            },
            StaticFieldSpec {
                name: "LAST_APPLICATION_WINDOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::LAST_APPLICATION_WINDOW),
            },
            // cite: frameworks-base WindowManager.java#FIRST_SUB_WINDOW, TYPE_APPLICATION_PANEL, TYPE_APPLICATION_MEDIA, TYPE_APPLICATION_SUB_PANEL, TYPE_APPLICATION_ATTACHED_DIALOG, TYPE_APPLICATION_MEDIA_OVERLAY, TYPE_APPLICATION_ABOVE_SUB_PANEL, LAST_SUB_WINDOW
            StaticFieldSpec {
                name: "FIRST_SUB_WINDOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FIRST_SUB_WINDOW),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_PANEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_PANEL),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_MEDIA",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_MEDIA),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_SUB_PANEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_SUB_PANEL),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_ATTACHED_DIALOG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_ATTACHED_DIALOG),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_MEDIA_OVERLAY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_MEDIA_OVERLAY),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_ABOVE_SUB_PANEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_ABOVE_SUB_PANEL),
            },
            StaticFieldSpec {
                name: "LAST_SUB_WINDOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::LAST_SUB_WINDOW),
            },
            // cite: frameworks-base WindowManager.java#FIRST_SYSTEM_WINDOW, TYPE_STATUS_BAR, TYPE_TOAST, TYPE_SYSTEM_ALERT, TYPE_SYSTEM_OVERLAY, TYPE_SYSTEM_DIALOG, TYPE_INPUT_METHOD, TYPE_INPUT_METHOD_DIALOG, TYPE_WALLPAPER, TYPE_NAVIGATION_BAR, TYPE_APPLICATION_OVERLAY, LAST_SYSTEM_WINDOW
            StaticFieldSpec {
                name: "FIRST_SYSTEM_WINDOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FIRST_SYSTEM_WINDOW),
            },
            StaticFieldSpec {
                name: "TYPE_STATUS_BAR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_STATUS_BAR),
            },
            StaticFieldSpec {
                name: "TYPE_SEARCH_BAR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_SEARCH_BAR),
            },
            StaticFieldSpec {
                name: "TYPE_PHONE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_PHONE),
            },
            StaticFieldSpec {
                name: "TYPE_SYSTEM_ALERT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_SYSTEM_ALERT),
            },
            StaticFieldSpec {
                name: "TYPE_TOAST",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_TOAST),
            },
            StaticFieldSpec {
                name: "TYPE_SYSTEM_OVERLAY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_SYSTEM_OVERLAY),
            },
            StaticFieldSpec {
                name: "TYPE_PRIORITY_PHONE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_PRIORITY_PHONE),
            },
            StaticFieldSpec {
                name: "TYPE_SYSTEM_DIALOG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_SYSTEM_DIALOG),
            },
            StaticFieldSpec {
                name: "TYPE_KEYGUARD_DIALOG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_KEYGUARD_DIALOG),
            },
            StaticFieldSpec {
                name: "TYPE_SYSTEM_ERROR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_SYSTEM_ERROR),
            },
            StaticFieldSpec {
                name: "TYPE_INPUT_METHOD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_INPUT_METHOD),
            },
            StaticFieldSpec {
                name: "TYPE_INPUT_METHOD_DIALOG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_INPUT_METHOD_DIALOG),
            },
            StaticFieldSpec {
                name: "TYPE_WALLPAPER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_WALLPAPER),
            },
            StaticFieldSpec {
                name: "TYPE_NAVIGATION_BAR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_NAVIGATION_BAR),
            },
            StaticFieldSpec {
                name: "TYPE_APPLICATION_OVERLAY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::TYPE_APPLICATION_OVERLAY),
            },
            StaticFieldSpec {
                name: "LAST_SYSTEM_WINDOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::LAST_SYSTEM_WINDOW),
            },
            // cite: frameworks-base WindowManager.java#FLAG_DIM_BEHIND, FLAG_BLUR_BEHIND, FLAG_NOT_FOCUSABLE, FLAG_NOT_TOUCHABLE, FLAG_NOT_TOUCH_MODAL, FLAG_KEEP_SCREEN_ON, FLAG_LAYOUT_IN_SCREEN, FLAG_LAYOUT_NO_LIMITS, FLAG_FULLSCREEN, FLAG_FORCE_NOT_FULLSCREEN, FLAG_SECURE, FLAG_LAYOUT_INSET_DECOR, FLAG_ALT_FOCUSABLE_IM, FLAG_WATCH_OUTSIDE_TOUCH, FLAG_SHOW_WALLPAPER, FLAG_SPLIT_TOUCH, FLAG_HARDWARE_ACCELERATED, FLAG_TRANSLUCENT_STATUS, FLAG_TRANSLUCENT_NAVIGATION, FLAG_LAYOUT_ATTACHED_IN_DECOR, FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS
            StaticFieldSpec {
                name: "FLAG_ALLOW_LOCK_WHILE_SCREEN_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_ALLOW_LOCK_WHILE_SCREEN_ON),
            },
            StaticFieldSpec {
                name: "FLAG_DIM_BEHIND",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_DIM_BEHIND),
            },
            StaticFieldSpec {
                name: "FLAG_BLUR_BEHIND",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_BLUR_BEHIND),
            },
            StaticFieldSpec {
                name: "FLAG_NOT_FOCUSABLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_NOT_FOCUSABLE),
            },
            StaticFieldSpec {
                name: "FLAG_NOT_TOUCHABLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_NOT_TOUCHABLE),
            },
            StaticFieldSpec {
                name: "FLAG_NOT_TOUCH_MODAL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_NOT_TOUCH_MODAL),
            },
            StaticFieldSpec {
                name: "FLAG_KEEP_SCREEN_ON",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_KEEP_SCREEN_ON),
            },
            StaticFieldSpec {
                name: "FLAG_LAYOUT_IN_SCREEN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_LAYOUT_IN_SCREEN),
            },
            StaticFieldSpec {
                name: "FLAG_LAYOUT_NO_LIMITS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_LAYOUT_NO_LIMITS),
            },
            StaticFieldSpec {
                name: "FLAG_FULLSCREEN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_FULLSCREEN),
            },
            StaticFieldSpec {
                name: "FLAG_FORCE_NOT_FULLSCREEN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_FORCE_NOT_FULLSCREEN),
            },
            StaticFieldSpec {
                name: "FLAG_SECURE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_SECURE),
            },
            StaticFieldSpec {
                name: "FLAG_SCALED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_SCALED),
            },
            StaticFieldSpec {
                name: "FLAG_IGNORE_CHEEK_PRESSES",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_IGNORE_CHEEK_PRESSES),
            },
            StaticFieldSpec {
                name: "FLAG_LAYOUT_INSET_DECOR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_LAYOUT_INSET_DECOR),
            },
            StaticFieldSpec {
                name: "FLAG_ALT_FOCUSABLE_IM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_ALT_FOCUSABLE_IM),
            },
            StaticFieldSpec {
                name: "FLAG_WATCH_OUTSIDE_TOUCH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_WATCH_OUTSIDE_TOUCH),
            },
            StaticFieldSpec {
                name: "FLAG_SHOW_WALLPAPER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_SHOW_WALLPAPER),
            },
            StaticFieldSpec {
                name: "FLAG_SPLIT_TOUCH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_SPLIT_TOUCH),
            },
            StaticFieldSpec {
                name: "FLAG_HARDWARE_ACCELERATED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_HARDWARE_ACCELERATED),
            },
            StaticFieldSpec {
                name: "FLAG_TRANSLUCENT_STATUS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_TRANSLUCENT_STATUS),
            },
            StaticFieldSpec {
                name: "FLAG_TRANSLUCENT_NAVIGATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_TRANSLUCENT_NAVIGATION),
            },
            StaticFieldSpec {
                name: "FLAG_LAYOUT_ATTACHED_IN_DECOR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_LAYOUT_ATTACHED_IN_DECOR),
            },
            StaticFieldSpec {
                name: "FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS),
            },
            // cite: frameworks-base WindowManager.java#SOFT_INPUT_STATE_UNSPECIFIED, SOFT_INPUT_STATE_UNCHANGED, SOFT_INPUT_STATE_HIDDEN, SOFT_INPUT_STATE_ALWAYS_HIDDEN, SOFT_INPUT_STATE_VISIBLE, SOFT_INPUT_STATE_ALWAYS_VISIBLE, SOFT_INPUT_ADJUST_UNSPECIFIED, SOFT_INPUT_ADJUST_RESIZE, SOFT_INPUT_ADJUST_PAN, SOFT_INPUT_ADJUST_NOTHING, SOFT_INPUT_IS_FORWARD_NAVIGATION
            StaticFieldSpec {
                name: "SOFT_INPUT_STATE_UNSPECIFIED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_STATE_UNSPECIFIED),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_STATE_UNCHANGED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_STATE_UNCHANGED),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_STATE_HIDDEN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_STATE_HIDDEN),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_STATE_ALWAYS_HIDDEN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_STATE_ALWAYS_HIDDEN),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_STATE_VISIBLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_STATE_VISIBLE),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_STATE_ALWAYS_VISIBLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_STATE_ALWAYS_VISIBLE),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_ADJUST_UNSPECIFIED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_ADJUST_UNSPECIFIED),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_ADJUST_RESIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_ADJUST_RESIZE),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_ADJUST_PAN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_ADJUST_PAN),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_ADJUST_NOTHING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_ADJUST_NOTHING),
            },
            StaticFieldSpec {
                name: "SOFT_INPUT_IS_FORWARD_NAVIGATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(window_manager::SOFT_INPUT_IS_FORWARD_NAVIGATION),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base WindowManager.java#LayoutParams
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: layout_params_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: layout_params_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(II)V",
                handler: layout_params_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(III)V",
                handler: layout_params_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(IIIII)V",
                handler: layout_params_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(IIIIIII)V",
                handler: layout_params_init,
            },
            // cite: frameworks-base WindowManager.java#copyFrom
            MethodSpec {
                name: "copyFrom",
                proto: "(Landroid/view/WindowManager$LayoutParams;)I",
                handler: layout_params_copy_from,
            },
            // cite: frameworks-base WindowManager.java#setTitle
            MethodSpec {
                name: "setTitle",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: layout_params_set_title,
            },
            // cite: frameworks-base WindowManager.java#getTitle
            MethodSpec {
                name: "getTitle",
                proto: "()Ljava/lang/CharSequence;",
                handler: layout_params_get_title,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/WindowManagerImpl;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/view/WindowManager;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewOutlineProvider;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewOutlineProvider.java#ViewOutlineProvider
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn get_parent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().read_view_parent(inv))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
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

// cite: frameworks-base WindowManagerGlobal.java#addView
// cite: frameworks-base ViewRootImpl.java#setView
fn view_manager_add_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let view = invocation.arguments.get(1).cloned();
    let was_attached = view
        .as_ref()
        .is_some_and(|v| call.vm().view_value_is_attached_to_window(v));
    if call.vm().view_manager_add_view(invocation).is_none() {
        return Ok(None);
    }
    if let Some(view) = view {
        if !was_attached && call.vm().view_value_is_attached_to_window(&view) {
            let depth = call.depth();
            call.vm().dispatch_view_attached_to_window(&view, depth)?;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn view_manager_remove_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_manager_remove_view(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn view_manager_update_view_layout(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_manager_update_view_layout(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_default_display(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/Display;.bootstrap"),
    ))))
}

fn get_current_window_metrics(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .current_window_metrics(invocation)
        .map(DexExecutionResult::Value))
}

fn layout_params_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .init_window_manager_layout_params(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn layout_params_copy_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let src = window_manager::read_layout_params_from_vm(call.vm(), &args[1]);
    let dst = window_manager::read_layout_params_from_vm(call.vm(), &args[0]);
    let changed = i32::from(src != dst);
    window_manager::write_layout_params_to_vm(call.vm(), &args[0], &src);
    Ok(Some(DexExecutionResult::Int(changed)))
}

fn layout_params_set_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .window_manager_layout_params_set_title(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn layout_params_get_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .window_manager_layout_params_title(invocation)
        .map(DexExecutionResult::Value))
}
