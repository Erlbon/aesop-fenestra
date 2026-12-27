use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::util::display_metrics::BOOTSTRAP_DISPLAY_DENSITY;
use crate::framework::state::WindowLayoutParams;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};
use crate::input_dispatcher::{
    dispatch_view_generic_motion_event, dispatch_view_hover_event, dispatch_view_touch_event,
    read_motion_event_data, resolve_dispatch_root, ACTION_HOVER_ENTER, ACTION_HOVER_EXIT,
    ACTION_HOVER_MOVE, ACTION_MASK,
};
use crate::window_manager;

// cite: frameworks-base Window.java#Window, Callback, FEATURE_OPTIONS_PANEL, FEATURE_NO_TITLE, FEATURE_PROGRESS, FEATURE_LEFT_ICON, FEATURE_RIGHT_ICON, FEATURE_INDETERMINATE_PROGRESS, FEATURE_CONTEXT_MENU, FEATURE_CUSTOM_TITLE, FEATURE_ACTION_BAR, FEATURE_ACTION_BAR_OVERLAY, FEATURE_ACTION_MODE_OVERLAY, FEATURE_CONTENT_TRANSITIONS, FEATURE_ACTIVITY_TRANSITIONS, ID_ANDROID_CONTENT
// cite: frameworks-base WindowInsetsController.java#WindowInsetsController
// cite: frameworks-base WindowMetrics.java#WindowMetrics
// cite: frameworks-base Display.java#Display
// cite: frameworks-base DecorView.java#DecorView
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Lcom/android/internal/policy/DecorView;",
        superclass: Some("Landroid/widget/FrameLayout;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/Window;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base Window.java#FEATURE_OPTIONS_PANEL, FEATURE_NO_TITLE, FEATURE_CONTEXT_MENU, FEATURE_CUSTOM_TITLE, FEATURE_ACTION_BAR, FEATURE_ACTION_BAR_OVERLAY, FEATURE_ACTION_MODE_OVERLAY, FEATURE_CONTENT_TRANSITIONS, FEATURE_ACTIVITY_TRANSITIONS, ID_ANDROID_CONTENT
            StaticFieldSpec {
                name: "FEATURE_OPTIONS_PANEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "FEATURE_NO_TITLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "FEATURE_CONTEXT_MENU",
                type_descriptor: "I",
                value: StaticFieldValue::Int(6),
            },
            StaticFieldSpec {
                name: "FEATURE_CUSTOM_TITLE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(7),
            },
            StaticFieldSpec {
                name: "FEATURE_ACTION_BAR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(8),
            },
            StaticFieldSpec {
                name: "FEATURE_ACTION_BAR_OVERLAY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(9),
            },
            StaticFieldSpec {
                name: "FEATURE_ACTION_MODE_OVERLAY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(10),
            },
            StaticFieldSpec {
                name: "FEATURE_CONTENT_TRANSITIONS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(12),
            },
            StaticFieldSpec {
                name: "FEATURE_ACTIVITY_TRANSITIONS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(13),
            },
            StaticFieldSpec {
                name: "ID_ANDROID_CONTENT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0102_0002),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Window.java#requestFeature, hasFeature
            MethodSpec {
                name: "requestFeature",
                proto: "(I)Z",
                handler: window_request_feature,
            },
            MethodSpec {
                name: "hasFeature",
                proto: "(I)Z",
                handler: window_has_feature,
            },
            // cite: frameworks-base PhoneWindow.java#getDecorView, peekDecorView
            MethodSpec {
                name: "getDecorView",
                proto: "()Landroid/view/View;",
                handler: window_decor_view,
            },
            MethodSpec {
                name: "peekDecorView",
                proto: "()Landroid/view/View;",
                handler: window_decor_view,
            },
            // cite: frameworks-base Window.java#getCallback, setCallback, getAttributes, setAttributes
            MethodSpec {
                name: "getCallback",
                proto: "()Landroid/view/Window$Callback;",
                handler: window_get_callback,
            },
            MethodSpec {
                name: "setCallback",
                proto: "(Landroid/view/Window$Callback;)V",
                handler: window_set_callback,
            },
            MethodSpec {
                name: "getAttributes",
                proto: "()Landroid/view/WindowManager$LayoutParams;",
                handler: window_get_attributes,
            },
            MethodSpec {
                name: "setAttributes",
                proto: "(Landroid/view/WindowManager$LayoutParams;)V",
                handler: window_set_attributes,
            },
            // cite: frameworks-base Window.java#setDecorFitsSystemWindows, decorFitsSystemWindows, setStatusBarContrastEnforced, setNavigationBarContrastEnforced, isStatusBarContrastEnforced, isNavigationBarContrastEnforced
            MethodSpec {
                name: "setDecorFitsSystemWindows",
                proto: "(Z)V",
                handler: window_set_decor_fits_system_windows,
            },
            MethodSpec {
                name: "decorFitsSystemWindows",
                proto: "()Z",
                handler: window_decor_fits_system_windows,
            },
            MethodSpec {
                name: "setStatusBarContrastEnforced",
                proto: "(Z)V",
                handler: window_set_contrast_enforced,
            },
            MethodSpec {
                name: "setNavigationBarContrastEnforced",
                proto: "(Z)V",
                handler: window_set_contrast_enforced,
            },
            MethodSpec {
                name: "isStatusBarContrastEnforced",
                proto: "()Z",
                handler: window_is_contrast_enforced,
            },
            MethodSpec {
                name: "isNavigationBarContrastEnforced",
                proto: "()Z",
                handler: window_is_contrast_enforced,
            },
            // cite: frameworks-base Window.java#addFlags, clearFlags, setFlags, setLayout, setGravity, setType, setFormat, setDimAmount, setWindowAnimations, setSoftInputMode, setBackgroundDrawableResource, setBackgroundDrawable, setBackgroundBlurRadius
            // cite: frameworks-base PhoneWindow.java#setElevation
            MethodSpec {
                name: "addFlags",
                proto: "(I)V",
                handler: window_add_flags,
            },
            MethodSpec {
                name: "clearFlags",
                proto: "(I)V",
                handler: window_clear_flags,
            },
            MethodSpec {
                name: "setFlags",
                proto: "(II)V",
                handler: window_set_flags,
            },
            MethodSpec {
                name: "setLayout",
                proto: "(II)V",
                handler: window_set_layout,
            },
            MethodSpec {
                name: "setGravity",
                proto: "(I)V",
                handler: window_set_gravity,
            },
            MethodSpec {
                name: "setType",
                proto: "(I)V",
                handler: window_set_type,
            },
            MethodSpec {
                name: "setFormat",
                proto: "(I)V",
                handler: window_set_format,
            },
            MethodSpec {
                name: "setDimAmount",
                proto: "(F)V",
                handler: window_set_dim_amount,
            },
            MethodSpec {
                name: "setWindowAnimations",
                proto: "(I)V",
                handler: window_set_window_animations,
            },
            MethodSpec {
                name: "setSoftInputMode",
                proto: "(I)V",
                handler: window_set_soft_input_mode,
            },
            MethodSpec {
                name: "setBackgroundDrawableResource",
                proto: "(I)V",
                handler: window_set_background_drawable_resource,
            },
            MethodSpec {
                name: "setBackgroundDrawable",
                proto: "(Landroid/graphics/drawable/Drawable;)V",
                handler: window_set_background_drawable,
            },
            MethodSpec {
                name: "setBackgroundBlurRadius",
                proto: "(I)V",
                handler: window_set_background_blur_radius,
            },
            MethodSpec {
                name: "setElevation",
                proto: "(F)V",
                handler: window_set_elevation,
            },
            // cite: frameworks-base Window.java#setStatusBarColor, setNavigationBarColor, getStatusBarColor, getNavigationBarColor
            MethodSpec {
                name: "setStatusBarColor",
                proto: "(I)V",
                handler: window_set_bar_color,
            },
            MethodSpec {
                name: "setNavigationBarColor",
                proto: "(I)V",
                handler: window_set_bar_color,
            },
            MethodSpec {
                name: "getStatusBarColor",
                proto: "()I",
                handler: window_get_bar_color,
            },
            MethodSpec {
                name: "getNavigationBarColor",
                proto: "()I",
                handler: window_get_bar_color,
            },
            // cite: frameworks-base Window.java#findViewById, getCurrentFocus, isFloating, getWindowManager, getInsetsController, setContentView, setCloseOnTouchOutside, setCloseOnTouchOutsideIfNotSet, shouldCloseOnTouch, getOnBackInvokedDispatcher
            MethodSpec {
                name: "findViewById",
                proto: "(I)Landroid/view/View;",
                handler: window_find_view_by_id,
            },
            MethodSpec {
                name: "getCurrentFocus",
                proto: "()Landroid/view/View;",
                handler: window_get_current_focus,
            },
            MethodSpec {
                name: "isFloating",
                proto: "()Z",
                handler: window_is_floating,
            },
            MethodSpec {
                name: "getWindowManager",
                proto: "()Landroid/view/WindowManager;",
                handler: window_get_window_manager,
            },
            MethodSpec {
                name: "getInsetsController",
                proto: "()Landroid/view/WindowInsetsController;",
                handler: window_get_insets_controller,
            },
            MethodSpec {
                name: "setContentView",
                proto: "(Landroid/view/View;)V",
                handler: window_set_content_view,
            },
            MethodSpec {
                name: "setCloseOnTouchOutside",
                proto: "(Z)V",
                handler: window_set_close_on_touch_outside,
            },
            MethodSpec {
                name: "setCloseOnTouchOutsideIfNotSet",
                proto: "(Z)V",
                handler: window_set_close_on_touch_outside_if_not_set,
            },
            MethodSpec {
                name: "shouldCloseOnTouch",
                proto: "(Landroid/content/Context;Landroid/view/MotionEvent;)Z",
                handler: window_should_close_on_touch,
            },
            // cite: frameworks-base PhoneWindow.java#superDispatchKeyEvent, superDispatchKeyShortcutEvent
            MethodSpec {
                name: "superDispatchKeyEvent",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: window_super_dispatch_key_event,
            },
            MethodSpec {
                name: "superDispatchKeyShortcutEvent",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: window_super_dispatch_key_shortcut_event,
            },
            // cite: frameworks-base PhoneWindow.java#superDispatchTouchEvent, superDispatchGenericMotionEvent
            MethodSpec {
                name: "superDispatchTouchEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: window_super_dispatch_touch_event,
            },
            MethodSpec {
                name: "superDispatchGenericMotionEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: window_super_dispatch_generic_motion_event,
            },
            MethodSpec {
                name: "getOnBackInvokedDispatcher",
                proto: "()Landroid/window/OnBackInvokedDispatcher;",
                handler: window_get_on_back_invoked_dispatcher,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/Window$Callback;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Window.java#onContentChanged, onCreatePanelView, onCreatePanelMenu, onPreparePanel
            MethodSpec {
                name: "onContentChanged",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onCreatePanelView",
                proto: "(I)Landroid/view/View;",
                handler: return_null,
            },
            MethodSpec {
                name: "onCreatePanelMenu",
                proto: "(ILandroid/view/Menu;)Z",
                handler: callback_on_create_panel_menu,
            },
            MethodSpec {
                name: "onPreparePanel",
                proto: "(ILandroid/view/View;Landroid/view/Menu;)Z",
                handler: callback_on_prepare_panel,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/WindowInsetsController;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base WindowInsetsController.java#APPEARANCE_LIGHT_STATUS_BARS, APPEARANCE_LIGHT_NAVIGATION_BARS, BEHAVIOR_DEFAULT, BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            StaticFieldSpec {
                name: "APPEARANCE_LIGHT_STATUS_BARS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1 << 3),
            },
            StaticFieldSpec {
                name: "APPEARANCE_LIGHT_NAVIGATION_BARS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1 << 4),
            },
            StaticFieldSpec {
                name: "BEHAVIOR_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base WindowInsetsController.java#setSystemBarsAppearance, getSystemBarsAppearance, show, hide, setSystemBarsBehavior, getSystemBarsBehavior, addOnControllableInsetsChangedListener, removeOnControllableInsetsChangedListener
            MethodSpec {
                name: "setSystemBarsAppearance",
                proto: "(II)V",
                handler: controller_set_system_bars_appearance,
            },
            MethodSpec {
                name: "getSystemBarsAppearance",
                proto: "()I",
                handler: controller_get_system_bars_appearance,
            },
            MethodSpec {
                name: "show",
                proto: "(I)V",
                handler: controller_show,
            },
            MethodSpec {
                name: "hide",
                proto: "(I)V",
                handler: controller_hide,
            },
            MethodSpec {
                name: "setSystemBarsBehavior",
                proto: "(I)V",
                handler: controller_set_system_bars_behavior,
            },
            MethodSpec {
                name: "getSystemBarsBehavior",
                proto: "()I",
                handler: controller_get_system_bars_behavior,
            },
            MethodSpec {
                name: "addOnControllableInsetsChangedListener",
                proto:
                    "(Landroid/view/WindowInsetsController$OnControllableInsetsChangedListener;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "removeOnControllableInsetsChangedListener",
                proto:
                    "(Landroid/view/WindowInsetsController$OnControllableInsetsChangedListener;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/WindowMetrics;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base WindowMetrics.java#getDensity
            MethodSpec {
                name: "getDensity",
                proto: "()F",
                handler: window_metrics_get_density,
            },
            // cite: frameworks-base WindowMetrics.java#getBounds, getWindowInsets
            MethodSpec {
                name: "getBounds",
                proto: "()Landroid/graphics/Rect;",
                handler: window_metrics_get_bounds,
            },
            MethodSpec {
                name: "getWindowInsets",
                proto: "()Landroid/view/WindowInsets;",
                handler: window_metrics_get_window_insets,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/Display;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Display.java#getDisplayId, getSize, getRealSize, getWidth, getHeight, getRotation, getRefreshRate
            MethodSpec {
                name: "getDisplayId",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getSize",
                proto: "(Landroid/graphics/Point;)V",
                handler: display_get_size,
            },
            MethodSpec {
                name: "getRealSize",
                proto: "(Landroid/graphics/Point;)V",
                handler: display_get_size,
            },
            // cite: frameworks-base Display.java#getMetrics, getRealMetrics
            MethodSpec {
                name: "getMetrics",
                proto: "(Landroid/util/DisplayMetrics;)V",
                handler: display_get_metrics,
            },
            MethodSpec {
                name: "getRealMetrics",
                proto: "(Landroid/util/DisplayMetrics;)V",
                handler: display_get_metrics,
            },
            MethodSpec {
                name: "getWidth",
                proto: "()I",
                handler: display_get_width,
            },
            MethodSpec {
                name: "getHeight",
                proto: "()I",
                handler: display_get_height,
            },
            MethodSpec {
                name: "getRotation",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "getRefreshRate",
                proto: "()F",
                handler: display_get_refresh_rate,
            },
            // cite: frameworks-base Display.java#getMode, getSupportedModes
            MethodSpec {
                name: "getMode",
                proto: "()Landroid/view/Display$Mode;",
                handler: display_get_mode,
            },
            MethodSpec {
                name: "getSupportedModes",
                proto: "()[Landroid/view/Display$Mode;",
                handler: display_get_supported_modes,
            },
            // cite: frameworks-base Display.java#isHdr, isWideColorGamut, getPreferredWideGamutColorSpace, getHdrCapabilities
            MethodSpec {
                name: "isHdr",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "isWideColorGamut",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "getPreferredWideGamutColorSpace",
                proto: "()Landroid/graphics/ColorSpace;",
                handler: return_null,
            },
            MethodSpec {
                name: "getHdrCapabilities",
                proto: "()Landroid/view/Display$HdrCapabilities;",
                handler: display_get_hdr_capabilities,
            },
            // cite: frameworks-base Display.java#getName, getFlags, getState
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: display_get_name,
            },
            MethodSpec {
                name: "getFlags",
                proto: "()I",
                handler: display_get_flags,
            },
            MethodSpec {
                name: "getState",
                proto: "()I",
                handler: display_get_state,
            },
        ],
    },
    // cite: frameworks-base Display.java#HdrCapabilities, getSupportedHdrTypes, getDesiredMaxLuminance, getDesiredMaxAverageLuminance, getDesiredMinLuminance
    FrameworkClassSpec {
        descriptor: "Landroid/view/Display$HdrCapabilities;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getSupportedHdrTypes",
                proto: "()[I",
                handler: no_hdr_types,
            },
            MethodSpec {
                name: "getDesiredMaxLuminance",
                proto: "()F",
                handler: invalid_luminance,
            },
            MethodSpec {
                name: "getDesiredMaxAverageLuminance",
                proto: "()F",
                handler: invalid_luminance,
            },
            MethodSpec {
                name: "getDesiredMinLuminance",
                proto: "()F",
                handler: invalid_luminance,
            },
        ],
    },
    // cite: frameworks-base Display.java#Mode, getModeId, getPhysicalWidth, getPhysicalHeight, getRefreshRate, getSupportedHdrTypes
    FrameworkClassSpec {
        descriptor: "Landroid/view/Display$Mode;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getModeId",
                proto: "()I",
                handler: display_mode_id,
            },
            MethodSpec {
                name: "getPhysicalWidth",
                proto: "()I",
                handler: display_get_width,
            },
            MethodSpec {
                name: "getPhysicalHeight",
                proto: "()I",
                handler: display_get_height,
            },
            MethodSpec {
                name: "getSupportedHdrTypes",
                proto: "()[I",
                handler: no_hdr_types,
            },
            MethodSpec {
                name: "getRefreshRate",
                proto: "()F",
                handler: display_get_refresh_rate,
            },
        ],
    },
];

