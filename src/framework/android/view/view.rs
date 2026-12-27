use std::rc::Rc;

use skia_safe::Matrix;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::graphics::matrix::store_matrix;
use crate::framework::android::view::saved_state;
use crate::framework::helpers::{dex_value_is_object_like, map_identity_key};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base View.java#View, MeasureSpec, AccessibilityDelegate, OnClickListener, OnLongClickListener, OnKeyListener, OnTouchListener, OnHoverListener, OnGenericMotionListener, OnDragListener, OnAttachStateChangeListener, OnApplyWindowInsetsListener
// cite: frameworks-base PointerIcon.java#PointerIcon
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/View;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Landroid/graphics/drawable/Drawable$Callback;",
            "Landroid/view/KeyEvent$Callback;",
            "Landroid/view/accessibility/AccessibilityEventSource;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base View.java#FOCUS_BACKWARD, FOCUS_FORWARD, FOCUS_LEFT, FOCUS_UP, FOCUS_RIGHT, FOCUS_DOWN
            StaticFieldSpec {
                name: "FOCUS_BACKWARD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(crate::input_dispatcher::FOCUS_BACKWARD),
            },
            StaticFieldSpec {
                name: "FOCUS_FORWARD",
                type_descriptor: "I",
                value: StaticFieldValue::Int(crate::input_dispatcher::FOCUS_FORWARD),
            },
            StaticFieldSpec {
                name: "FOCUS_LEFT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(crate::input_dispatcher::FOCUS_LEFT),
            },
            StaticFieldSpec {
                name: "FOCUS_UP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(crate::input_dispatcher::FOCUS_UP),
            },
            StaticFieldSpec {
                name: "FOCUS_RIGHT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(crate::input_dispatcher::FOCUS_RIGHT),
            },
            StaticFieldSpec {
                name: "FOCUS_DOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(crate::input_dispatcher::FOCUS_DOWN),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base View.java#View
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
            // cite: frameworks-base View.java#onFinishInflate, onAttachedToWindow, onDetachedFromWindow
            MethodSpec {
                name: "onFinishInflate",
                proto: "()V",
                handler: noop_void,
            },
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
            // cite: frameworks-base View.java#performClick
            MethodSpec {
                name: "performClick",
                proto: "()Z",
                handler: perform_click,
            },
            // cite: frameworks-base View.java#measure
            MethodSpec {
                name: "measure",
                proto: "(II)V",
                handler: measure,
            },
            // cite: frameworks-base View.java#transformMatrixToGlobal, transformMatrixToLocal
            MethodSpec {
                name: "transformMatrixToGlobal",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: transform_matrix,
            },
            MethodSpec {
                name: "transformMatrixToLocal",
                proto: "(Landroid/graphics/Matrix;)V",
                handler: transform_matrix,
            },
            // cite: frameworks-base View.java#setTag, getTag
            MethodSpec {
                name: "setTag",
                proto: "(ILjava/lang/Object;)V",
                handler: set_tag_keyed,
            },
            MethodSpec {
                name: "setTag",
                proto: "(Ljava/lang/Object;)V",
                handler: set_tag_default,
            },
            MethodSpec {
                name: "getTag",
                proto: "(I)Ljava/lang/Object;",
                handler: get_tag_keyed,
            },
            MethodSpec {
                name: "getTag",
                proto: "()Ljava/lang/Object;",
                handler: get_tag_default,
            },
            // cite: frameworks-base View.java#getParent
            MethodSpec {
                name: "getParent",
                proto: "()Landroid/view/ViewParent;",
                handler: get_parent,
            },
            // cite: frameworks-base View.java#getDisplay
            MethodSpec {
                name: "getDisplay",
                proto: "()Landroid/view/Display;",
                handler: get_display,
            },
            // cite: frameworks-base View.java#isInEditMode
            MethodSpec {
                name: "isInEditMode",
                proto: "()Z",
                handler: is_in_edit_mode,
            },
            // cite: frameworks-base View.java#getRootView
            MethodSpec {
                name: "getRootView",
                proto: "()Landroid/view/View;",
                handler: get_root_view,
            },
            // cite: frameworks-base View.java#getRootWindowInsets
            MethodSpec {
                name: "getRootWindowInsets",
                proto: "()Landroid/view/WindowInsets;",
                handler: get_root_window_insets,
            },
            // cite: frameworks-base View.java#getWindowInsetsController
            MethodSpec {
                name: "getWindowInsetsController",
                proto: "()Landroid/view/WindowInsetsController;",
                handler: get_window_insets_controller,
            },
            // cite: frameworks-base View.java#findOnBackInvokedDispatcher
            MethodSpec {
                name: "findOnBackInvokedDispatcher",
                proto: "()Landroid/window/OnBackInvokedDispatcher;",
                handler: find_on_back_invoked_dispatcher,
            },
            // cite: frameworks-base View.java#getKeyDispatcherState
            MethodSpec {
                name: "getKeyDispatcherState",
                proto: "()Landroid/view/KeyEvent$DispatcherState;",
                handler: get_key_dispatcher_state,
            },
            // cite: frameworks-base View.java#getHandler
            MethodSpec {
                name: "getHandler",
                proto: "()Landroid/os/Handler;",
                handler: get_handler,
            },
            // cite: frameworks-base View.java#getViewTreeObserver
            MethodSpec {
                name: "getViewTreeObserver",
                proto: "()Landroid/view/ViewTreeObserver;",
                handler: get_view_tree_observer,
            },
            // cite: frameworks-base View.java#addOnAttachStateChangeListener, removeOnAttachStateChangeListener
            MethodSpec {
                name: "addOnAttachStateChangeListener",
                proto: "(Landroid/view/View$OnAttachStateChangeListener;)V",
                handler: add_on_attach_state_change_listener,
            },
            MethodSpec {
                name: "removeOnAttachStateChangeListener",
                proto: "(Landroid/view/View$OnAttachStateChangeListener;)V",
                handler: remove_on_attach_state_change_listener,
            },
            // cite: frameworks-base View.java#isAttachedToWindow, isHardwareAccelerated, hasWindowFocus
            MethodSpec {
                name: "isAttachedToWindow",
                proto: "()Z",
                handler: is_attached_to_window,
            },
            MethodSpec {
                name: "isHardwareAccelerated",
                proto: "()Z",
                handler: is_hardware_accelerated,
            },
            MethodSpec {
                name: "hasWindowFocus",
                proto: "()Z",
                handler: has_window_focus,
            },
            // cite: frameworks-base View.java#layout, setLeft, setTop, setRight, setBottom
            MethodSpec {
                name: "layout",
                proto: "(IIII)V",
                handler: layout,
            },
            MethodSpec {
                name: "setLeft",
                proto: "(I)V",
                handler: set_bound,
            },
            MethodSpec {
                name: "setTop",
                proto: "(I)V",
                handler: set_bound,
            },
            MethodSpec {
                name: "setRight",
                proto: "(I)V",
                handler: set_bound,
            },
            MethodSpec {
                name: "setBottom",
                proto: "(I)V",
                handler: set_bound,
            },
            // cite: frameworks-base View.java#onSizeChanged, setStateDescription, refreshDrawableState
            MethodSpec {
                name: "onSizeChanged",
                proto: "(IIII)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setStateDescription",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "refreshDrawableState",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base View.java#getDrawableState, onCreateDrawableState, mergeDrawableStates
            MethodSpec {
                name: "getDrawableState",
                proto: "()[I",
                handler: get_drawable_state,
            },
            MethodSpec {
                name: "onCreateDrawableState",
                proto: "(I)[I",
                handler: on_create_drawable_state,
            },
            MethodSpec {
                name: "mergeDrawableStates",
                proto: "([I[I)[I",
                handler: merge_drawable_states,
            },
            MethodSpec {
                name: "setMeasuredDimension",
                proto: "(II)V",
                handler: set_measured_dimension,
            },
            MethodSpec {
                name: "onMeasure",
                proto: "(II)V",
                handler: on_measure,
            },
            MethodSpec {
                name: "onLayout",
                proto: "(ZIIII)V",
                handler: on_layout,
            },
            // cite: frameworks-base View.java#inflate
            MethodSpec {
                name: "inflate",
                proto: "(Landroid/content/Context;ILandroid/view/ViewGroup;)Landroid/view/View;",
                handler: static_inflate,
            },
            // cite: frameworks-base View.java#addOnLayoutChangeListener, removeOnLayoutChangeListener
            MethodSpec {
                name: "addOnLayoutChangeListener",
                proto: "(Landroid/view/View$OnLayoutChangeListener;)V",
                handler: add_on_layout_change_listener,
            },
            MethodSpec {
                name: "removeOnLayoutChangeListener",
                proto: "(Landroid/view/View$OnLayoutChangeListener;)V",
                handler: remove_on_layout_change_listener,
            },
            // cite: frameworks-base View.java#draw, onDraw, dispatchDraw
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
            // cite: frameworks-base View.java#invalidate, postInvalidate, postInvalidateOnAnimation
            MethodSpec {
                name: "invalidate",
                proto: "()V",
                handler: invalidate,
            },
            MethodSpec {
                name: "invalidate",
                proto: "(Landroid/graphics/Rect;)V",
                handler: invalidate_rect,
            },
            MethodSpec {
                name: "postInvalidate",
                proto: "()V",
                handler: invalidate,
            },
            MethodSpec {
                name: "postInvalidateOnAnimation",
                proto: "()V",
                handler: invalidate,
            },
            // cite: frameworks-base View.java#getMeasuredWidth, getMeasuredHeight
            MethodSpec {
                name: "getMeasuredWidth",
                proto: "()I",
                handler: get_measured_dimension,
            },
            MethodSpec {
                name: "getMeasuredHeight",
                proto: "()I",
                handler: get_measured_dimension,
            },
            // cite: frameworks-base View.java#unscheduleDrawable
            MethodSpec {
                name: "unscheduleDrawable",
                proto: "(Landroid/graphics/drawable/Drawable;)V",
                handler: unschedule_drawable,
            },
            // cite: frameworks-base View.java#getResources
            MethodSpec {
                name: "getResources",
                proto: "()Landroid/content/res/Resources;",
                handler: get_resources,
            },
            // cite: frameworks-base View.java#setForeground, mForegroundInfo
            MethodSpec {
                name: "setForeground",
                proto: "(Landroid/graphics/drawable/Drawable;)V",
                handler: set_foreground,
            },
            // cite: frameworks-base View.java#setBackground, setBackgroundDrawable, setBackgroundColor, setBackgroundResource, getBackground
            MethodSpec {
                name: "setBackground",
                proto: "(Landroid/graphics/drawable/Drawable;)V",
                handler: set_background,
            },
            MethodSpec {
                name: "setBackgroundDrawable",
                proto: "(Landroid/graphics/drawable/Drawable;)V",
                handler: set_background,
            },
            MethodSpec {
                name: "setBackgroundColor",
                proto: "(I)V",
                handler: set_background_color,
            },
            MethodSpec {
                name: "setBackgroundResource",
                proto: "(I)V",
                handler: set_background_resource,
            },
            MethodSpec {
                name: "getBackground",
                proto: "()Landroid/graphics/drawable/Drawable;",
                handler: get_background,
            },
            // cite: frameworks-base View.java#setMinimumWidth, setMinimumHeight
            MethodSpec {
                name: "setMinimumWidth",
                proto: "(I)V",
                handler: set_minimum_width,
            },
            MethodSpec {
                name: "setMinimumHeight",
                proto: "(I)V",
                handler: set_minimum_height,
            },
            // cite: frameworks-base View.java#setBackgroundTintList, getBackgroundTintList, setBackgroundTintMode, getBackgroundTintMode
            MethodSpec {
                name: "setBackgroundTintList",
                proto: "(Landroid/content/res/ColorStateList;)V",
                handler: set_background_tint_list,
            },
            MethodSpec {
                name: "getBackgroundTintList",
                proto: "()Landroid/content/res/ColorStateList;",
                handler: get_background_tint_list,
            },
            MethodSpec {
                name: "setBackgroundTintMode",
                proto: "(Landroid/graphics/PorterDuff$Mode;)V",
                handler: set_background_tint_mode,
            },
            MethodSpec {
                name: "getBackgroundTintMode",
                proto: "()Landroid/graphics/PorterDuff$Mode;",
                handler: get_background_tint_mode,
            },
            // cite: frameworks-base View.java#setOutlineProvider, getOutlineProvider
            MethodSpec {
                name: "setOutlineProvider",
                proto: "(Landroid/view/ViewOutlineProvider;)V",
                handler: set_outline_provider,
            },
            MethodSpec {
                name: "getOutlineProvider",
                proto: "()Landroid/view/ViewOutlineProvider;",
                handler: get_outline_provider,
            },
            // cite: frameworks-base View.java#setContentDescription, getContentDescription, setTooltipText, getTooltipText
            MethodSpec {
                name: "setContentDescription",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_content_description,
            },
            MethodSpec {
                name: "getContentDescription",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_content_description,
            },
            MethodSpec {
                name: "setTooltipText",
                proto: "(Ljava/lang/CharSequence;)V",
                handler: set_tooltip_text,
            },
            MethodSpec {
                name: "getTooltipText",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_tooltip_text,
            },
            // cite: frameworks-base View.java#getContext
            MethodSpec {
                name: "getContext",
                proto: "()Landroid/content/Context;",
                handler: get_context,
            },
            // cite: frameworks-base View.java#getWindowToken, getApplicationWindowToken
            MethodSpec {
                name: "getWindowToken",
                proto: "()Landroid/os/IBinder;",
                handler: get_window_token,
            },
            MethodSpec {
                name: "getApplicationWindowToken",
                proto: "()Landroid/os/IBinder;",
                handler: get_window_token,
            },
            // cite: frameworks-base View.java#getAutofillId
            MethodSpec {
                name: "getAutofillId",
                proto: "()Landroid/view/autofill/AutofillId;",
                handler: get_autofill_id,
            },
            // cite: frameworks-base View.java#isLaidOut, isShowingLayoutBounds, isInTouchMode
            MethodSpec {
                name: "isLaidOut",
                proto: "()Z",
                handler: is_laid_out,
            },
            MethodSpec {
                name: "isShowingLayoutBounds",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "isInTouchMode",
                proto: "()Z",
                handler: return_zero,
            },
            // cite: frameworks-base View.java#getWidth, getHeight, getLeft, getTop, getRight, getBottom, getScrollX, getScrollY, getMinimumWidth, getMinimumHeight, getLayoutDirection
            MethodSpec {
                name: "getWidth",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getHeight",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getLeft",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getTop",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getRight",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getBottom",
                proto: "()I",
                handler: get_dimension,
            },
            // cite: frameworks-base View.java#offsetTopAndBottom, offsetLeftAndRight, onScrollChanged
            MethodSpec {
                name: "offsetTopAndBottom",
                proto: "(I)V",
                handler: offset_top_and_bottom,
            },
            MethodSpec {
                name: "offsetLeftAndRight",
                proto: "(I)V",
                handler: offset_left_and_right,
            },
            // cite: frameworks-base View.java#sendAccessibilityEvent, sendAccessibilityEventInternal
            MethodSpec {
                name: "sendAccessibilityEvent",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onScrollChanged",
                proto: "(IIII)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "getScrollX",
                proto: "()I",
                handler: get_scroll_x,
            },
            MethodSpec {
                name: "getScrollY",
                proto: "()I",
                handler: get_scroll_y,
            },
            // cite: frameworks-base View.java#setScrollX, setScrollY, scrollTo, scrollBy, canScrollVertically, canScrollHorizontally
            MethodSpec {
                name: "setScrollX",
                proto: "(I)V",
                handler: set_scroll_x,
            },
            MethodSpec {
                name: "setScrollY",
                proto: "(I)V",
                handler: set_scroll_y,
            },
            MethodSpec {
                name: "scrollTo",
                proto: "(II)V",
                handler: scroll_to,
            },
            MethodSpec {
                name: "scrollBy",
                proto: "(II)V",
                handler: scroll_by,
            },
            MethodSpec {
                name: "canScrollVertically",
                proto: "(I)Z",
                handler: can_scroll_vertically,
            },
            MethodSpec {
                name: "canScrollHorizontally",
                proto: "(I)Z",
                handler: can_scroll_horizontally,
            },
            MethodSpec {
                name: "getMinimumWidth",
                proto: "()I",
                handler: get_minimum_size,
            },
            MethodSpec {
                name: "getMinimumHeight",
                proto: "()I",
                handler: get_minimum_size,
            },
            // cite: frameworks-base View.java#getSuggestedMinimumWidth, getSuggestedMinimumHeight
            MethodSpec {
                name: "getSuggestedMinimumWidth",
                proto: "()I",
                handler: get_suggested_minimum_size,
            },
            MethodSpec {
                name: "getSuggestedMinimumHeight",
                proto: "()I",
                handler: get_suggested_minimum_size,
            },
            MethodSpec {
                name: "getLayoutDirection",
                proto: "()I",
                handler: get_dimension,
            },
            // cite: frameworks-base View.java#getLocationOnScreen, getLocationInWindow
            MethodSpec {
                name: "getLocationOnScreen",
                proto: "([I)V",
                handler: get_location_on_screen,
            },
            MethodSpec {
                name: "getLocationInWindow",
                proto: "([I)V",
                handler: get_location_in_window,
            },
            // cite: frameworks-base View.java#getWindowVisibleDisplayFrame
            MethodSpec {
                name: "getWindowVisibleDisplayFrame",
                proto: "(Landroid/graphics/Rect;)V",
                handler: get_window_visible_display_frame,
            },
            // cite: frameworks-base View.java#setPadding, getPaddingLeft, getPaddingTop, getPaddingRight, getPaddingBottom
            MethodSpec {
                name: "setPadding",
                proto: "(IIII)V",
                handler: set_padding,
            },
            MethodSpec {
                name: "getPaddingLeft",
                proto: "()I",
                handler: get_padding,
            },
            MethodSpec {
                name: "getPaddingTop",
                proto: "()I",
                handler: get_padding,
            },
            MethodSpec {
                name: "getPaddingRight",
                proto: "()I",
                handler: get_padding,
            },
            MethodSpec {
                name: "getPaddingBottom",
                proto: "()I",
                handler: get_padding,
            },
            // cite: frameworks-base View.java#getPaddingStart, getPaddingEnd
            MethodSpec {
                name: "getPaddingStart",
                proto: "()I",
                handler: get_padding_relative,
            },
            MethodSpec {
                name: "getPaddingEnd",
                proto: "()I",
                handler: get_padding_relative,
            },
            // cite: frameworks-base View.java#resolveSizeAndState
            MethodSpec {
                name: "resolveSizeAndState",
                proto: "(III)I",
                handler: resolve_size_and_state,
            },
            // cite: frameworks-base View.java#setClipToOutline
            MethodSpec {
                name: "setClipToOutline",
                proto: "(Z)V",
                handler: set_clip_to_outline,
            },
            // cite: frameworks-base View.java#setOnApplyWindowInsetsListener, setWindowInsetsAnimationCallback, setViewTranslationCallback
            MethodSpec {
                name: "setOnApplyWindowInsetsListener",
                proto: "(Landroid/view/View$OnApplyWindowInsetsListener;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setWindowInsetsAnimationCallback",
                proto: "(Landroid/view/WindowInsetsAnimation$Callback;)V",
                handler: set_window_insets_animation_callback,
            },
            MethodSpec {
                name: "setViewTranslationCallback",
                proto: "(Landroid/view/translation/ViewTranslationCallback;)V",
                handler: set_view_translation_callback,
            },
            // cite: frameworks-base View.java#setOnClickListener, setOnLongClickListener, setOnCreateContextMenuListener, setOnKeyListener, setOnTouchListener, setOnHoverListener, setOnGenericMotionListener, setOnDragListener, setPointerIcon, getPointerIcon, onResolvePointerIcon, playSoundEffect, setAccessibilityDelegate
            MethodSpec {
                name: "setOnClickListener",
                proto: "(Landroid/view/View$OnClickListener;)V",
                handler: set_on_click_listener,
            },
            // cite: frameworks-base View.java#hasOnClickListeners
            MethodSpec {
                name: "hasOnClickListeners",
                proto: "()Z",
                handler: has_on_click_listeners,
            },
            MethodSpec {
                name: "setOnLongClickListener",
                proto: "(Landroid/view/View$OnLongClickListener;)V",
                handler: set_on_long_click_listener,
            },
            MethodSpec {
                name: "setOnCreateContextMenuListener",
                proto: "(Landroid/view/View$OnCreateContextMenuListener;)V",
                handler: set_on_create_context_menu_listener,
            },
            MethodSpec {
                name: "setOnKeyListener",
                proto: "(Landroid/view/View$OnKeyListener;)V",
                handler: set_on_key_listener,
            },
            MethodSpec {
                name: "setOnTouchListener",
                proto: "(Landroid/view/View$OnTouchListener;)V",
                handler: set_on_touch_listener,
            },
            MethodSpec {
                name: "setOnHoverListener",
                proto: "(Landroid/view/View$OnHoverListener;)V",
                handler: set_on_hover_listener,
            },
            MethodSpec {
                name: "setOnGenericMotionListener",
                proto: "(Landroid/view/View$OnGenericMotionListener;)V",
                handler: set_on_generic_motion_listener,
            },
            MethodSpec {
                name: "setOnDragListener",
                proto: "(Landroid/view/View$OnDragListener;)V",
                handler: set_on_drag_listener,
            },
            MethodSpec {
                name: "setPointerIcon",
                proto: "(Landroid/view/PointerIcon;)V",
                handler: set_pointer_icon,
            },
            MethodSpec {
                name: "getPointerIcon",
                proto: "()Landroid/view/PointerIcon;",
                handler: get_pointer_icon,
            },
            MethodSpec {
                name: "onResolvePointerIcon",
                proto: "(Landroid/view/MotionEvent;I)Landroid/view/PointerIcon;",
                handler: get_pointer_icon,
            },
            MethodSpec {
                name: "playSoundEffect",
                proto: "(I)V",
                handler: play_sound_effect,
            },
            MethodSpec {
                name: "setAccessibilityDelegate",
                proto: "(Landroid/view/View$AccessibilityDelegate;)V",
                handler: set_accessibility_delegate,
            },
            // cite: frameworks-base View.java#getAccessibilityDelegate
            MethodSpec {
                name: "getAccessibilityDelegate",
                proto: "()Landroid/view/View$AccessibilityDelegate;",
                handler: get_accessibility_delegate,
            },
            // cite: frameworks-base View.java#onCheckIsTextEditor
            MethodSpec {
                name: "onCheckIsTextEditor",
                proto: "()Z",
                handler: on_check_is_text_editor,
            },
            // cite: frameworks-base View.java#postOnAnimationDelayed
            MethodSpec {
                name: "postOnAnimationDelayed",
                proto: "(Ljava/lang/Runnable;J)V",
                handler: post_on_animation_delayed,
            },
            // cite: frameworks-base View.java#postOnAnimation, post, postDelayed, removeCallbacks
            MethodSpec {
                name: "postOnAnimation",
                proto: "(Ljava/lang/Runnable;)V",
                handler: post_on_animation,
            },
            MethodSpec {
                name: "post",
                proto: "(Ljava/lang/Runnable;)Z",
                handler: post,
            },
            MethodSpec {
                name: "postDelayed",
                proto: "(Ljava/lang/Runnable;J)Z",
                handler: post_delayed,
            },
            MethodSpec {
                name: "removeCallbacks",
                proto: "(Ljava/lang/Runnable;)Z",
                handler: remove_callbacks,
            },
            // cite: frameworks-base View.java#setVisibility, getVisibility, getWindowVisibility, isShown, setSystemUiVisibility, getSystemUiVisibility
            MethodSpec {
                name: "setVisibility",
                proto: "(I)V",
                handler: set_visibility,
            },
            MethodSpec {
                name: "getVisibility",
                proto: "()I",
                handler: get_visibility,
            },
            MethodSpec {
                name: "getWindowVisibility",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "isShown",
                proto: "()Z",
                handler: is_shown,
            },
            MethodSpec {
                name: "setSystemUiVisibility",
                proto: "(I)V",
                handler: set_system_ui_visibility,
            },
            MethodSpec {
                name: "getSystemUiVisibility",
                proto: "()I",
                handler: get_system_ui_visibility,
            },
            // cite: frameworks-base View.java#setLayoutParams, getLayoutParams
            MethodSpec {
                name: "setLayoutParams",
                proto: "(Landroid/view/ViewGroup$LayoutParams;)V",
                handler: set_layout_params,
            },
            MethodSpec {
                name: "getLayoutParams",
                proto: "()Landroid/view/ViewGroup$LayoutParams;",
                handler: get_layout_params,
            },
            // cite: frameworks-base View.java#setScrollIndicators, getScrollIndicators
            MethodSpec {
                name: "setScrollIndicators",
                proto: "(I)V",
                handler: set_scroll_indicators_single,
            },
            MethodSpec {
                name: "setScrollIndicators",
                proto: "(II)V",
                handler: set_scroll_indicators_masked,
            },
            MethodSpec {
                name: "getScrollIndicators",
                proto: "()I",
                handler: get_scroll_indicators,
            },
            // cite: frameworks-base View.java#setFocusable, getFocusable, setFocusableInTouchMode, isFocusable, isFocusableInTouchMode, hasFocusable, setDefaultFocusHighlightEnabled, getDefaultFocusHighlightEnabled, isFocused, hasFocus
            MethodSpec {
                name: "hasFocusable",
                proto: "()Z",
                handler: has_focusable,
            },
            MethodSpec {
                name: "setFocusable",
                proto: "(Z)V",
                handler: set_focusable_bool,
            },
            MethodSpec {
                name: "setFocusable",
                proto: "(I)V",
                handler: set_focusable_mode,
            },
            MethodSpec {
                name: "getFocusable",
                proto: "()I",
                handler: get_focusable,
            },
            MethodSpec {
                name: "setFocusableInTouchMode",
                proto: "(Z)V",
                handler: set_focusable_in_touch_mode,
            },
            MethodSpec {
                name: "isFocusable",
                proto: "()Z",
                handler: is_focus_flag,
            },
            MethodSpec {
                name: "isFocusableInTouchMode",
                proto: "()Z",
                handler: is_focus_flag,
            },
            MethodSpec {
                name: "setDefaultFocusHighlightEnabled",
                proto: "(Z)V",
                handler: set_default_focus_highlight_enabled,
            },
            MethodSpec {
                name: "getDefaultFocusHighlightEnabled",
                proto: "()Z",
                handler: get_default_focus_highlight_enabled,
            },
            MethodSpec {
                name: "isFocused",
                proto: "()Z",
                handler: is_focused,
            },
            MethodSpec {
                name: "hasFocus",
                proto: "()Z",
                handler: has_focus,
            },
            // cite: frameworks-base View.java#setOnFocusChangeListener, getOnFocusChangeListener, focusSearch, onFocusChanged, onWindowFocusChanged, dispatchKeyEvent, dispatchKeyEventPreIme, dispatchKeyShortcutEvent, onKeyDown, onKeyUp, onKeyLongPress, onKeyShortcut, setNextFocusDownId, getNextFocusDownId, setNextFocusUpId, getNextFocusUpId, setNextFocusLeftId, getNextFocusLeftId, setNextFocusRightId, getNextFocusRightId, setNextFocusForwardId, getNextFocusForwardId
            MethodSpec {
                name: "setOnFocusChangeListener",
                proto: "(Landroid/view/View$OnFocusChangeListener;)V",
                handler: set_on_focus_change_listener,
            },
            MethodSpec {
                name: "getOnFocusChangeListener",
                proto: "()Landroid/view/View$OnFocusChangeListener;",
                handler: get_on_focus_change_listener,
            },
            MethodSpec {
                name: "focusSearch",
                proto: "(I)Landroid/view/View;",
                handler: focus_search_view,
            },
            MethodSpec {
                name: "onFocusChanged",
                proto: "(ZILandroid/graphics/Rect;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onWindowFocusChanged",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "dispatchKeyEvent",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: dispatch_key_event,
            },
            MethodSpec {
                name: "dispatchKeyEventPreIme",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "dispatchKeyShortcutEvent",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: dispatch_key_shortcut_event,
            },
            MethodSpec {
                name: "onKeyDown",
                proto: "(ILandroid/view/KeyEvent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "onKeyUp",
                proto: "(ILandroid/view/KeyEvent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "onKeyLongPress",
                proto: "(ILandroid/view/KeyEvent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "onKeyShortcut",
                proto: "(ILandroid/view/KeyEvent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "setNextFocusDownId",
                proto: "(I)V",
                handler: set_next_focus_id,
            },
            MethodSpec {
                name: "getNextFocusDownId",
                proto: "()I",
                handler: get_next_focus_id,
            },
            MethodSpec {
                name: "setNextFocusUpId",
                proto: "(I)V",
                handler: set_next_focus_id,
            },
            MethodSpec {
                name: "getNextFocusUpId",
                proto: "()I",
                handler: get_next_focus_id,
            },
            MethodSpec {
                name: "setNextFocusLeftId",
                proto: "(I)V",
                handler: set_next_focus_id,
            },
            MethodSpec {
                name: "getNextFocusLeftId",
                proto: "()I",
                handler: get_next_focus_id,
            },
            MethodSpec {
                name: "setNextFocusRightId",
                proto: "(I)V",
                handler: set_next_focus_id,
            },
            MethodSpec {
                name: "getNextFocusRightId",
                proto: "()I",
                handler: get_next_focus_id,
            },
            MethodSpec {
                name: "setNextFocusForwardId",
                proto: "(I)V",
                handler: set_next_focus_id,
            },
            MethodSpec {
                name: "getNextFocusForwardId",
                proto: "()I",
                handler: get_next_focus_id,
            },
            // cite: frameworks-base View.java#setForceDarkAllowed, isForceDarkAllowed, setOverScrollMode, getOverScrollMode, setLayoutDirection, setKeepScreenOn, getKeepScreenOn
            MethodSpec {
                name: "setForceDarkAllowed",
                proto: "(Z)V",
                handler: set_force_dark_allowed,
            },
            MethodSpec {
                name: "isForceDarkAllowed",
                proto: "()Z",
                handler: is_force_dark_allowed,
            },
            MethodSpec {
                name: "setOverScrollMode",
                proto: "(I)V",
                handler: set_over_scroll_mode,
            },
            MethodSpec {
                name: "getOverScrollMode",
                proto: "()I",
                handler: get_over_scroll_mode,
            },
            MethodSpec {
                name: "setLayoutDirection",
                proto: "(I)V",
                handler: set_layout_direction,
            },
            MethodSpec {
                name: "setKeepScreenOn",
                proto: "(Z)V",
                handler: set_keep_screen_on,
            },
            MethodSpec {
                name: "getKeepScreenOn",
                proto: "()Z",
                handler: get_keep_screen_on,
            },
            MethodSpec {
                name: "setRequestedFrameRate",
                proto: "(F)V",
                handler: set_requested_frame_rate,
            },
            // cite: frameworks-base View.java#setAlpha, getAlpha, setElevation, getElevation, getFitsSystemWindows, setFitsSystemWindows, setStateListAnimator, getStateListAnimator
            MethodSpec {
                name: "setAlpha",
                proto: "(F)V",
                handler: set_alpha,
            },
            MethodSpec {
                name: "getAlpha",
                proto: "()F",
                handler: get_alpha,
            },
            // cite: frameworks-base View.java#setRenderEffect
            MethodSpec {
                name: "setRenderEffect",
                proto: "(Landroid/graphics/RenderEffect;)V",
                handler: clear_render_effect,
            },
            MethodSpec {
                name: "setElevation",
                proto: "(F)V",
                handler: set_elevation,
            },
            MethodSpec {
                name: "getElevation",
                proto: "()F",
                handler: get_elevation,
            },
            // cite: frameworks-base View.java#setRotation, getRotation
            MethodSpec {
                name: "setRotation",
                proto: "(F)V",
                handler: set_rotation,
            },
            MethodSpec {
                name: "getRotation",
                proto: "()F",
                handler: get_rotation,
            },
            // cite: frameworks-base View.java#getMatrix
            MethodSpec {
                name: "getMatrix",
                proto: "()Landroid/graphics/Matrix;",
                handler: get_matrix,
            },
            // cite: frameworks-base View.java#setTranslationX, getTranslationX, setTranslationY, getTranslationY, setScaleX, getScaleX, setScaleY, getScaleY
            MethodSpec {
                name: "setTranslationX",
                proto: "(F)V",
                handler: set_translation_x,
            },
            MethodSpec {
                name: "getTranslationX",
                proto: "()F",
                handler: get_translation_x,
            },
            MethodSpec {
                name: "setTranslationY",
                proto: "(F)V",
                handler: set_translation_y,
            },
            MethodSpec {
                name: "getTranslationY",
                proto: "()F",
                handler: get_translation_y,
            },
            MethodSpec {
                name: "setScaleX",
                proto: "(F)V",
                handler: set_scale_x,
            },
            MethodSpec {
                name: "getScaleX",
                proto: "()F",
                handler: get_scale_x,
            },
            MethodSpec {
                name: "setScaleY",
                proto: "(F)V",
                handler: set_scale_y,
            },
            MethodSpec {
                name: "getScaleY",
                proto: "()F",
                handler: get_scale_y,
            },
            // cite: frameworks-base View.java#animate
            MethodSpec {
                name: "animate",
                proto: "()Landroid/view/ViewPropertyAnimator;",
                handler: crate::framework::android::view::view_property_animator::view_animate,
            },
            MethodSpec {
                name: "getFitsSystemWindows",
                proto: "()Z",
                handler: get_fits_system_windows,
            },
            MethodSpec {
                name: "setFitsSystemWindows",
                proto: "(Z)V",
                handler: set_fits_system_windows,
            },
            MethodSpec {
                name: "setStateListAnimator",
                proto: "(Landroid/animation/StateListAnimator;)V",
                handler: set_state_list_animator,
            },
            MethodSpec {
                name: "getStateListAnimator",
                proto: "()Landroid/animation/StateListAnimator;",
                handler: get_state_list_animator,
            },
            // cite: frameworks-base View.java#setImportantForAccessibility, getImportantForAccessibility, setImportantForAutofill, getImportantForAutofill, setImportantForContentCapture, getImportantForContentCapture, getContentCaptureSession
            MethodSpec {
                name: "setImportantForAccessibility",
                proto: "(I)V",
                handler: set_important_for_accessibility,
            },
            MethodSpec {
                name: "getImportantForAccessibility",
                proto: "()I",
                handler: get_important_for_accessibility,
            },
            MethodSpec {
                name: "setImportantForAutofill",
                proto: "(I)V",
                handler: set_important_for_autofill,
            },
            MethodSpec {
                name: "getImportantForAutofill",
                proto: "()I",
                handler: get_important_for_autofill,
            },
            MethodSpec {
                name: "setImportantForContentCapture",
                proto: "(I)V",
                handler: set_important_for_content_capture,
            },
            MethodSpec {
                name: "getImportantForContentCapture",
                proto: "()I",
                handler: get_important_for_content_capture,
            },
            MethodSpec {
                name: "getContentCaptureSession",
                proto: "()Landroid/view/contentcapture/ContentCaptureSession;",
                handler: return_null,
            },
            // cite: frameworks-base View.java#setWillNotDraw, setEnabled, isEnabled, hasTransientState, setHasTransientState, clearAnimation, setAccessibilityHeading, isAccessibilityHeading, setClickable, isClickable, setLongClickable, isLongClickable, setScrollContainer, isScrollContainer, setSaveFromParentEnabled, isSaveFromParentEnabled, setSystemGestureExclusionRects
            MethodSpec {
                name: "setWillNotDraw",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "hasTransientState",
                proto: "()Z",
                handler: has_transient_state,
            },
            MethodSpec {
                name: "setHasTransientState",
                proto: "(Z)V",
                handler: set_has_transient_state,
            },
            MethodSpec {
                name: "clearAnimation",
                proto: "()V",
                handler: clear_animation,
            },
            MethodSpec {
                name: "setEnabled",
                proto: "(Z)V",
                handler: set_enabled,
            },
            MethodSpec {
                name: "isEnabled",
                proto: "()Z",
                handler: is_enabled,
            },
            MethodSpec {
                name: "setAccessibilityHeading",
                proto: "(Z)V",
                handler: set_accessibility_heading,
            },
            MethodSpec {
                name: "isAccessibilityHeading",
                proto: "()Z",
                handler: is_accessibility_heading,
            },
            MethodSpec {
                name: "setClickable",
                proto: "(Z)V",
                handler: set_clickable,
            },
            MethodSpec {
                name: "isClickable",
                proto: "()Z",
                handler: is_clickable,
            },
            MethodSpec {
                name: "setLongClickable",
                proto: "(Z)V",
                handler: set_long_clickable,
            },
            MethodSpec {
                name: "isLongClickable",
                proto: "()Z",
                handler: is_long_clickable,
            },
            MethodSpec {
                name: "setScrollContainer",
                proto: "(Z)V",
                handler: set_scroll_container,
            },
            MethodSpec {
                name: "isScrollContainer",
                proto: "()Z",
                handler: is_scroll_container,
            },
            MethodSpec {
                name: "setSaveFromParentEnabled",
                proto: "(Z)V",
                handler: set_save_from_parent_enabled,
            },
            MethodSpec {
                name: "isSaveFromParentEnabled",
                proto: "()Z",
                handler: is_save_from_parent_enabled,
            },
            MethodSpec {
                name: "setSystemGestureExclusionRects",
                proto: "(Ljava/util/List;)V",
                handler: set_system_gesture_exclusion_rects,
            },
            // cite: frameworks-base View.java#saveHierarchyState, dispatchSaveInstanceState, restoreHierarchyState, dispatchRestoreInstanceState
            MethodSpec {
                name: "saveHierarchyState",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::save_hierarchy_state,
            },
            MethodSpec {
                name: "dispatchSaveInstanceState",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::dispatch_save,
            },
            MethodSpec {
                name: "restoreHierarchyState",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::restore_hierarchy_state,
            },
            MethodSpec {
                name: "dispatchRestoreInstanceState",
                proto: "(Landroid/util/SparseArray;)V",
                handler: saved_state::dispatch_restore,
            },
            // cite: frameworks-base View.java#onSaveInstanceState, onRestoreInstanceState
            MethodSpec {
                name: "onSaveInstanceState",
                proto: "()Landroid/os/Parcelable;",
                handler: saved_state::save_view,
            },
            MethodSpec {
                name: "onRestoreInstanceState",
                proto: "(Landroid/os/Parcelable;)V",
                handler: saved_state::restore_view,
            },
            // cite: frameworks-base View.java#requestLayout, requestApplyInsets, forceLayout, isLayoutRequested, awakenScrollBars
            MethodSpec {
                name: "requestLayout",
                proto: "()V",
                handler: request_layout,
            },
            MethodSpec {
                name: "requestApplyInsets",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "forceLayout",
                proto: "()V",
                handler: request_layout,
            },
            MethodSpec {
                name: "isLayoutRequested",
                proto: "()Z",
                handler: is_layout_requested,
            },
            // cite: frameworks-base View.java#awakenScrollBars, cancelPendingInputEvents
            MethodSpec {
                name: "awakenScrollBars",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "cancelPendingInputEvents",
                proto: "()V",
                handler: cancel_pending_input_events,
            },
            MethodSpec {
                name: "onCancelPendingInputEvents",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base View.java#requestFocus, clearFocus, requestRectangleOnScreen, findFocus, performHapticFeedback, saveAttributeDataForStyleable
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
            MethodSpec {
                name: "requestRectangleOnScreen",
                proto: "(Landroid/graphics/Rect;Z)Z",
                handler: request_rectangle_on_screen_immediate,
            },
            MethodSpec {
                name: "requestRectangleOnScreen",
                proto: "(Landroid/graphics/Rect;)Z",
                handler: request_rectangle_on_screen,
            },
            MethodSpec {
                name: "findFocus",
                proto: "()Landroid/view/View;",
                handler: find_focus,
            },
            MethodSpec {
                name: "performHapticFeedback",
                proto: "(I)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "saveAttributeDataForStyleable",
                proto: "(Landroid/content/Context;[ILandroid/util/AttributeSet;Landroid/content/res/TypedArray;II)V",
                handler: save_attribute_data_for_styleable,
            },
            // cite: frameworks-base View.java#setId, getId, getUniqueDrawingId, getDrawingTime, findViewById, dispatchTouchEvent, onTouchEvent, dispatchHoverEvent, onHoverEvent, dispatchGenericMotionEvent, onGenericMotionEvent, performLongClick, setPressed, isPressed
            MethodSpec {
                name: "setId",
                proto: "(I)V",
                handler: set_id,
            },
            MethodSpec {
                name: "getId",
                proto: "()I",
                handler: get_id,
            },
            // cite: frameworks-base View.java#generateViewId
            MethodSpec {
                name: "generateViewId",
                proto: "()I",
                handler: generate_view_id,
            },
            MethodSpec {
                name: "getUniqueDrawingId",
                proto: "()J",
                handler: get_unique_drawing_id,
            },
            MethodSpec {
                name: "getDrawingTime",
                proto: "()J",
                handler: get_drawing_time,
            },
            MethodSpec {
                name: "findViewById",
                proto: "(I)Landroid/view/View;",
                handler: find_view_by_id,
            },
            MethodSpec {
                name: "dispatchTouchEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_touch_event,
            },
            MethodSpec {
                name: "onTouchEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: on_touch_event,
            },
            MethodSpec {
                name: "dispatchHoverEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_hover_event,
            },
            MethodSpec {
                name: "onHoverEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "dispatchGenericMotionEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_generic_motion_event,
            },
            MethodSpec {
                name: "onGenericMotionEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: on_generic_motion_event,
            },
            MethodSpec {
                name: "performLongClick",
                proto: "()Z",
                handler: perform_long_click,
            },
            MethodSpec {
                name: "performLongClick",
                proto: "(FF)Z",
                handler: perform_long_click,
            },
            MethodSpec {
                name: "setPressed",
                proto: "(Z)V",
                handler: set_pressed,
            },
            MethodSpec {
                name: "isPressed",
                proto: "()Z",
                handler: is_pressed,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/View$MeasureSpec;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base View.java#makeMeasureSpec
            MethodSpec {
                name: "makeMeasureSpec",
                proto: "(II)I",
                handler: measure_spec_make,
            },
            // cite: frameworks-base View.java#getMode, getSize
            MethodSpec {
                name: "getMode",
                proto: "(I)I",
                handler: measure_spec_part,
            },
            MethodSpec {
                name: "getSize",
                proto: "(I)I",
                handler: measure_spec_part,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/View$AccessibilityDelegate;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base View.java#AccessibilityDelegate
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/View$OnClickListener;",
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
        descriptor: crate::input_dispatcher::CHECK_FOR_LONG_PRESS,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Runnable;"],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base View.java#CheckForLongPress
            MethodSpec {
                name: "run",
                proto: "()V",
                handler: run_long_press_check,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/View$OnLongClickListener;",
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
        descriptor: "Landroid/view/View$OnCreateContextMenuListener;",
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
        descriptor: "Landroid/view/View$OnKeyListener;",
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
        descriptor: "Landroid/view/View$OnFocusChangeListener;",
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
        descriptor: "Landroid/view/View$OnTouchListener;",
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
        descriptor: "Landroid/view/View$OnHoverListener;",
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
        descriptor: "Landroid/view/View$OnGenericMotionListener;",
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
        descriptor: "Landroid/view/PointerIcon;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base PointerIcon.java#TYPE_NULL, TYPE_ARROW, TYPE_DEFAULT, TYPE_HAND, TYPE_CROSSHAIR, TYPE_TEXT, TYPE_GRAB, TYPE_GRABBING
            StaticFieldSpec {
                name: "TYPE_NULL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "TYPE_ARROW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1000),
            },
            StaticFieldSpec {
                name: "TYPE_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1000),
            },
            StaticFieldSpec {
                name: "TYPE_HAND",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1002),
            },
            StaticFieldSpec {
                name: "TYPE_CROSSHAIR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1007),
            },
            StaticFieldSpec {
                name: "TYPE_TEXT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1008),
            },
            StaticFieldSpec {
                name: "TYPE_GRAB",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1020),
            },
            StaticFieldSpec {
                name: "TYPE_GRABBING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1021),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PointerIcon.java#getSystemIcon
            MethodSpec {
                name: "getSystemIcon",
                proto: "(Landroid/content/Context;I)Landroid/view/PointerIcon;",
                handler: pointer_icon_get_system_icon,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/View$OnDragListener;",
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
        descriptor: "Landroid/view/View$OnAttachStateChangeListener;",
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
        descriptor: "Landroid/view/View$OnApplyWindowInsetsListener;",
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

fn view_field(type_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn render_node_field(type_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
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

fn perform_click(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let handled = call.vm().perform_view_click(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn measure(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .measure_view_with_dispatch(invocation, call.depth() + 1)?
        .map(|()| DexExecutionResult::Void))
}

fn transform_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_transform_matrix(invocation, call.method().name.as_str())
        .map(|()| DexExecutionResult::Void))
}

fn set_tag_keyed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_tag(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_tag_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_default_view_tag(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_tag_keyed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_tag(invocation)
        .map(DexExecutionResult::Value))
}

fn get_tag_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_default_view_tag(invocation)
        .map(DexExecutionResult::Value))
}

fn get_parent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().read_view_parent(inv))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn get_display(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/Display;.bootstrap"),
    ))))
}

