use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

// cite: frameworks-base ViewTreeObserver.java#ViewTreeObserver, OnGlobalLayoutListener, OnScrollChangedListener, OnPreDrawListener, OnDrawListener, OnWindowFocusChangeListener, OnTouchModeChangeListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewTreeObserver;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ViewTreeObserver.java#isAlive
            MethodSpec {
                name: "isAlive",
                proto: "()Z",
                handler: is_alive,
            },
            // cite: frameworks-base ViewTreeObserver.java#addOnGlobalLayoutListener
            MethodSpec {
                name: "addOnGlobalLayoutListener",
                proto: "(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V",
                handler: add_on_global_layout_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeOnGlobalLayoutListener
            MethodSpec {
                name: "removeOnGlobalLayoutListener",
                proto: "(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V",
                handler: remove_on_global_layout_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeGlobalOnLayoutListener
            MethodSpec {
                name: "removeGlobalOnLayoutListener",
                proto: "(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V",
                handler: remove_on_global_layout_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#addOnScrollChangedListener
            MethodSpec {
                name: "addOnScrollChangedListener",
                proto: "(Landroid/view/ViewTreeObserver$OnScrollChangedListener;)V",
                handler: add_on_scroll_changed_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeOnScrollChangedListener
            MethodSpec {
                name: "removeOnScrollChangedListener",
                proto: "(Landroid/view/ViewTreeObserver$OnScrollChangedListener;)V",
                handler: remove_on_scroll_changed_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#dispatchOnScrollChanged
            MethodSpec {
                name: "dispatchOnScrollChanged",
                proto: "()V",
                handler: dispatch_on_scroll_changed,
            },
            // cite: frameworks-base ViewTreeObserver.java#addOnPreDrawListener
            MethodSpec {
                name: "addOnPreDrawListener",
                proto: "(Landroid/view/ViewTreeObserver$OnPreDrawListener;)V",
                handler: add_on_pre_draw_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeOnPreDrawListener
            MethodSpec {
                name: "removeOnPreDrawListener",
                proto: "(Landroid/view/ViewTreeObserver$OnPreDrawListener;)V",
                handler: remove_on_pre_draw_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#addOnDrawListener
            MethodSpec {
                name: "addOnDrawListener",
                proto: "(Landroid/view/ViewTreeObserver$OnDrawListener;)V",
                handler: add_on_draw_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeOnDrawListener
            MethodSpec {
                name: "removeOnDrawListener",
                proto: "(Landroid/view/ViewTreeObserver$OnDrawListener;)V",
                handler: remove_on_draw_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#addOnWindowFocusChangeListener
            MethodSpec {
                name: "addOnWindowFocusChangeListener",
                proto: "(Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;)V",
                handler: add_on_window_focus_change_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeOnWindowFocusChangeListener
            MethodSpec {
                name: "removeOnWindowFocusChangeListener",
                proto: "(Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;)V",
                handler: remove_on_window_focus_change_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#addOnTouchModeChangeListener
            MethodSpec {
                name: "addOnTouchModeChangeListener",
                proto: "(Landroid/view/ViewTreeObserver$OnTouchModeChangeListener;)V",
                handler: add_on_touch_mode_change_listener,
            },
            // cite: frameworks-base ViewTreeObserver.java#removeOnTouchModeChangeListener
            MethodSpec {
                name: "removeOnTouchModeChangeListener",
                proto: "(Landroid/view/ViewTreeObserver$OnTouchModeChangeListener;)V",
                handler: remove_on_touch_mode_change_listener,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;",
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
        descriptor: "Landroid/view/ViewTreeObserver$OnScrollChangedListener;",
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
        descriptor: "Landroid/view/ViewTreeObserver$OnPreDrawListener;",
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
        descriptor: "Landroid/view/ViewTreeObserver$OnDrawListener;",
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
        descriptor: "Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;",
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
        descriptor: "Landroid/view/ViewTreeObserver$OnTouchModeChangeListener;",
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

fn is_alive(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn add_on_global_layout_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_tree_observer_global_layout_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_global_layout_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_tree_observer_global_layout_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn add_on_scroll_changed_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_tree_observer_scroll_changed_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_scroll_changed_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_tree_observer_scroll_changed_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn dispatch_on_scroll_changed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(observer) = call.arg(0) else {
        return Ok(None);
    };
    let listeners = call
        .view()
        .view_tree_scroll_changed_listeners
        .get(&call.value_identity_key(observer))
        .cloned()
        .unwrap_or_default();
    for listener in listeners {
        call.vm().dispatch_optional_object_void_method(
            &listener,
            "onScrollChanged",
            crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
            Vec::new(),
            call.depth(),
        )?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn add_on_pre_draw_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_tree_observer_pre_draw_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_pre_draw_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_tree_observer_pre_draw_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn add_on_draw_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_tree_observer_draw_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_draw_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_tree_observer_draw_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn add_on_window_focus_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_tree_observer_window_focus_change_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_window_focus_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_tree_observer_window_focus_change_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn add_on_touch_mode_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .add_view_tree_observer_touch_mode_change_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_on_touch_mode_change_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_view_tree_observer_touch_mode_change_listener(invocation)
        .map(|()| DexExecutionResult::Void))
}