fn only_display_mode() -> DexValue {
    DexValue::Reference("Landroid/view/Display$Mode;.bootstrap".into())
}

fn display_get_mode(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(only_display_mode())))
}

fn display_get_supported_modes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().allocate_filled_array(
            "[Landroid/view/Display$Mode;".to_owned(),
            vec![only_display_mode()],
        ),
    )))
}

// cite: frameworks-base DisplayAdapter.java#NEXT_DISPLAY_MODE_ID
fn display_mode_id(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn display_get_hdr_capabilities(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        "Landroid/view/Display$HdrCapabilities;.bootstrap".into(),
    ))))
}

fn no_hdr_types(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().allocate_filled_array("[I".to_owned(), Vec::new()),
    )))
}

// cite: frameworks-base Display.java#INVALID_LUMINANCE
fn invalid_luminance(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Float(-1.0))))
}

// cite: frameworks-base LocalDisplayAdapter.java#getDisplayDeviceInfoLocked
// cite: frameworks-base strings.xml#display_manager_built_in_display_name
fn display_get_name(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        "Built-in Screen".into(),
    ))))
}

// cite: frameworks-base Display.java#FLAG_TRUSTED
// cite: frameworks-base LocalDisplayAdapter.java#getDisplayDeviceInfoLocked
fn display_get_flags(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1 << 7)))
}