fn is_in_edit_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn get_root_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_root(invocation)
        .map(DexExecutionResult::Value))
}

fn get_key_dispatcher_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(view), Some(invocation)) = (call.arg(0), call.invocation()) else {
        return Ok(None);
    };
    if !call.vm().view_value_is_attached_to_window(view) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let Some(root) = call.vm().read_view_root(invocation) else {
        return Ok(None);
    };
    let field = DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: "Landroid/view/KeyEvent$DispatcherState;".to_owned(),
        name: "mKeyDispatchState".to_owned(),
    };
    let state = call.read_field(&root, &field).unwrap_or_else(|| {
        let state = call.alloc_object("Landroid/view/KeyEvent$DispatcherState;");
        call.write_field(&root, &field, state.clone());
        state
    });
    Ok(Some(DexExecutionResult::Value(state)))
}

fn get_root_window_insets(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_root_window_insets(invocation)
        .map(DexExecutionResult::Value))
}

fn get_window_insets_controller(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Landroid/view/WindowInsetsController;:view:{key}")),
    ))))
}

fn find_on_back_invoked_dispatcher(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let mut cur_key = map_identity_key(&args[0]);
    let window_key = {
        let ws = call.vm().framework().window.borrow();
        let view_parents = &call.vm().framework().view.borrow().view_parents;
        let mut found = ws.window_key_for_view(&cur_key);
        let mut hops = 0;
        while found.is_none() && hops < 64 {
            let Some(parent) = view_parents.get(&cur_key) else {
                break;
            };
            cur_key = map_identity_key(parent);
            found = ws.window_key_for_view(&cur_key);
            hops += 1;
        }
        found
    };
    if let Some(window_key) = window_key {
        return Ok(Some(DexExecutionResult::Value(
            crate::framework::android::window::window_back_dispatcher_ref(&window_key),
        )));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/window/OnBackInvokedDispatcher;.bootstrap"),
    ))))
}

