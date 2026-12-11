use super::super::*;
use super::helpers::*;

#[test]
fn builtin_lifecycle_event_get_target_state_maps_on_create_to_created() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroidx/lifecycle/Lifecycle$Event;".to_owned(),
        name: "getTargetState".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroidx/lifecycle/Lifecycle$State;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0],
        arguments: smallvec::smallvec![DexValue::Reference(std::rc::Rc::from(
            "Landroidx/lifecycle/Lifecycle$Event;.ON_CREATE",
        ))],
    };

    assert_eq!(
        program.invoke_builtin_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroidx/lifecycle/Lifecycle$State;.CREATED")
        )))
    );
}

#[test]
fn builtin_obfuscated_lifecycle_event_target_state_maps_reached_events() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroidx/lifecycle/k;".to_owned(),
        name: "a".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroidx/lifecycle/l;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_create = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Landroidx/lifecycle/k;.ON_CREATE",
    ))]);
    let on_destroy = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Landroidx/lifecycle/k;.ON_DESTROY",
    ))]);

    assert_eq!(
        program.invoke_builtin_method(&method, Some(&on_create)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroidx/lifecycle/l;.c:Landroidx/lifecycle/l;")
        )))
    );
    assert_eq!(
        program.invoke_builtin_method(&method, Some(&on_destroy)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroidx/lifecycle/l;.a:Landroidx/lifecycle/l;")
        )))
    );
}

#[test]
fn builtin_lifecycle_registry_handle_event_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroidx/lifecycle/LifecycleRegistry;".to_owned(),
        name: "handleLifecycleEvent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroidx/lifecycle/Lifecycle$Event;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_builtin_method(&method, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_lifecycle_add_observer_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroidx/lifecycle/Lifecycle;".to_owned(),
        name: "addObserver".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroidx/lifecycle/LifecycleObserver;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_builtin_method(&method, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_lifecycle_scope_helpers_return_bootstrap_scope() {
    let program = DexProgram::new(Vec::new());
    let owner_scope = DexMethodId {
        class_descriptor: "Landroidx/lifecycle/LifecycleOwnerKt;".to_owned(),
        name: "getLifecycleScope".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroidx/lifecycle/LifecycleCoroutineScope;".to_owned(),
            parameters: vec!["Landroidx/lifecycle/LifecycleOwner;".to_owned()],
        },
    };
    let lifecycle_scope = DexMethodId {
        class_descriptor: "Landroidx/lifecycle/LifecycleKt;".to_owned(),
        name: "getCoroutineScope".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroidx/lifecycle/LifecycleCoroutineScope;".to_owned(),
            parameters: vec!["Landroidx/lifecycle/Lifecycle;".to_owned()],
        },
    };
    let expected = Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from("Landroidx/lifecycle/LifecycleCoroutineScope;.bootstrap"),
    )));

    assert_eq!(program.invoke_builtin_method(&owner_scope, None), expected);
    assert_eq!(
        program.invoke_builtin_method(&lifecycle_scope, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroidx/lifecycle/LifecycleCoroutineScope;.bootstrap")
        )))
    );
}
