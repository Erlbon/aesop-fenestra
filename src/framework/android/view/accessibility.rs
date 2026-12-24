use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base AccessibilityManager.java#AccessibilityManager
// cite: frameworks-base AccessibilityNodeProvider.java#AccessibilityNodeProvider
// cite: frameworks-base AccessibilityEventSource.java#AccessibilityEventSource
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/accessibility/AccessibilityManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AccessibilityManager.java#isEnabled, isTouchExplorationEnabled
            MethodSpec {
                name: "isEnabled",
                proto: "()Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "isTouchExplorationEnabled",
                proto: "()Z",
                handler: return_zero,
            },
            // cite: frameworks-base AccessibilityManager.java#getEnabledAccessibilityServiceList
            MethodSpec {
                name: "getEnabledAccessibilityServiceList",
                proto: "(I)Ljava/util/List;",
                handler: get_enabled_accessibility_service_list,
            },
            // cite: frameworks-base AccessibilityManager.java#getRecommendedTimeoutMillis
            MethodSpec {
                name: "getRecommendedTimeoutMillis",
                proto: "(II)I",
                handler: get_recommended_timeout_millis,
            },
            // cite: frameworks-base AccessibilityManager.java#addAccessibilityStateChangeListener, removeAccessibilityStateChangeListener
            MethodSpec {
                name: "addAccessibilityStateChangeListener",
                proto: "(Landroid/view/accessibility/AccessibilityManager$AccessibilityStateChangeListener;)Z",
                handler: add_state_change_listener,
            },
            MethodSpec {
                name: "removeAccessibilityStateChangeListener",
                proto: "(Landroid/view/accessibility/AccessibilityManager$AccessibilityStateChangeListener;)Z",
                handler: remove_state_change_listener,
            },
            // cite: frameworks-base AccessibilityManager.java#addTouchExplorationStateChangeListener, removeTouchExplorationStateChangeListener
            MethodSpec {
                name: "addTouchExplorationStateChangeListener",
                proto: "(Landroid/view/accessibility/AccessibilityManager$TouchExplorationStateChangeListener;)Z",
                handler: add_touch_exploration_listener,
            },
            MethodSpec {
                name: "removeTouchExplorationStateChangeListener",
                proto: "(Landroid/view/accessibility/AccessibilityManager$TouchExplorationStateChangeListener;)Z",
                handler: remove_touch_exploration_listener,
            },
        ],
    },
    // cite: frameworks-base CaptioningManager.java#CaptioningManager
    FrameworkClassSpec {
        descriptor: "Landroid/view/accessibility/CaptioningManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base CaptioningManager.java#isEnabled, DEFAULT_ENABLED
            MethodSpec {
                name: "isEnabled",
                proto: "()Z",
                handler: return_zero,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/accessibility/AccessibilityNodeProvider;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AccessibilityNodeProvider.java#AccessibilityNodeProvider
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/accessibility/AccessibilityEventSource;",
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

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn get_enabled_accessibility_service_list(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !matches!(args[1], DexValue::Int(_))
    {
        return Ok(None);
    }
    let list = DexValue::Reference(std::rc::Rc::from("Ljava/util/List;:collections:emptyList"));
    call.collections_mut()
        .list_entries
        .entry(call.value_identity_key(&list))
        .or_default();
    Ok(Some(DexExecutionResult::Value(list)))
}

fn get_recommended_timeout_millis(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(original_timeout)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(*original_timeout)))
}

fn add_state_change_listener(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2
        || !call.value_is_object_like(&args[0])
        || !call.value_is_object_like(&args[1])
    {
        return Ok(None);
    }

    let manager_key = call.value_identity_key(&args[0]);
    let listener = args[1].clone();
    let listener_key = call.value_identity_key(&listener);
    let mut view = call.view_mut();
    let listeners = view
        .accessibility_state_change_listeners
        .entry(manager_key)
        .or_default();

    if !listeners
        .iter()
        .any(|registered| call.value_identity_key(registered) == listener_key)
    {
        listeners.push(listener);
    }

    Ok(Some(DexExecutionResult::Int(1)))
}

fn remove_state_change_listener(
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

    let manager_key = call.value_identity_key(&args[0]);
    let listener_key = call.value_identity_key(&args[1]);
    let mut view = call.view_mut();
    let Some(listeners) = view
        .accessibility_state_change_listeners
        .get_mut(&manager_key)
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };

    let previous_len = listeners.len();
    listeners.retain(|listener| call.value_identity_key(listener) != listener_key);
    let removed = listeners.len() != previous_len;
    if listeners.is_empty() {
        view.accessibility_state_change_listeners
            .remove(&manager_key);
    }

    Ok(Some(DexExecutionResult::Int(i32::from(removed))))
}

fn add_touch_exploration_listener(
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

    let manager_key = call.value_identity_key(&args[0]);
    let listener = args[1].clone();
    let listener_key = call.value_identity_key(&listener);
    let mut view = call.view_mut();
    let listeners = view
        .accessibility_touch_exploration_state_change_listeners
        .entry(manager_key)
        .or_default();

    if !listeners
        .iter()
        .any(|registered| call.value_identity_key(registered) == listener_key)
    {
        listeners.push(listener);
    }

    Ok(Some(DexExecutionResult::Int(1)))
}

fn remove_touch_exploration_listener(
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

    let manager_key = call.value_identity_key(&args[0]);
    let listener_key = call.value_identity_key(&args[1]);
    let mut view = call.view_mut();
    let Some(listeners) = view
        .accessibility_touch_exploration_state_change_listeners
        .get_mut(&manager_key)
    else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };

    let previous_len = listeners.len();
    listeners.retain(|listener| call.value_identity_key(listener) != listener_key);
    let removed = listeners.len() != previous_len;
    if listeners.is_empty() {
        view.accessibility_touch_exploration_state_change_listeners
            .remove(&manager_key);
    }

    Ok(Some(DexExecutionResult::Int(i32::from(removed))))
}