fn get_handler(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_handler(invocation)
        .map(DexExecutionResult::Value))
}

fn get_view_tree_observer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Landroid/view/ViewTreeObserver;:{key}")),
    ))))
}

fn add_on_attach_state_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_attach_state_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_attach_state_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_attach_state_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn is_attached_to_window(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().view_is_attached_to_window(inv))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

fn is_hardware_accelerated(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().view_is_hardware_accelerated(inv))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#getDrawableState
fn get_drawable_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    call.vm()
        .call_java_method(
            receiver,
            "onCreateDrawableState",
            &["I"],
            "[I",
            &[DexValue::Int(0)],
            call.depth() + 1,
        )
        .map(|states| Some(DexExecutionResult::Value(states)))
}

// cite: frameworks-base View.java#onCreateDrawableState
fn on_create_drawable_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(extra_space)]) = call.args() else {
        return Ok(None);
    };
    let states = view_drawable_states(call, receiver, *extra_space as usize);
    Ok(Some(DexExecutionResult::Value(drawable_state_array(
        call, states,
    ))))
}

// cite: frameworks-base CompoundButton.java#onCreateDrawableState, CHECKED_STATE_SET
// cite: frameworks-base CheckedTextView.java#onCreateDrawableState, CHECKED_STATE_SET
pub(crate) fn create_checkable_drawable_state(
    call: &FrameworkCall<'_>,
    view: &DexValue,
    extra_space: i32,
    checked: bool,
) -> DexValue {
    const STATE_CHECKED: i32 = 0x0101_00a0;
    let mut states = view_drawable_states(call, view, extra_space as usize + 1);
    if checked {
        append_drawable_states(&mut states, &[STATE_CHECKED]);
    }
    drawable_state_array(call, states)
}