// cite: frameworks-base Display.java#STATE_ON
fn display_get_state(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(2)))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn window_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn window_features_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "features".to_owned(),
    }
}

fn window_attrs_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        type_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        name: "attributes".to_owned(),
    }
}

fn window_record_key_for_window(call: &FrameworkCall<'_>, window: &DexValue) -> String {
    if let DexValue::Reference(raw) = window {
        if let Some(key) = raw.strip_prefix("Landroid/view/Window;:activity:") {
            return key.to_owned();
        }
        if let Some(key) = raw.strip_prefix("Landroid/view/Window;:dialog:") {
            return key.to_owned();
        }
    }
    call.value_identity_key(window)
}

fn ensure_window_attributes_obj(call: &mut FrameworkCall<'_>, window: &DexValue) -> DexValue {
    if let Some(existing) = call.read_field(window, &window_attrs_field()) {
        if call.value_is_object_like(&existing) {
            return existing;
        }
    }
    let attrs = DexValue::Reference(Rc::from(format!(
        "Landroid/view/WindowManager$LayoutParams;:window:{}",
        call.value_identity_key(window)
    )));
    let mut defaults = WindowLayoutParams::default();
    // cite: frameworks-base ActivityThread.java#handleResumeActivity
    if matches!(window, DexValue::Reference(r) if r.starts_with("Landroid/view/Window;:activity:"))
    {
        defaults.window_type = window_manager::TYPE_BASE_APPLICATION;
    }
    if matches!(window, DexValue::Reference(r) if r.starts_with("Landroid/view/Window;:dialog:")) {
        defaults.window_type = window_manager::TYPE_APPLICATION_ATTACHED_DIALOG;
        defaults.flags = window_manager::FLAG_DIM_BEHIND;
        defaults.dim_amount = 0.6;
        defaults.width = window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
        defaults.height = window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
        defaults.gravity = window_manager::GRAVITY_CENTER;
    }
    window_manager::write_layout_params_to_vm(call.vm(), &attrs, &defaults);
    call.write_field(window, &window_attrs_field(), attrs.clone());
    attrs
}

