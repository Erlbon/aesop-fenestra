use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: androidx Lifecycle.kt#Lifecycle, Event, State
// cite: androidx LifecycleOwner.kt#LifecycleOwner
// cite: androidx LifecycleRegistry.kt#LifecycleRegistry
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/LifecycleOwner;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx LifecycleOwner.kt#lifecycle
            MethodSpec {
                name: "getLifecycle",
                proto: "()Landroidx/lifecycle/Lifecycle;",
                handler: owner_get_lifecycle,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/Lifecycle;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx Lifecycle.kt#currentState
            MethodSpec {
                name: "getCurrentState",
                proto: "()Landroidx/lifecycle/Lifecycle$State;",
                handler: get_current_state,
            },
            // cite: androidx Lifecycle.kt#addObserver
            MethodSpec {
                name: "addObserver",
                proto: "(Landroidx/lifecycle/LifecycleObserver;)V",
                handler: add_observer,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/Lifecycle$State;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["DESTROYED", "INITIALIZED", "CREATED", "STARTED", "RESUMED"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/Lifecycle$Event;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "ON_CREATE",
            "ON_START",
            "ON_RESUME",
            "ON_PAUSE",
            "ON_STOP",
            "ON_DESTROY",
            "ON_ANY",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx Lifecycle.kt#targetState
            MethodSpec {
                name: "getTargetState",
                proto: "()Landroidx/lifecycle/Lifecycle$State;",
                handler: event_target_state,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/LifecycleRegistry;",
        superclass: Some("Landroidx/lifecycle/Lifecycle;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx LifecycleRegistry.kt#handleLifecycleEvent
            MethodSpec {
                name: "handleLifecycleEvent",
                proto: "(Landroidx/lifecycle/Lifecycle$Event;)V",
                handler: registry_handle_lifecycle_event,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/LifecycleOwnerKt;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx LifecycleOwner.kt#lifecycleScope
            MethodSpec {
                name: "getLifecycleScope",
                proto: "(Landroidx/lifecycle/LifecycleOwner;)Landroidx/lifecycle/LifecycleCoroutineScope;",
                handler: get_coroutine_scope,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroidx/lifecycle/LifecycleKt;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: androidx Lifecycle.kt#coroutineScope
            MethodSpec {
                name: "getCoroutineScope",
                proto: "(Landroidx/lifecycle/Lifecycle;)Landroidx/lifecycle/LifecycleCoroutineScope;",
                handler: get_coroutine_scope,
            },
        ],
    },
];

fn add_observer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if call
        .arg(0)
        .is_some_and(|receiver| matches!(receiver, DexValue::Object(_)))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn owner_get_lifecycle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if call
        .arg(0)
        .is_some_and(|receiver| matches!(receiver, DexValue::Object(_)))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(call.method().display_signature()),
    ))))
}

fn get_current_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if call
        .arg(0)
        .is_some_and(|receiver| matches!(receiver, DexValue::Object(_)))
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroidx/lifecycle/Lifecycle$State;.INITIALIZED"),
    ))))
}

fn event_target_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(DexValue::Reference(event)) = args.first() else {
        return Ok(None);
    };
    let state = match event.as_ref() {
        "Landroidx/lifecycle/Lifecycle$Event;.ON_CREATE"
        | "Landroidx/lifecycle/Lifecycle$Event;.ON_STOP" => {
            "Landroidx/lifecycle/Lifecycle$State;.CREATED"
        }
        "Landroidx/lifecycle/Lifecycle$Event;.ON_START"
        | "Landroidx/lifecycle/Lifecycle$Event;.ON_PAUSE" => {
            "Landroidx/lifecycle/Lifecycle$State;.STARTED"
        }
        "Landroidx/lifecycle/Lifecycle$Event;.ON_RESUME" => {
            "Landroidx/lifecycle/Lifecycle$State;.RESUMED"
        }
        "Landroidx/lifecycle/Lifecycle$Event;.ON_DESTROY" => {
            "Landroidx/lifecycle/Lifecycle$State;.DESTROYED"
        }
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(state),
    ))))
}

fn registry_handle_lifecycle_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if call.vm().has_dex_method_code(call.method()) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_coroutine_scope(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if call.vm().has_dex_method_code(call.method()) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroidx/lifecycle/LifecycleCoroutineScope;.bootstrap"),
    ))))
}

// cite: androidx ViewTreeLifecycleOwner.android.kt#findViewTreeLifecycleOwner
// cite: androidx ViewTreeViewModelStoreOwner.android.kt#findViewTreeViewModelStoreOwner
// cite: androidx ViewTreeSavedStateRegistryOwner.android.kt#findViewTreeSavedStateRegistryOwner
pub(crate) fn androidx_view_tree_owner_tag_value(
    type_name: &str,
    key_name: &str,
) -> Option<DexValue> {
    if type_name != "id" {
        return None;
    }

    let descriptor = match key_name {
        "view_tree_lifecycle_owner" => "Landroidx/lifecycle/LifecycleOwner;",
        "view_tree_navigation_event_dispatcher_owner" => {
            "Landroidx/navigationevent/NavigationEventDispatcherOwner;"
        }
        "view_tree_on_back_pressed_dispatcher_owner" => {
            "Landroidx/activity/OnBackPressedDispatcherOwner;"
        }
        "view_tree_saved_state_registry_owner" => "Landroidx/savedstate/SavedStateRegistryOwner;",
        "view_tree_view_model_store_owner" => "Landroidx/lifecycle/ViewModelStoreOwner;",
        _ => return None,
    };

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "{descriptor}.bootstrap"
    ))))
}