// cite: frameworks-base View.java#onCreateDrawableState
// cite: frameworks-base StateSet.java#get, VIEW_STATE_IDS
fn view_drawable_states(call: &FrameworkCall<'_>, view: &DexValue, extra_space: usize) -> Vec<i32> {
    const STATE_FOCUSED: i32 = 0x0101_009c;
    const STATE_WINDOW_FOCUSED: i32 = 0x0101_009d;
    const STATE_ENABLED: i32 = 0x0101_009e;
    const STATE_PRESSED: i32 = 0x0101_00a7;
    const STATE_ACCELERATED: i32 = 0x0101_031b;
    let flag = |name, default| match call.read_field(view, &view_field("Z", name)) {
        Some(DexValue::Int(value)) => value != 0,
        _ => default,
    };
    let attached = call.vm().view_value_is_attached_to_window(view);
    let mut states: Vec<i32> = [
        (STATE_FOCUSED, flag("focused", false)),
        (STATE_WINDOW_FOCUSED, attached),
        (STATE_ENABLED, flag("enabled", true)),
        (STATE_PRESSED, flag("pressed", false)),
        (STATE_ACCELERATED, attached),
    ]
    .into_iter()
    .filter_map(|(state, on)| on.then_some(state))
    .collect();
    states.resize(states.len() + extra_space, 0);
    states
}