fn mutate_window_attributes(
    call: &mut FrameworkCall<'_>,
    window: &DexValue,
    mutate: impl FnOnce(&mut WindowLayoutParams),
) {
    let attrs_obj = ensure_window_attributes_obj(call, window);
    let mut params = window_manager::read_layout_params_from_vm(call.vm(), &attrs_obj);
    mutate(&mut params);
    window_manager::write_layout_params_to_vm(call.vm(), &attrs_obj, &params);
    let record_key = window_record_key_for_window(call, window);
    let display_size = call.display_size();
    let mut window_state = call.vm().framework().window.borrow_mut();
    window_state.set_display_size(display_size.width(), display_size.height());
    window_state.update_window_layout(&record_key, params, None);
}

fn window_request_feature(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(feature_id)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, feature_id) = (receiver.clone(), *feature_id);
    Ok(Some(request_feature(call, &receiver, feature_id)))
}

pub(crate) fn request_feature(
    call: &mut FrameworkCall<'_>,
    window: &DexValue,
    feature_id: i32,
) -> DexExecutionResult {
    let field = window_features_field();
    let existing = match call.read_field(window, &field) {
        Some(DexValue::Int(bits)) => bits,
        _ => (1 << 0) | (1 << 6),
    };
    let flag = 1i32.checked_shl(feature_id as u32).unwrap_or(0);
    call.write_field(window, &field, DexValue::Int(existing | flag));
    DexExecutionResult::Int(1)
}