fn drawable_state_array(call: &FrameworkCall<'_>, states: Vec<i32>) -> DexValue {
    call.vm().allocate_filled_array(
        "[I".to_owned(),
        states.into_iter().map(DexValue::Int).collect(),
    )
}

// cite: frameworks-base View.java#mergeDrawableStates
fn append_drawable_states(base: &mut [i32], additional: &[i32]) -> bool {
    let end = base
        .iter()
        .rposition(|state| *state != 0)
        .map_or(0, |last| last + 1);
    let Some(free) = base.get_mut(end..end + additional.len()) else {
        return false;
    };
    free.copy_from_slice(additional);
    true
}

fn merge_drawable_states(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([base, additional]) = call.args() else {
        return Ok(None);
    };
    let ints = |array: &DexValue| -> Option<Vec<i32>> {
        call.vm()
            .array_to_vec(array)?
            .iter()
            .map(|value| match value {
                DexValue::Int(state) => Some(*state),
                _ => None,
            })
            .collect()
    };
    let (Some(mut states), Some(additional)) = (ints(base), ints(additional)) else {
        return Ok(None);
    };
    if !append_drawable_states(&mut states, &additional) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;"),
        )));
    }
    let states = states.into_iter().map(DexValue::Int).collect();
    call.vm().array_replace_values(base, states);
    Ok(Some(DexExecutionResult::Value(base.clone())))
}

fn has_window_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().view_has_window_focus(inv))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#layout, addOnLayoutChangeListener
fn layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation().cloned() else {
        return Ok(None);
    };
    let [receiver, DexValue::Int(left), DexValue::Int(top), DexValue::Int(right), DexValue::Int(bottom)] =
        invocation.arguments.as_slice()
    else {
        return Ok(None);
    };
    let read_bound = |name: &str| -> i32 {
        match call.read_field(receiver, &view_field("I", name)) {
            Some(DexValue::Int(v)) => v,
            _ => 0,
        }
    };
    let old_l = read_bound("left");
    let old_t = read_bound("top");
    let old_r = read_bound("right");
    let old_b = read_bound("bottom");
    call.write_field(
        receiver,
        &crate::framework::prelude::view_placed_by_layout_field(),
        DexValue::Int(1),
    );
    call.vm()
        .lay_out_view(receiver, [*left, *top, *right, *bottom], call.depth() + 1)?;
    let key = call.value_identity_key(receiver);
    let listeners = call
        .view()
        .view_layout_change_listeners
        .get(&key)
        .cloned()
        .unwrap_or_default();
    for listener in listeners {
        let Some(desc) = call.value_class_descriptor(&listener).map(str::to_owned) else {
            continue;
        };
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "onLayoutChange".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VLIIIIIIII".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "Landroid/view/View;".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                ],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let depth = call.depth();
            let args = vec![
                listener,
                receiver.clone(),
                DexValue::Int(*left),
                DexValue::Int(*top),
                DexValue::Int(*right),
                DexValue::Int(*bottom),
                DexValue::Int(old_l),
                DexValue::Int(old_t),
                DexValue::Int(old_r),
                DexValue::Int(old_b),
            ];
            let res = call
                .vm()
                .execute_method(None, &resolved, Some(&args), depth + 1)?;
            if !matches!(res, DexExecutionResult::Void) {
                return Ok(Some(res));
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#addOnLayoutChangeListener
fn add_on_layout_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, listener]) = call.args() else {
        return Ok(None);
    };
    if matches!(listener, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = call.value_identity_key(receiver);
    let listener = listener.clone();
    let mut view = call.view_mut();
    let entry = view.view_layout_change_listeners.entry(key).or_default();
    if !entry.contains(&listener) {
        entry.push(listener);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#removeOnLayoutChangeListener
fn remove_on_layout_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, listener]) = call.args() else {
        return Ok(None);
    };
    if matches!(listener, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = call.value_identity_key(receiver);
    let listener = listener.clone();
    if let Some(entry) = call.view_mut().view_layout_change_listeners.get_mut(&key) {
        entry.retain(|item| item != &listener);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#clearAnimation
fn clear_animation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(
        &receiver,
        &view_field("Landroid/view/animation/Animation;", "mCurrentAnimation"),
        DexValue::Null,
    );
    call.view_mut().request_draw_traversal();
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#cancelPendingInputEvents
fn cancel_pending_input_events(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(desc) = call.value_class_descriptor(&receiver).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "onCancelPendingInputEvents".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            let depth = call.depth();
            let res = call.vm().execute_method(
                None,
                &resolved,
                Some(std::slice::from_ref(&receiver)),
                depth + 1,
            )?;
            if !matches!(res, DexExecutionResult::Void) {
                return Ok(Some(res));
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_bound(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bound(invocation, call.method().name.as_str())
        .map(|()| DexExecutionResult::Void))
}

fn set_measured_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_set_measured_dimension(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn on_measure(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_measure(invocation)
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

fn invalidate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_invalidated(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base View.java#invalidate
fn invalidate_rect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let mut whole = invocation.clone();
    whole.arguments.truncate(1);
    Ok(call
        .vm()
        .write_view_invalidated(&whole)
        .map(|()| DexExecutionResult::Void))
}

fn get_measured_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_measured_dimension(invocation, call.method().name.as_str())
        .map(DexExecutionResult::Int))
}

fn unschedule_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_unschedule_drawable(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_resources(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/Resources;.bootstrap"),
    ))))
}

fn set_foreground(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !matches!(args[1], DexValue::Null | DexValue::Int(0))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_background(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_background(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_background_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_background_color(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_background_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let Some(DexValue::Int(resource_id)) = args.get(1) else {
        return Ok(None);
    };
    let background = if *resource_id == 0 {
        DexValue::Null
    } else {
        call.vm()
            .drawable_resource_value(u32::from_ne_bytes(resource_id.to_ne_bytes()))
    };
    call.write_field(
        receiver,
        &view_field("Landroid/graphics/drawable/Drawable;", "background"),
        background,
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#getBackground
// cite: frameworks-base styles_material.xml#Widget.Material.Button
fn get_background(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(background) = call.vm().read_view_background(invocation) else {
        return Ok(None);
    };
    let receiver = &invocation.arguments[0];
    if matches!(background, DexValue::Null)
        && call.value_class_descriptor(receiver) == Some("Landroid/widget/Button;")
    {
        let field = view_field("Landroid/graphics/drawable/Drawable;", "mDefaultBackground");
        let drawable = match call.read_field(receiver, &field) {
            Some(drawable) => drawable,
            None => {
                let drawable = call.alloc_object("Landroid/graphics/drawable/RippleDrawable;");
                call.write_field(receiver, &field, drawable.clone());
                drawable
            }
        };
        return Ok(Some(DexExecutionResult::Value(drawable)));
    }
    Ok(Some(DexExecutionResult::Value(background)))
}

fn minimum_size_field(method_name: &str) -> DexFieldId {
    if method_name.ends_with("Width") {
        view_field("I", "minWidth")
    } else {
        view_field("I", "minHeight")
    }
}

fn get_minimum_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let field = minimum_size_field(call.method().name.as_str());
    Ok(call
        .vm()
        .read_view_int_field(invocation, &field, 0)
        .map(DexExecutionResult::Int))
}

fn get_suggested_minimum_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if !matches!(
        call.vm().read_view_background(invocation),
        Some(DexValue::Null)
    ) {
        return Ok(None);
    }
    let field = minimum_size_field(call.method().name.as_str());
    Ok(call
        .vm()
        .read_view_int_field(invocation, &field, 0)
        .map(DexExecutionResult::Int))
}

fn set_minimum_width(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field_and_request_layout(invocation, &view_field("I", "minWidth"))
        .map(|()| DexExecutionResult::Void))
}

fn set_minimum_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field_and_request_layout(invocation, &view_field("I", "minHeight"))
        .map(|()| DexExecutionResult::Void))
}

fn set_background_tint_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_background_tint_list(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_background_tint_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_background_tint_list(invocation)
        .map(DexExecutionResult::Value))
}

fn set_background_tint_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_background_tint_mode(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_background_tint_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_background_tint_mode(invocation)
        .map(DexExecutionResult::Value))
}

fn set_outline_provider(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_outline_provider(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_outline_provider(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_outline_provider(invocation)
        .map(DexExecutionResult::Value))
}

fn set_content_description(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_content_description(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_content_description(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_content_description(invocation)
        .map(DexExecutionResult::Value))
}

fn set_tooltip_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_tooltip_text(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_tooltip_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_tooltip_text(invocation)
        .map(DexExecutionResult::Value))
}

fn get_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().active_context_value(),
    )))
}

fn has_on_click_listeners(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(view) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(view);
    let has = call
        .vm()
        .framework()
        .view
        .borrow()
        .view_click_listeners
        .contains_key(&key);
    Ok(Some(DexExecutionResult::Int(i32::from(has))))
}

fn get_window_token(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let key = call.value_identity_key(&args[0]);
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Landroid/os/IBinder;:window-token:{key}")),
    ))))
}

fn get_autofill_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_autofill_id(invocation)
        .map(DexExecutionResult::Value))
}

fn is_laid_out(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| call.vm().read_view_is_laid_out(inv))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#inflate
fn static_inflate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([context, DexValue::Int(resource_id), root]) = call.args() else {
        return Ok(None);
    };
    if matches!(context, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let root_is_null = matches!(root, DexValue::Null | DexValue::Int(0));
    let normalized_root = if root_is_null {
        DexValue::Null
    } else {
        root.clone()
    };
    let attach_to_root = i32::from(!root_is_null);
    let inflater_inv = crate::dex_interpreter::DexInvocation {
        arguments: smallvec::smallvec![
            DexValue::Reference(std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")),
            DexValue::Int(*resource_id),
            normalized_root,
            DexValue::Int(attach_to_root),
        ],
        ..invocation.clone()
    };
    let inflated = call
        .vm()
        .layout_inflater_inflate_and_finish(&inflater_inv, 4, call.depth())?;
    Ok(Some(DexExecutionResult::Value(inflated)))
}

fn get_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|inv| {
            call.vm()
                .read_view_dimension(inv, call.method().name.as_str())
        })
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#offsetTopAndBottom
fn offset_top_and_bottom(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let offset = *offset;
    if offset != 0 {
        for name in ["top", "bottom"] {
            let field = DexFieldId {
                class_descriptor: "Landroid/view/View;".to_owned(),
                type_descriptor: "I".to_owned(),
                name: name.to_owned(),
            };
            let cur = match call.read_field(&receiver, &field) {
                Some(DexValue::Int(v)) => v,
                _ => 0,
            };
            call.write_field(&receiver, &field, DexValue::Int(cur.wrapping_add(offset)));
        }
        call.view_mut().request_draw_traversal();
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#offsetLeftAndRight
fn offset_left_and_right(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let offset = *offset;
    if offset != 0 {
        for name in ["left", "right"] {
            let field = DexFieldId {
                class_descriptor: "Landroid/view/View;".to_owned(),
                type_descriptor: "I".to_owned(),
                name: name.to_owned(),
            };
            let cur = match call.read_field(&receiver, &field) {
                Some(DexValue::Int(v)) => v,
                _ => 0,
            };
            call.write_field(&receiver, &field, DexValue::Int(cur.wrapping_add(offset)));
        }
        call.view_mut().request_draw_traversal();
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#hasFocusable
fn view_scroll_indicators_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mScrollIndicators".to_owned(),
    }
}

// cite: frameworks-base View.java#setScrollIndicators
fn set_scroll_indicators_single(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(indicators)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, indicators) = (receiver.clone(), *indicators & 0x3f);
    call.write_field(
        &receiver,
        &view_scroll_indicators_field(),
        DexValue::Int(indicators),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#setScrollIndicators
fn set_scroll_indicators_masked(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(indicators), DexValue::Int(mask)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, indicators, mask) = (receiver.clone(), *indicators, *mask & 0x3f);
    let current = match call.read_field(&receiver, &view_scroll_indicators_field()) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    let updated = (current & !mask) | (indicators & mask);
    call.write_field(
        &receiver,
        &view_scroll_indicators_field(),
        DexValue::Int(updated),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#getScrollIndicators
fn get_scroll_indicators(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let current = match call.read_field(receiver, &view_scroll_indicators_field()) {
        Some(DexValue::Int(v)) => v & 0x3f,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(current)))
}

fn has_focusable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let visibility = match call.read_field(
        receiver,
        &DexFieldId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "visibility".to_owned(),
        },
    ) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    if visibility != 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let focusable = match call.read_field(
        receiver,
        &DexFieldId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            type_descriptor: "Z".to_owned(),
            name: "focusable".to_owned(),
        },
    ) {
        Some(DexValue::Int(v)) => v != 0,
        _ => false,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(focusable))))
}

fn get_location_on_screen(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_location_into_array(invocation, true)
        .map(|()| DexExecutionResult::Void))
}

fn get_location_in_window(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_location_into_array(invocation, false)
        .map(|()| DexExecutionResult::Void))
}

fn get_window_visible_display_frame(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_window_visible_display_frame(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_padding(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_padding(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_padding(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let padding_name = match call.method().name.as_str() {
        "getPaddingLeft" => "paddingLeft",
        "getPaddingTop" => "paddingTop",
        "getPaddingRight" => "paddingRight",
        "getPaddingBottom" => "paddingBottom",
        _ => return Ok(None),
    };
    let value = call
        .arg(0)
        .and_then(|receiver| call.read_field(receiver, &view_field("I", padding_name)))
        .and_then(|value| match value {
            DexValue::Int(value) => Some(value),
            _ => None,
        })
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#getPaddingStart, getPaddingEnd, getLayoutDirection
fn get_padding_relative(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const LAYOUT_DIRECTION_RTL: i32 = 1;
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if let Some(DexValue::Int(LAYOUT_DIRECTION_RTL)) =
        call.read_field(&receiver, &view_field("I", "layoutDirection"))
    {
        return Ok(None);
    }
    let padding_name = match call.method().name.as_str() {
        "getPaddingStart" => "paddingLeft",
        "getPaddingEnd" => "paddingRight",
        _ => return Ok(None),
    };
    let value = match call.read_field(&receiver, &view_field("I", padding_name)) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#resolveSizeAndState, MEASURED_STATE_MASK, MEASURED_STATE_TOO_SMALL
fn resolve_size_and_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const MODE_MASK: i32 = 0x3 << 30;
    const EXACTLY: i32 = 1 << 30;
    const AT_MOST: i32 = 2 << 30;
    const MEASURED_STATE_MASK: i32 = 0xff00_0000_u32 as i32;
    const MEASURED_STATE_TOO_SMALL: i32 = 0x0100_0000;
    let Some(
        [DexValue::Int(size), DexValue::Int(measure_spec), DexValue::Int(child_measured_state)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let (size, measure_spec, child_measured_state) = (*size, *measure_spec, *child_measured_state);
    let spec_mode = measure_spec & MODE_MASK;
    let spec_size = measure_spec & !MODE_MASK;
    let result = match spec_mode {
        AT_MOST if spec_size < size => spec_size | MEASURED_STATE_TOO_SMALL,
        EXACTLY => spec_size,
        _ => size,
    };
    Ok(Some(DexExecutionResult::Int(
        result | (child_measured_state & MEASURED_STATE_MASK),
    )))
}

// cite: frameworks-base View.java#setClipToOutline, damageInParent
fn set_clip_to_outline(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(clip)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let clip = i32::from(*clip != 0);
    let field = view_field("Z", "clipToOutline");
    let previous = match call.read_field(&receiver, &field) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    };
    call.write_field(&receiver, &field, DexValue::Int(clip));
    if previous != clip {
        call.vm().mark_view_render_node_dirty(&receiver);
    }
    call.view_mut().request_draw_traversal();
    Ok(Some(DexExecutionResult::Void))
}

fn set_window_insets_animation_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_window_insets_animation_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_view_translation_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_translation_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_click_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_click_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_key_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_key_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_touch_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_touch_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_on_drag_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_drag_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn play_sound_effect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !matches!(args[1], DexValue::Int(_))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn post_on_animation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_view_runnable(invocation, Some(0))
        .map(|_| DexExecutionResult::Void))
}

// cite: frameworks-base View.java#onCheckIsTextEditor
// cite: frameworks-base TextView.java#onCheckIsTextEditor
fn on_check_is_text_editor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(view) = call.arg(0) else {
        return Ok(None);
    };
    let mut current = call.value_class_descriptor(view).map(str::to_owned);
    while let Some(descriptor) = current {
        if descriptor == "Landroid/widget/EditText;" {
            return Ok(None);
        }
        current = call.vm().superclass_descriptor(&descriptor);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn post_on_animation_delayed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(post_delayed(call)?.map(|_| DexExecutionResult::Void))
}

// cite: frameworks-base View.java#setAccessibilityDelegate, getAccessibilityDelegate
fn set_accessibility_delegate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([view, delegate]) = call.args() else {
        return Ok(None);
    };
    let (view, delegate) = (view.clone(), delegate.clone());
    call.write_field(&view, &accessibility_delegate_field(), delegate);
    Ok(Some(DexExecutionResult::Void))
}

fn get_accessibility_delegate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(view) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.read_field(view, &accessibility_delegate_field())
            .unwrap_or(DexValue::Null),
    )))
}

fn accessibility_delegate_field() -> DexFieldId {
    view_field(
        "Landroid/view/View$AccessibilityDelegate;",
        "mAccessibilityDelegate",
    )
}

fn post(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_view_runnable(invocation, Some(0))
        .map(DexExecutionResult::Int))
}

fn post_delayed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_view_runnable(invocation, None)
        .map(DexExecutionResult::Int))
}