fn window_has_feature(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(feature_id) = args[1] else {
        return Ok(None);
    };
    let existing = match call.read_field(&args[0], &window_features_field()) {
        Some(DexValue::Int(bits)) => bits,
        _ => (1 << 0) | (1 << 6),
    };
    let flag = 1i32.checked_shl(feature_id as u32).unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(i32::from(
        (existing & flag) != 0,
    ))))
}

// cite: frameworks-base PhoneWindow.java#getDecorView
fn window_decor_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(DexValue::Reference(reference)) = call.arg(0) {
        if let Some(dialog_key) = reference.strip_prefix("Landroid/view/Window;:dialog:") {
            let (decor, _) = call.vm().ensure_dialog_decor_tree(dialog_key);
            return Ok(Some(DexExecutionResult::Value(decor)));
        }
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Lcom/android/internal/policy/DecorView;.decor"),
    ))))
}

fn window_get_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_window_callback(invocation)
        .map(DexExecutionResult::Value))
}

fn window_set_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_window_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn window_get_attributes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let window = args[0].clone();
    let attrs = ensure_window_attributes_obj(call, &window);
    Ok(Some(DexExecutionResult::Value(attrs)))
}

fn window_set_attributes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let window = args[0].clone();
    let incoming = args[1].clone();
    let params = window_manager::read_layout_params_from_vm(call.vm(), &incoming);
    call.write_field(&window, &window_attrs_field(), incoming);
    let record_key = window_record_key_for_window(call, &window);
    let display_size = call.display_size();
    {
        let mut window_state = call.vm().framework().window.borrow_mut();
        window_state.set_display_size(display_size.width(), display_size.height());
        window_state.update_window_layout(&record_key, params, None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn window_set_decor_fits_system_windows(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(DexValue::Int(val)) = invocation.arguments.get(1) {
        call.vm()
            .framework()
            .window
            .borrow_mut()
            .decor_fits_system_windows = *val != 0;
    }
    let field = window_field("decorFitsSystemWindows", "Z");
    Ok(call
        .vm()
        .write_window_boolean(invocation, &field)
        .map(|()| DexExecutionResult::Void))
}

fn window_decor_fits_system_windows(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let field = window_field("decorFitsSystemWindows", "Z");
    let value = match call.read_field(&args[0], &field) {
        Some(DexValue::Int(v)) => i32::from(v != 0),
        _ => i32::from(
            call.vm()
                .framework()
                .window
                .borrow()
                .decor_fits_system_windows,
        ),
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn contrast_enforced_field(method_name: &str) -> DexFieldId {
    let name = if method_name.contains("NavigationBar") {
        "navigationBarContrastEnforced"
    } else {
        "statusBarContrastEnforced"
    };
    window_field(name, "Z")
}

fn window_set_contrast_enforced(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_window_boolean(
            invocation,
            &contrast_enforced_field(call.method().name.as_str()),
        )
        .map(|()| DexExecutionResult::Void))
}

fn window_is_contrast_enforced(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_window_boolean(
            invocation,
            &contrast_enforced_field(call.method().name.as_str()),
        )
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base Window.java#addFlags
fn window_add_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(flags) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.flags |= flags;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#clearFlags
fn window_clear_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(flags) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.flags &= !flags;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setFlags
fn window_set_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let (DexValue::Int(flags), DexValue::Int(mask)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let window = args[0].clone();
    let (flags, mask) = (*flags, *mask);
    mutate_window_attributes(call, &window, |params| {
        params.flags = (params.flags & !mask) | (flags & mask);
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setLayout
fn window_set_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let (DexValue::Int(width), DexValue::Int(height)) = (&args[1], &args[2]) else {
        return Ok(None);
    };
    let window = args[0].clone();
    let (width, height) = (*width, *height);
    mutate_window_attributes(call, &window, |params| {
        params.width = width;
        params.height = height;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setGravity
fn window_set_gravity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(gravity) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.gravity = gravity;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setType
fn window_set_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(window_type) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.window_type = window_type;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setFormat
fn window_set_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(format) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.format = format;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setDimAmount
fn window_set_dim_amount(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let amount = match args[1] {
        DexValue::Float(v) => v,
        DexValue::Int(bits) => f32::from_bits(bits as u32),
        _ => return Ok(None),
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.dim_amount = amount;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setWindowAnimations
fn window_set_window_animations(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(res_id) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.window_animations = res_id;
    });
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setSoftInputMode
fn window_set_soft_input_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(mode) = args[1] else {
        return Ok(None);
    };
    let window = args[0].clone();
    mutate_window_attributes(call, &window, |params| {
        params.soft_input_mode = mode;
    });
    Ok(Some(DexExecutionResult::Void))
}

fn window_set_background_drawable_resource(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(res_id) = args[1] else {
        return Ok(None);
    };
    call.write_field(
        &args[0],
        &window_field("backgroundDrawableResource", "I"),
        DexValue::Int(res_id),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn window_set_background_drawable(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let drawable = if matches!(args[1], DexValue::Null | DexValue::Int(0)) {
        DexValue::Null
    } else if call.value_is_object_like(&args[1]) {
        args[1].clone()
    } else {
        return Ok(None);
    };
    call.write_field(
        &args[0],
        &window_field("backgroundDrawable", "Landroid/graphics/drawable/Drawable;"),
        drawable,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn window_set_background_blur_radius(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(radius) = args[1] else {
        return Ok(None);
    };
    call.write_field(
        &args[0],
        &window_field("backgroundBlurRadius", "I"),
        DexValue::Int(radius),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn window_set_elevation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let elevation = match args[1] {
        DexValue::Float(v) => v,
        DexValue::Int(bits) => f32::from_bits(bits as u32),
        _ => return Ok(None),
    };
    call.write_field(
        &args[0],
        &window_field("elevation", "F"),
        DexValue::Float(elevation),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn bar_color_field(method_name: &str) -> DexFieldId {
    let name = if method_name.contains("NavigationBar") {
        "navigationBarColor"
    } else {
        "statusBarColor"
    };
    window_field(name, "I")
}

fn window_set_bar_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(DexValue::Int(color)) = invocation.arguments.get(1) {
        let mut window_state = call.vm().framework().window.borrow_mut();
        if call.method().name.contains("NavigationBar") {
            window_state.navigation_bar_color = *color;
        } else {
            window_state.status_bar_color = *color;
        }
    }
    Ok(call
        .vm()
        .write_window_color(invocation, &bar_color_field(call.method().name.as_str()))
        .map(|()| DexExecutionResult::Void))
}

fn window_get_bar_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_window_color(invocation, &bar_color_field(call.method().name.as_str()))
        .map(DexExecutionResult::Int))
}

fn window_find_view_by_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_find_view_by_id(invocation)
        .map(DexExecutionResult::Value))
}

fn window_get_current_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let record_key = window_record_key_for_window(call, &args[0]);
    let focused = call
        .vm()
        .framework()
        .window
        .borrow()
        .window_by_key(&record_key)
        .and_then(|w| w.focused_view.clone())
        .or_else(|| call.vm().framework().view.borrow().focused_view.clone())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(focused)))
}

fn window_is_floating(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let is_dialog = matches!(&args[0], DexValue::Reference(r) if r.starts_with("Landroid/view/Window;:dialog:"));
    Ok(Some(DexExecutionResult::Int(i32::from(is_dialog))))
}

fn window_get_window_manager(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/WindowManagerImpl;.bootstrap"),
    ))))
}

fn window_get_insets_controller(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .window_insets_controller(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base PhoneWindow.java#setContentView
fn window_set_content_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(dialog_key) = invocation
        .arguments
        .first()
        .and_then(crate::framework::android::view::impls::helpers::dialog_window_key)
    {
        let Some(view) = invocation.arguments.get(1).cloned() else {
            return Ok(None);
        };
        return Ok(call
            .vm()
            .dialog_window_set_content_view(dialog_key, view, invocation.arguments.get(2))
            .map(|()| DexExecutionResult::Void));
    }
    Ok(call
        .vm()
        .activity_set_content_view(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setCloseOnTouchOutside
fn window_set_close_on_touch_outside(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(close) = args[1] else {
        return Ok(None);
    };
    let close_bool = close != 0;
    call.write_field(
        &args[0],
        &window_field("mCloseOnTouchOutside", "Z"),
        DexValue::Int(i32::from(close_bool)),
    );
    call.write_field(
        &args[0],
        &window_field("mSetCloseOnTouchOutside", "Z"),
        DexValue::Int(1),
    );
    let record_key = window_record_key_for_window(call, &args[0]);
    if let Some(window) = call
        .vm()
        .framework()
        .window
        .borrow_mut()
        .window_by_key_mut(&record_key)
    {
        window.cancel_on_touch_outside = close_bool;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Window.java#setCloseOnTouchOutsideIfNotSet
fn window_set_close_on_touch_outside_if_not_set(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    if matches!(
        call.read_field(&args[0], &window_field("mSetCloseOnTouchOutside", "Z")),
        Some(DexValue::Int(v)) if v != 0
    ) {
        return Ok(Some(DexExecutionResult::Void));
    }
    window_set_close_on_touch_outside(call)
}

// cite: frameworks-base Window.java#shouldCloseOnTouch
fn window_should_close_on_touch(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[2])
    {
        return Ok(None);
    }
    let close_on_outside = matches!(
        call.read_field(&args[0], &window_field("mCloseOnTouchOutside", "Z")),
        Some(DexValue::Int(v)) if v != 0
    );
    if !close_on_outside {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let action_field = DexFieldId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "action".to_owned(),
    };
    let action = match call.read_field(&args[2], &action_field) {
        Some(DexValue::Int(a)) => a & 0xff,
        _ => -1,
    };
    const ACTION_OUTSIDE: i32 = 4;
    const ACTION_UP: i32 = 1;
    if action == ACTION_OUTSIDE {
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    if action == ACTION_UP {
        let x_field = DexFieldId {
            class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
            type_descriptor: "F".to_owned(),
            name: "x".to_owned(),
        };
        let y_field = DexFieldId {
            class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
            type_descriptor: "F".to_owned(),
            name: "y".to_owned(),
        };
        let x = match call.read_field(&args[2], &x_field) {
            Some(DexValue::Float(v)) => v as i32,
            _ => 0,
        };
        let y = match call.read_field(&args[2], &y_field) {
            Some(DexValue::Float(v)) => v as i32,
            _ => 0,
        };
        let record_key = window_record_key_for_window(call, &args[0]);
        let (w, h) = call
            .vm()
            .framework()
            .window
            .borrow()
            .window_by_key(&record_key)
            .map(|r| {
                (
                    r.resolved_frame.width as i32,
                    r.resolved_frame.height as i32,
                )
            })
            .unwrap_or((
                call.display_size().width_i32(),
                call.display_size().height_i32(),
            ));
        let out_of_bounds = x < 0 || y < 0 || x > w || y > h;
        return Ok(Some(DexExecutionResult::Int(i32::from(out_of_bounds))));
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn window_get_on_back_invoked_dispatcher(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if let Some(window_key) = call
        .vm()
        .framework()
        .window
        .borrow()
        .top_focusable_window()
        .map(|w| w.key.clone())
    {
        return Ok(Some(DexExecutionResult::Value(
            crate::framework::android::window::window_back_dispatcher_ref(&window_key),
        )));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/window/OnBackInvokedDispatcher;.bootstrap"),
    ))))
}

fn callback_on_create_panel_menu(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[2])
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base Activity.java#onPreparePanel
fn callback_on_prepare_panel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4
        || !call.value_is_object_like(&args[0])
        || !(matches!(args[2], DexValue::Null) || call.value_is_object_like(&args[2]))
        || !(matches!(args[3], DexValue::Null) || call.value_is_object_like(&args[3]))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base PhoneWindow.java#superDispatchKeyEvent
fn window_super_dispatch_key_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_window, event]) = call.args() else {
        return Ok(None);
    };
    let event = event.clone();
    let decor = crate::framework::android::view::impls::helpers::decor_view_reference();
    if let Some(desc) = call.value_class_descriptor(&decor).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "dispatchKeyEvent".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "ZL".to_owned(),
                return_type: "Z".to_owned(),
                parameters: vec!["Landroid/view/KeyEvent;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            return Ok(Some(call.vm().execute_method(
                None,
                &resolved,
                Some(&[decor, event]),
                call.depth() + 1,
            )?));
        }
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base PhoneWindow.java#superDispatchTouchEvent
fn window_super_dispatch_touch_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_window, event]) = call.args() else {
        return Ok(None);
    };
    let handled = match resolve_dispatch_root(call.vm(), None) {
        Some(root) => dispatch_view_touch_event(call.vm(), &root, event, call.depth() + 1)?,
        None => 0,
    };
    Ok(Some(DexExecutionResult::Int(handled)))
}

// cite: frameworks-base PhoneWindow.java#superDispatchGenericMotionEvent
// cite: frameworks-base View.java#dispatchGenericMotionEvent
fn window_super_dispatch_generic_motion_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_window, event]) = call.args() else {
        return Ok(None);
    };
    let Some(root) = resolve_dispatch_root(call.vm(), None) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let hover = read_motion_event_data(call.vm(), event).is_some_and(|data| {
        matches!(
            data.action & ACTION_MASK,
            ACTION_HOVER_ENTER | ACTION_HOVER_MOVE | ACTION_HOVER_EXIT
        )
    });
    let dispatch = if hover {
        dispatch_view_hover_event
    } else {
        dispatch_view_generic_motion_event
    };
    let handled = dispatch(call.vm(), &root, event, call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

// cite: frameworks-base PhoneWindow.java#superDispatchKeyShortcutEvent
fn window_super_dispatch_key_shortcut_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_window, event]) = call.args() else {
        return Ok(None);
    };
    let event = event.clone();
    let decor = crate::framework::android::view::impls::helpers::decor_view_reference();
    if let Some(desc) = call.value_class_descriptor(&decor).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "dispatchKeyShortcutEvent".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "ZL".to_owned(),
                return_type: "Z".to_owned(),
                parameters: vec!["Landroid/view/KeyEvent;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            return Ok(Some(call.vm().execute_method(
                None,
                &resolved,
                Some(&[decor, event]),
                call.depth() + 1,
            )?));
        }
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn controller_set_system_bars_appearance(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let (Some(DexValue::Int(appearance)), Some(DexValue::Int(mask))) =
        (invocation.arguments.get(1), invocation.arguments.get(2))
    {
        let mut window_state = call.vm().framework().window.borrow_mut();
        window_state.system_bars_appearance =
            (window_state.system_bars_appearance & !mask) | (*appearance & *mask);
    }
    Ok(call
        .vm()
        .write_window_insets_controller_system_bars_appearance(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn controller_get_system_bars_appearance(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_window_insets_controller_system_bars_appearance(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base WindowInsetsController.java#show
fn controller_show(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(types) = args[1] else {
        return Ok(None);
    };
    call.vm()
        .framework()
        .window
        .borrow_mut()
        .hidden_insets_types &= !types;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base WindowInsetsController.java#hide
fn controller_hide(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(types) = args[1] else {
        return Ok(None);
    };
    call.vm()
        .framework()
        .window
        .borrow_mut()
        .hidden_insets_types |= types;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base WindowInsetsController.java#setSystemBarsBehavior, getSystemBarsBehavior
fn controller_set_system_bars_behavior(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(behavior) = args[1] else {
        return Ok(None);
    };
    call.vm()
        .framework()
        .window
        .borrow_mut()
        .system_bars_behavior = behavior;
    Ok(Some(DexExecutionResult::Void))
}

fn controller_get_system_bars_behavior(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(
        call.vm().framework().window.borrow().system_bars_behavior,
    )))
}

fn window_metrics_get_density(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let receiver = call
        .arg(0)
        .filter(|metrics| call.value_is_object_like(metrics));
    Ok(receiver.map(|_| DexExecutionResult::Value(DexValue::Float(BOOTSTRAP_DISPLAY_DENSITY))))
}

fn window_metrics_get_bounds(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let field = DexFieldId {
        class_descriptor: "Landroid/view/WindowMetrics;".to_owned(),
        type_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "bounds".to_owned(),
    };
    Ok(call
        .read_field(&args[0], &field)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base WindowMetrics.java#getWindowInsets
fn window_metrics_get_window_insets(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/WindowInsets;.CONSUMED"),
    ))))
}

fn display_get_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .display_write_size(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base DisplayInfo.java#getAppMetrics, getMetricsWithSize
// cite: frameworks-base DisplayMetrics.java#setTo
fn display_get_metrics(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const FIELDS: [(&str, &str); 14] = [
        ("density", "F"),
        ("scaledDensity", "F"),
        ("noncompatDensity", "F"),
        ("noncompatScaledDensity", "F"),
        ("xdpi", "F"),
        ("ydpi", "F"),
        ("noncompatXdpi", "F"),
        ("noncompatYdpi", "F"),
        ("densityDpi", "I"),
        ("noncompatDensityDpi", "I"),
        ("widthPixels", "I"),
        ("noncompatWidthPixels", "I"),
        ("heightPixels", "I"),
        ("noncompatHeightPixels", "I"),
    ];
    let Some([_, target]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(target) {
        return Ok(None);
    }
    let target = target.clone();
    let system = DexValue::Reference(Rc::from("Landroid/util/DisplayMetrics;.bootstrap"));
    for (name, type_descriptor) in FIELDS {
        let field = DexFieldId {
            class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        };
        let Some(value) = call.vm().read_bootstrap_instance_field(&system, &field) else {
            return Ok(None);
        };
        call.write_field(&target, &field, value);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn display_get_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(
        call.display_size().width_i32(),
    )))
}

fn display_get_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(
        call.display_size().height_i32(),
    )))
}

fn display_get_refresh_rate(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Float(60.0))))
}