fn remove_callbacks(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_callbacks(invocation)
        .map(DexExecutionResult::Int))
}

fn set_visibility(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_visibility(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_visibility(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_visibility(invocation)
        .map(DexExecutionResult::Int))
}

fn is_shown(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_is_shown(invocation)
        .map(DexExecutionResult::Int))
}

fn set_system_ui_visibility(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_system_ui_visibility(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_system_ui_visibility(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_system_ui_visibility(invocation)
        .map(DexExecutionResult::Int))
}

fn set_layout_params(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_layout_params(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_layout_params(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_layout_params(invocation)
        .map(DexExecutionResult::Value))
}

fn set_focusable_bool(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_focusable_bool(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_focusable_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_focusable_mode(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_focusable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(invocation, &view_field("I", "focusableMode"), 0)
        .map(DexExecutionResult::Int))
}

fn set_focusable_in_touch_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "focusableInTouchMode"))
        .map(|()| DexExecutionResult::Void))
}

fn is_focus_flag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let field_name = match call.method().name.as_str() {
        "isFocusable" => "focusable",
        "isFocusableInTouchMode" => "focusableInTouchMode",
        _ => return Ok(None),
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", field_name), 0)
        .map(DexExecutionResult::Int))
}

fn set_default_focus_highlight_enabled(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "defaultFocusHighlightEnabled"))
        .map(|()| DexExecutionResult::Void))
}

fn get_default_focus_highlight_enabled(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(
            invocation,
            &view_field("Z", "defaultFocusHighlightEnabled"),
            1,
        )
        .map(DexExecutionResult::Int))
}

fn is_focused(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "focused"), 0)
        .map(DexExecutionResult::Int))
}

fn set_force_dark_allowed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "forceDarkAllowed"))
        .map(|()| DexExecutionResult::Void))
}

fn is_force_dark_allowed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "forceDarkAllowed"), 1)
        .map(DexExecutionResult::Int))
}

fn set_over_scroll_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field(invocation, &view_field("I", "overScrollMode"))
        .map(|()| DexExecutionResult::Void))
}

fn get_over_scroll_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(invocation, &view_field("I", "overScrollMode"), 1)
        .map(DexExecutionResult::Int))
}

fn set_layout_direction(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_layout_direction(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_keep_screen_on(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "keepScreenOn"))
        .map(|()| DexExecutionResult::Void))
}

fn get_keep_screen_on(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "keepScreenOn"), 0)
        .map(DexExecutionResult::Int))
}

fn set_requested_frame_rate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_requested_frame_rate(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn set_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_render_node_float_property(
            invocation,
            &view_field("F", "alpha"),
            &render_node_field("F", "alpha"),
            1.0,
        )
        .map(|()| DexExecutionResult::Void))
}

fn get_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_float_field(invocation, &view_field("F", "alpha"), 1.0)
        .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
}

// cite: frameworks-base View.java#setRenderEffect
fn clear_render_effect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Null | DexValue::Int(0)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn set_elevation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_render_node_float_property(
            invocation,
            &view_field("F", "elevation"),
            &render_node_field("F", "elevation"),
            0.0,
        )
        .map(|()| DexExecutionResult::Void))
}

fn get_elevation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_float_field(invocation, &view_field("F", "elevation"), 0.0)
        .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
}

// cite: frameworks-base View.java#setRotation
fn set_rotation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_render_node_float_property(
            invocation,
            &view_field("F", "rotation"),
            &render_node_field("F", "rotationZ"),
            0.0,
        )
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base View.java#getRotation
fn get_rotation(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_float_field(invocation, &view_field("F", "rotation"), 0.0)
        .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
}

macro_rules! view_float_property {
    ($set:ident, $get:ident, $view_name:literal, $node_name:literal, $default:literal) => {
        fn $set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            let Some(invocation) = call.invocation() else {
                return Ok(None);
            };
            Ok(call
                .vm()
                .write_view_render_node_float_property(
                    invocation,
                    &view_field("F", $view_name),
                    &render_node_field("F", $node_name),
                    $default,
                )
                .map(|()| DexExecutionResult::Void))
        }

        fn $get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            let Some(invocation) = call.invocation() else {
                return Ok(None);
            };
            Ok(call
                .vm()
                .read_view_float_field(invocation, &view_field("F", $view_name), $default)
                .map(|v| DexExecutionResult::Value(DexValue::Float(v))))
        }
    };
}

// cite: frameworks-base View.java#setTranslationX, getTranslationX, setTranslationY, getTranslationY, setScaleX, getScaleX, setScaleY, getScaleY
view_float_property!(
    set_translation_x,
    get_translation_x,
    "translationX",
    "translationX",
    0.0
);
view_float_property!(
    set_translation_y,
    get_translation_y,
    "translationY",
    "translationY",
    0.0
);
view_float_property!(set_scale_x, get_scale_x, "scaleX", "scaleX", 1.0);
view_float_property!(set_scale_y, get_scale_y, "scaleY", "scaleY", 1.0);

// cite: frameworks-base View.java#getMatrix, getPivotX, getPivotY
fn get_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(view) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let property = |name: &str, default: f32| match call.read_field(&view, &view_field("F", name)) {
        Some(DexValue::Float(value)) => value,
        _ => default,
    };
    let half_size = |start: &str, end: &str| {
        (call.vm().read_view_bound(&view, end) - call.vm().read_view_bound(&view, start)) as f32
            / 2.0
    };
    let pivot = (half_size("left", "right"), half_size("top", "bottom"));
    let mut matrix =
        Matrix::translate((property("translationX", 0.0), property("translationY", 0.0)));
    matrix.pre_rotate(property("rotation", 0.0), Some(pivot.into()));
    matrix.pre_scale(
        (property("scaleX", 1.0), property("scaleY", 1.0)),
        Some(pivot.into()),
    );
    let result = call
        .vm()
        .allocate_object("Landroid/graphics/Matrix;".to_owned());
    store_matrix(call, &result, &matrix);
    Ok(Some(DexExecutionResult::Value(result)))
}

// cite: frameworks-base View.java#getFitsSystemWindows
fn get_fits_system_windows(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let value = match call.read_field(receiver, &view_field("Z", "fitsSystemWindows")) {
        Some(DexValue::Int(v)) => i32::from(v != 0),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base View.java#setFitsSystemWindows
fn set_fits_system_windows(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(fits)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let fits = i32::from(*fits != 0);
    call.write_field(
        &receiver,
        &view_field("Z", "fitsSystemWindows"),
        DexValue::Int(fits),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#setStateListAnimator
fn set_state_list_animator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, animator]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let animator = animator.clone();
    call.write_field(
        &receiver,
        &view_field(
            "Landroid/animation/StateListAnimator;",
            "mStateListAnimator",
        ),
        animator,
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#getStateListAnimator
fn get_state_list_animator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let value = call
        .read_field(
            receiver,
            &view_field(
                "Landroid/animation/StateListAnimator;",
                "mStateListAnimator",
            ),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn set_important_for_accessibility(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field(invocation, &view_field("I", "importantForAccessibility"))
        .map(|()| DexExecutionResult::Void))
}

fn get_important_for_accessibility(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(invocation, &view_field("I", "importantForAccessibility"), 0)
        .map(DexExecutionResult::Int))
}

fn set_important_for_autofill(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field(invocation, &view_field("I", "importantForAutofill"))
        .map(|()| DexExecutionResult::Void))
}

fn get_important_for_autofill(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(invocation, &view_field("I", "importantForAutofill"), 0)
        .map(DexExecutionResult::Int))
}

fn set_important_for_content_capture(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_int_field(invocation, &view_field("I", "importantForContentCapture"))
        .map(|()| DexExecutionResult::Void))
}

fn get_important_for_content_capture(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_int_field(
            invocation,
            &view_field("I", "importantForContentCapture"),
            0,
        )
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base View.java#hasTransientState, setHasTransientState
// cite: frameworks-base ViewGroup.java#hasTransientState, childHasTransientStateChanged
fn has_transient_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
        return Ok(None);
    }
    let self_count = match call.vm().read_stored_instance_field(
        &invocation.arguments[0],
        &view_field("I", "mTransientStateCount"),
    ) {
        Some(DexValue::Int(count)) => count,
        _ => 0,
    };
    let child_count = match call.vm().read_stored_instance_field(
        &invocation.arguments[0],
        &view_field("I", "mChildCountWithTransientState"),
    ) {
        Some(DexValue::Int(count)) => count,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        self_count > 0 || child_count > 0,
    ))))
}

fn set_has_transient_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation().cloned() else {
        return Ok(None);
    };
    if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
        return Ok(None);
    }
    let DexValue::Int(flag) = invocation.arguments[1] else {
        return Ok(None);
    };
    let receiver = invocation.arguments[0].clone();
    let field = view_field("I", "mTransientStateCount");
    let current = match call.vm().read_stored_instance_field(&receiver, &field) {
        Some(DexValue::Int(count)) => count,
        _ => 0,
    };
    let next = if flag != 0 {
        current.saturating_add(1)
    } else {
        (current - 1).max(0)
    };
    call.vm()
        .write_stored_instance_field(&receiver, &field, DexValue::Int(next));
    let delta: i32 = if current == 0 && next > 0 {
        1
    } else if current > 0 && next == 0 {
        -1
    } else {
        0
    };
    if delta != 0 {
        let child_field = view_field("I", "mChildCountWithTransientState");
        let mut cursor = receiver;
        let mut visited = std::collections::HashSet::new();
        while visited.insert(call.value_identity_key(&cursor)) {
            let parent = call.view().view_parents.get_value(&cursor).cloned();
            let Some(parent) = parent else {
                break;
            };
            let prev_children = match call.vm().read_stored_instance_field(&parent, &child_field) {
                Some(DexValue::Int(count)) => count,
                _ => 0,
            };
            let next_children = (prev_children + delta).max(0);
            call.vm().write_stored_instance_field(
                &parent,
                &child_field,
                DexValue::Int(next_children),
            );
            let parent_toggled = (prev_children == 0 && next_children > 0)
                || (prev_children > 0 && next_children == 0);
            if !parent_toggled {
                break;
            }
            cursor = parent;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base View.java#setEnabled, isEnabled
fn set_enabled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "enabled"))
        .map(|()| DexExecutionResult::Void))
}

fn is_enabled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "enabled"), 1)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base View.java#setAccessibilityHeading, isAccessibilityHeading
fn set_accessibility_heading(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "accessibilityHeading"))
        .map(|()| DexExecutionResult::Void))
}

fn is_accessibility_heading(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "accessibilityHeading"), 0)
        .map(DexExecutionResult::Int))
}

fn set_clickable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "clickable"))
        .map(|()| DexExecutionResult::Void))
}

fn is_clickable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "clickable"), 0)
        .map(DexExecutionResult::Int))
}

fn set_long_clickable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "longClickable"))
        .map(|()| DexExecutionResult::Void))
}

fn is_long_clickable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "longClickable"), 0)
        .map(DexExecutionResult::Int))
}

fn set_scroll_container(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "scrollContainer"))
        .map(|()| DexExecutionResult::Void))
}

fn is_scroll_container(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "scrollContainer"), 0)
        .map(DexExecutionResult::Int))
}

fn set_save_from_parent_enabled(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_bool_field(invocation, &view_field("Z", "saveFromParentEnabled"))
        .map(|()| DexExecutionResult::Void))
}

fn is_save_from_parent_enabled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "saveFromParentEnabled"), 1)
        .map(DexExecutionResult::Int))
}

fn set_system_gesture_exclusion_rects(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_system_gesture_exclusion_rects(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn request_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().write_view_layout_requested(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn is_layout_requested(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_bool_field(invocation, &view_field("Z", "layoutRequested"), 0)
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
    let is_focused = call
        .vm()
        .focused_view()
        .is_some_and(|focused| map_identity_key(&focused) == map_identity_key(view));
    if is_focused {
        let _ = crate::input_dispatcher::set_focused_view_with_callbacks(
            call.vm(),
            None,
            crate::input_dispatcher::FOCUS_DOWN,
            call.depth(),
        )?;
    } else {
        call.vm()
            .write_stored_instance_field(view, &view_field("Z", "focused"), DexValue::Int(0));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn has_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.args().and_then(|a| a.first()) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let found = crate::input_dispatcher::find_focus_in_subtree(call.vm(), receiver).is_some();
    Ok(Some(DexExecutionResult::Int(i32::from(found))))
}

fn find_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.args().and_then(|a| a.first()) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let found = crate::input_dispatcher::find_focus_in_subtree(call.vm(), receiver)
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(found)))
}

fn set_on_focus_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    call.vm().write_stored_instance_field(
        &args[0],
        &view_field(
            "Landroid/view/View$OnFocusChangeListener;",
            "onFocusChangeListener",
        ),
        args[1].clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn get_on_focus_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.args().and_then(|a| a.first()) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let listener = call
        .vm()
        .read_stored_instance_field(
            receiver,
            &view_field(
                "Landroid/view/View$OnFocusChangeListener;",
                "onFocusChangeListener",
            ),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(listener)))
}

fn focus_search_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let DexValue::Int(direction) = args[1] else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let root = call
        .vm()
        .framework()
        .window
        .borrow()
        .top_focusable_window()
        .and_then(|w| w.root_view.clone())
        .unwrap_or_else(|| args[0].clone());
    let next = crate::input_dispatcher::focus_search(call.vm(), &root, Some(&args[0]), direction)
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(next)))
}

fn dispatch_key_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let (key_code, action) =
        crate::framework::android::view::key_event::read_key_event_data(call.vm(), &args[1])
            .map(|d| (d.key_code, d.action))
            .unwrap_or((0, 0));
    let handled = crate::input_dispatcher::dispatch_view_key_event_default(
        call.vm(),
        &args[0],
        &args[1],
        key_code,
        action,
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn dispatch_key_shortcut_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let key_code =
        crate::framework::android::view::key_event::read_key_event_data(call.vm(), &args[1])
            .map(|d| d.key_code)
            .unwrap_or(0);
    let handled = crate::input_dispatcher::dispatch_view_key_shortcut_event(
        call.vm(),
        &args[0],
        &args[1],
        key_code,
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn next_focus_field_name(method_name: &str) -> Option<&'static str> {
    match method_name {
        "setNextFocusDownId" | "getNextFocusDownId" => Some("nextFocusDownId"),
        "setNextFocusUpId" | "getNextFocusUpId" => Some("nextFocusUpId"),
        "setNextFocusLeftId" | "getNextFocusLeftId" => Some("nextFocusLeftId"),
        "setNextFocusRightId" | "getNextFocusRightId" => Some("nextFocusRightId"),
        "setNextFocusForwardId" | "getNextFocusForwardId" => Some("nextFocusForwardId"),
        _ => None,
    }
}

fn set_next_focus_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let DexValue::Int(id) = args[1] else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if let Some(field) = next_focus_field_name(call.method().name.as_str()) {
        call.vm()
            .write_stored_instance_field(&args[0], &view_field("I", field), DexValue::Int(id));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_next_focus_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.args().and_then(|a| a.first()) else {
        return Ok(Some(DexExecutionResult::Int(-1)));
    };
    let value = next_focus_field_name(call.method().name.as_str())
        .and_then(|field| {
            call.vm()
                .read_stored_instance_field(receiver, &view_field("I", field))
        })
        .and_then(|v| match v {
            DexValue::Int(id) => Some(id),
            _ => None,
        })
        .unwrap_or(-1);
    Ok(Some(DexExecutionResult::Int(value)))
}

fn request_rectangle_on_screen_immediate(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
        || !matches!(args[2], DexValue::Int(_))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn request_rectangle_on_screen(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn save_attribute_data_for_styleable(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 7
        || !call.value_is_object_like(&args[0])
        || !matches!(args[5], DexValue::Int(_))
        || !matches!(args[6], DexValue::Int(_))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_id(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn generate_view_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    const LAST_GENERATED_ID: u64 = 0x00FF_FFFF;
    let id = call.vm().alloc_object_id() % LAST_GENERATED_ID + 1;
    Ok(i32::try_from(id).ok().map(DexExecutionResult::Int))
}

fn get_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_id(invocation)
        .map(DexExecutionResult::Int))
}

fn get_unique_drawing_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_unique_drawing_id(invocation)
        .map(|v| DexExecutionResult::Value(DexValue::Long(v))))
}

fn get_drawing_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_view_drawing_time(invocation)
        .map(|v| DexExecutionResult::Value(DexValue::Long(v))))
}

fn find_view_by_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .view_find_view_by_id(invocation)
        .map(DexExecutionResult::Value))
}

fn on_touch_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }
    let handled = crate::input_dispatcher::builtin_view_on_touch_event(
        call.vm(),
        &args[0],
        &args[1],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Int(handled)))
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

// cite: frameworks-base View.java#setOnCreateContextMenuListener
fn set_on_create_context_menu_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_view_listener_field(
            invocation,
            "Landroid/view/View;",
            "Landroid/view/View$OnCreateContextMenuListener;",
            "onCreateContextMenuListener",
        )
        .map(|()| DexExecutionResult::Void))
}

fn set_on_long_click_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let view = args[0].clone();
    let listener = args[1].clone();
    let non_null = call.value_is_object_like(&listener);
    call.vm().write_stored_instance_field(
        &view,
        &view_field(
            "Landroid/view/View$OnLongClickListener;",
            "onLongClickListener",
        ),
        listener,
    );
    if non_null {
        call.vm().write_stored_instance_field(
            &view,
            &view_field("Z", "longClickable"),
            DexValue::Int(1),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_on_hover_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    call.vm().write_stored_instance_field(
        &args[0],
        &view_field("Landroid/view/View$OnHoverListener;", "onHoverListener"),
        args[1].clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn set_on_generic_motion_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    call.vm().write_stored_instance_field(
        &args[0],
        &view_field(
            "Landroid/view/View$OnGenericMotionListener;",
            "onGenericMotionListener",
        ),
        args[1].clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn set_pointer_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    call.vm().write_stored_instance_field(
        &args[0],
        &view_field("Landroid/view/PointerIcon;", "mPointerIcon"),
        args[1].clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn get_pointer_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let Some(receiver) = args.first() else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let icon = call
        .vm()
        .read_stored_instance_field(
            receiver,
            &view_field("Landroid/view/PointerIcon;", "mPointerIcon"),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(icon)))
}

fn pointer_icon_get_system_icon(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let DexValue::Int(icon_type) = args[1] else {
        return Ok(None);
    };
    let icon = call
        .vm()
        .allocate_object("Landroid/view/PointerIcon;".to_owned());
    call.vm().write_stored_instance_field(
        &icon,
        &DexFieldId {
            class_descriptor: "Landroid/view/PointerIcon;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "mType".to_owned(),
        },
        DexValue::Int(icon_type),
    );
    Ok(Some(DexExecutionResult::Value(icon)))
}

fn run_long_press_check(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([check]) = call.args() else {
        return Ok(None);
    };
    crate::input_dispatcher::run_long_press_check(call.vm(), check, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

fn perform_long_click(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(receiver) = args.first() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let handled =
        crate::input_dispatcher::perform_view_long_click(call.vm(), receiver, call.depth())?;
    Ok(Some(DexExecutionResult::Int(handled)))
}

fn set_pressed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(v) = args[1] else {
        return Ok(None);
    };
    call.vm().write_stored_instance_field(
        &args[0],
        &view_field("Z", "pressed"),
        DexValue::Int(i32::from(v != 0)),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn is_pressed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(receiver) = args.first() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let pressed = matches!(
        call.vm()
            .read_stored_instance_field(receiver, &view_field("Z", "pressed")),
        Some(DexValue::Int(v)) if v != 0
    );
    Ok(Some(DexExecutionResult::Int(i32::from(pressed))))
}

fn get_scroll_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(receiver) = args.first() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let key = map_identity_key(receiver);
    let x = call
        .vm()
        .framework()
        .input
        .borrow()
        .view_scroll_offsets
        .get(&key)
        .map(|(x, _)| *x)
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(x)))
}

fn get_scroll_y(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let Some(receiver) = args.first() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let key = map_identity_key(receiver);
    let y = call
        .vm()
        .framework()
        .input
        .borrow()
        .view_scroll_offsets
        .get(&key)
        .map(|(_, y)| *y)
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(y)))
}

fn set_scroll_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(x) = args[1] else {
        return Ok(None);
    };
    let key = map_identity_key(&args[0]);
    let mut input = call.vm().framework().input.borrow_mut();
    let entry = input.view_scroll_offsets.entry(key).or_insert((0, 0));
    entry.0 = x;
    Ok(Some(DexExecutionResult::Void))
}

fn set_scroll_y(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(y) = args[1] else {
        return Ok(None);
    };
    let key = map_identity_key(&args[0]);
    let mut input = call.vm().framework().input.borrow_mut();
    let entry = input.view_scroll_offsets.entry(key).or_insert((0, 0));
    entry.1 = y;
    Ok(Some(DexExecutionResult::Void))
}

fn scroll_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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
        .insert(key, (*x, *y));
    Ok(Some(DexExecutionResult::Void))
}

fn scroll_by(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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
    entry.0 = entry.0.saturating_add(*dx);
    entry.1 = entry.1.saturating_add(*dy);
    Ok(Some(DexExecutionResult::Void))
}

fn can_scroll_vertically(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let DexValue::Int(direction) = args[1] else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let key = map_identity_key(&args[0]);
    let y = call
        .vm()
        .framework()
        .input
        .borrow()
        .view_scroll_offsets
        .get(&key)
        .map(|(_, y)| *y)
        .unwrap_or(0);
    let can = if direction < 0 { y > 0 } else { false };
    Ok(Some(DexExecutionResult::Int(i32::from(can))))
}

fn can_scroll_horizontally(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let DexValue::Int(direction) = args[1] else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let key = map_identity_key(&args[0]);
    let x = call
        .vm()
        .framework()
        .input
        .borrow()
        .view_scroll_offsets
        .get(&key)
        .map(|(x, _)| *x)
        .unwrap_or(0);
    let can = if direction < 0 { x > 0 } else { false };
    Ok(Some(DexExecutionResult::Int(i32::from(can))))
}

fn measure_spec_make(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let (DexValue::Int(size), DexValue::Int(mode)) = (&args[0], &args[1]) else {
        return Ok(None);
    };
    const MODE_MASK: i32 = 0x3 << 30;
    Ok(Some(DexExecutionResult::Int(
        (size & !MODE_MASK) | (mode & MODE_MASK),
    )))
}

fn measure_spec_part(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    let DexValue::Int(spec) = args[0] else {
        return Ok(None);
    };
    const MODE_MASK: i32 = 0x3 << 30;
    let value = match call.method().name.as_str() {
        "getMode" => spec & MODE_MASK,
        "getSize" => spec & !MODE_MASK,
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Int(value)))
}
