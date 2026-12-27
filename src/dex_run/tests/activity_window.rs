use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

#[test]
fn builtin_application_constructor_and_on_create_return_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/app/Application;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_create = DexMethodId {
        class_descriptor: "Landroid/app/Application;".to_owned(),
        name: "onCreate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&on_create, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_activity_base_lifecycle_methods_return_void() {
    let program = DexProgram::new(Vec::new());
    let on_create = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "onCreate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/os/Bundle;".to_owned()],
        },
    };
    let on_start = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "onStart".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_resume = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "onResume".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&on_create, Some(&test_invocation(vec![DexValue::Null]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&on_start, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&on_resume, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_activity_lifecycle_callback_registration_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "registerActivityLifecycleCallbacks".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/app/Application$ActivityLifecycleCallbacks;".to_owned()],
        },
    };
    let activity = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:test"));
    let callback = DexValue::Reference(std::rc::Rc::from(
        "Landroid/app/Application$ActivityLifecycleCallbacks;:test",
    ));

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![activity.clone(), callback.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .app
            .borrow()
            .activity_lifecycle_callbacks
            .get(&map_identity_key(&activity))
            .cloned(),
        Some(vec![callback])
    );
}

#[test]
fn builtin_activity_get_fragment_manager_returns_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getFragmentManager".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/app/FragmentManager;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/app/FragmentManager;")
        )))
    );
}

#[test]
fn builtin_activity_get_window_returns_activity_scoped_window() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getWindow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Window;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from(
            "Lcom/darkempire78/opencalculator/activities/MainActivity;",
        ),
    });

    let result = program.invoke_method(&method, Some(&test_invocation(vec![activity])));
    let Some(DexExecutionResult::Value(DexValue::Reference(window))) = result else {
        panic!("Activity.getWindow should return a window reference");
    };
    assert!(window.starts_with("Landroid/view/Window;:activity:"));
}

#[test]
fn builtin_activity_get_layout_inflater_returns_bootstrap_inflater() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getLayoutInflater".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/LayoutInflater;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")
        )))
    );
}

// cite: frameworks-base Activity.java#getIntent, setIntent
#[test]
fn builtin_activity_get_intent_allocates_per_activity_and_honors_set_intent_null() {
    let program = DexProgram::new(Vec::new());
    let activity_a = program.allocate_object("Landroid/app/Activity;".to_owned());
    let activity_b = program.allocate_object("Landroid/app/Activity;".to_owned());
    let get_intent = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getIntent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/Intent;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_intent = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "setIntent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Intent;".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(intent_a)) = program.invoke_method(
        &get_intent,
        Some(&test_invocation(vec![activity_a.clone()])),
    ) else {
        panic!("getIntent should return Intent object");
    };
    let Some(DexExecutionResult::Value(intent_b)) =
        program.invoke_method(&get_intent, Some(&test_invocation(vec![activity_b])))
    else {
        panic!("getIntent should return Intent object");
    };
    assert_ne!(intent_a, intent_b);
    assert_eq!(
        program.invoke_method(
            &set_intent,
            Some(&test_invocation(vec![activity_a.clone(), DexValue::Null])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_intent, Some(&test_invocation(vec![activity_a])),),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_activity_get_application_returns_bootstrap_application() {
    let program = DexProgram::new(Vec::new());
    let get_application = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getApplication".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/app/Application;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_component_name = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getComponentName".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/ComponentName;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_on_back_invoked_dispatcher = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getOnBackInvokedDispatcher".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/window/OnBackInvokedDispatcher;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&get_application, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/app/Application;.bootstrap")
        )))
    );
    assert_eq!(
        program.invoke_method(&get_component_name, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/content/ComponentName;.bootstrap")
        )))
    );
    assert_eq!(
        program.invoke_method(&get_on_back_invoked_dispatcher, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/window/OnBackInvokedDispatcher;.bootstrap")
        )))
    );
}

#[test]
fn builtin_activity_get_application_uses_manifest_application_class() {
    let program = DexProgram::with_application_class_descriptor(
        Vec::new(),
        Some("Lcom/example/App;".to_owned()),
    );
    let get_application = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getApplication".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/app/Application;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_class = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "getClass".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Class;".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(application)) =
        program.invoke_method(&get_application, None)
    else {
        panic!("getApplication should return an application reference");
    };

    assert_eq!(
        application,
        DexValue::Reference(std::rc::Rc::from("Lcom/example/App;.bootstrap"))
    );
    assert_eq!(
        program.invoke_method(&get_class, Some(&test_invocation(vec![application]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/Class;:Lcom/example/App;")
        )))
    );
}

#[test]
fn builtin_activity_get_resources_returns_bootstrap_resources() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getResources".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/res/Resources;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/content/res/Resources;.bootstrap")
        )))
    );
}

#[test]
fn builtin_activity_get_title_resolves_label_not_package_name() {
    let program =
        DexProgram::with_package_name(Vec::new(), Some("com.example.calculator".to_owned()));
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getTitle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(String::new())
        )))
    );
}

#[test]
fn builtin_activity_get_last_non_configuration_instance_returns_null() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getLastNonConfigurationInstance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_activity_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Void)
    );
}

// cite: frameworks-base Dialog.java#mContext
// cite: frameworks-base ContextWrapper.java#mBase
// cite: frameworks-base AlertController.java#mTitle, mButtonPositiveText
#[test]
fn builtin_dialog_constructor_stores_context_and_theme() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned(), "I".to_owned()],
        },
    };
    let get_context = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "getContext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/Context;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_window = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "getWindow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Window;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_cancelable = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setCancelable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_canceled_on_touch_outside = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setCanceledOnTouchOutside".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_on_cancel_listener = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setOnCancelListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/DialogInterface$OnCancelListener;".to_owned()],
        },
    };
    let set_on_dismiss_listener = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setOnDismissListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/DialogInterface$OnDismissListener;".to_owned()],
        },
    };
    let show = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "show".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_showing = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "isShowing".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let dialog = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("La/n;"),
    });
    let context = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Landroid/view/ContextThemeWrapper;"),
    });
    let activity = DexValue::Object(DexObjectRef {
        id: 4,
        class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
    });
    let invocation = test_invocation(vec![
        dialog.clone(),
        context.clone(),
        DexValue::Int(16973835),
    ]);
    let context_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mContext".to_owned(),
    };
    let theme_resource_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mThemeResource".to_owned(),
    };
    let cancelable_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "cancelable".to_owned(),
    };
    let canceled_on_touch_outside_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "canceledOnTouchOutside".to_owned(),
    };
    let cancel_listener_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/content/DialogInterface$OnCancelListener;".to_owned(),
        name: "onCancelListener".to_owned(),
    };
    let dismiss_listener_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/content/DialogInterface$OnDismissListener;".to_owned(),
        name: "onDismissListener".to_owned(),
    };
    let showing_field = DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "showing".to_owned(),
    };
    let controller_field = DexFieldId {
        class_descriptor: "Lg/j;".to_owned(),
        type_descriptor: "Lg/i;".to_owned(),
        name: "f".to_owned(),
    };
    let controller_title_field = DexFieldId {
        class_descriptor: "Lg/i;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "d".to_owned(),
    };
    let controller_button_field = DexFieldId {
        class_descriptor: "Lg/i;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: "g".to_owned(),
    };
    let controller_view_field = DexFieldId {
        class_descriptor: "Lg/i;".to_owned(),
        type_descriptor: "Landroid/view/View;".to_owned(),
        name: "o".to_owned(),
    };
    let context_base_field = DexFieldId {
        class_descriptor: "Landroid/content/ContextWrapper;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mBase".to_owned(),
    };
    let activity_history_field = DexFieldId {
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "historyId".to_owned(),
    };
    let cancel_listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/DialogInterface$OnCancelListener;:test",
    ));
    let dismiss_listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/DialogInterface$OnDismissListener;:test",
    ));
    let controller = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Lg/i;"),
    });
    let dialog_content = DexValue::Reference(std::rc::Rc::from(
        "Landroidx/constraintlayout/widget/ConstraintLayout;:layout/2131492910",
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    // cite: frameworks-base Dialog.java#Dialog
    let Some(dialog_context) = program.read_stored_instance_field(&dialog, &context_field) else {
        panic!("Dialog should store wrapped context");
    };
    assert_eq!(
        program.read_stored_instance_field(&dialog_context, &context_base_field),
        Some(context.clone())
    );
    assert_eq!(
        program.read_stored_instance_field(&dialog, &theme_resource_field),
        Some(DexValue::Int(16973835))
    );
    assert_eq!(
        program.invoke_method(&get_context, Some(&test_invocation(vec![dialog.clone()]))),
        Some(DexExecutionResult::Value(dialog_context))
    );
    let window_result =
        program.invoke_method(&get_window, Some(&test_invocation(vec![dialog.clone()])));
    let Some(DexExecutionResult::Value(DexValue::Reference(window))) = window_result else {
        panic!("Dialog.getWindow should return a window reference");
    };
    assert!(window.starts_with("Landroid/view/Window;:dialog:"));
    assert_eq!(
        program.invoke_method(
            &set_cancelable,
            Some(&test_invocation(vec![dialog.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&dialog, &cancelable_field),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_canceled_on_touch_outside,
            Some(&test_invocation(vec![dialog.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&dialog, &canceled_on_touch_outside_field),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_on_cancel_listener,
            Some(&test_invocation(vec![
                dialog.clone(),
                cancel_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&dialog, &cancel_listener_field),
        Some(cancel_listener)
    );
    assert_eq!(
        program.invoke_method(
            &set_on_dismiss_listener,
            Some(&test_invocation(vec![
                dialog.clone(),
                dismiss_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&dialog, &dismiss_listener_field),
        Some(dismiss_listener)
    );
    assert_eq!(
        program.invoke_method(&is_showing, Some(&test_invocation(vec![dialog.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert!(program.write_stored_instance_field(&dialog, &controller_field, controller.clone()));
    assert!(program.write_stored_instance_field(
        &controller,
        &controller_title_field,
        DexValue::String(std::rc::Rc::from("Support Us"))
    ));
    assert!(program.write_stored_instance_field(
        &controller,
        &controller_button_field,
        DexValue::String(std::rc::Rc::from("Close"))
    ));
    assert!(program.write_stored_instance_field(
        &controller,
        &controller_view_field,
        dialog_content
    ));
    assert!(program.write_stored_instance_field(&context, &context_base_field, activity.clone()));
    assert!(program.write_stored_instance_field(
        &activity,
        &activity_history_field,
        DexValue::String(std::rc::Rc::from("09b8f2c5-727e-4eab-b439-d2110e320527"))
    ));
    assert_eq!(
        program.invoke_method(&show, Some(&test_invocation(vec![dialog.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&dialog, &showing_field),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_showing, Some(&test_invocation(vec![dialog.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.fw().dialog_overlays(),
        vec![DexDialogOverlay {
            title: Some("Support Us".to_owned()),
            message: None,
            content_layouts: vec![2131492910],
            items: Vec::new(),
            buttons: vec![DexDialogButton {
                text: "Close".to_owned(),
                enabled: true,
            }],
            view_fields: None,
        }]
    );
    assert_eq!(program.fw().dialog_content_layouts(), vec![2131492910]);
    assert_eq!(
        program
            .fw()
            .click_dialog_button(0, 0)
            .expect("dialog button click should dismiss the dialog"),
        1
    );
    assert!(program.fw().dialog_overlays().is_empty());
    assert_eq!(program.fw().dialog_content_layouts(), vec![2131492910]);
    assert_eq!(
        program.invoke_method(&is_showing, Some(&test_invocation(vec![dialog]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_activity_set_theme_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "setTheme".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from(
                "Lcom/darkempire78/opencalculator/activities/MainActivity;".to_owned(),
            ),
        }),
        DexValue::Int(2131952000),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_context_set_theme_returns_void() {
    // cite: frameworks-base Context.java#setTheme
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "setTheme".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from(
                "Lcom/darkempire78/opencalculator/activities/MainActivity;".to_owned(),
            ),
        }),
        DexValue::Int(2131952000),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
}

// cite: frameworks-base PhoneWindow.java#getDecorView, peekDecorView, installDecor, generateDecor
// cite: frameworks-base DecorView.java#DecorView
#[test]
fn frameworks_phone_window_decor_view_has_decor_view_runtime_type() {
    let program = DexProgram::new(Vec::new());
    let get_decor_view = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getDecorView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let peek_decor_view = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "peekDecorView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_callback = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Window$Callback;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_callback = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/Window$Callback;".to_owned()],
        },
    };
    let window = DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;:dialog:test"));
    let callback =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/Window$Callback;:delegate"));
    let decor = decor_view_reference();

    assert_eq!(
        program.invoke_method(&get_decor_view, None),
        Some(DexExecutionResult::Value(decor.clone()))
    );
    assert_eq!(
        program.invoke_method(&peek_decor_view, None),
        Some(DexExecutionResult::Value(decor.clone()))
    );
    assert!(program.value_matches_type(&decor, "Landroid/widget/FrameLayout;"));
    assert!(program.value_matches_type(&decor, "Landroid/view/ViewGroup;"));
    assert!(program.value_matches_type(&decor, "Landroid/view/View;"));
    assert_eq!(
        program.invoke_method(&get_callback, Some(&test_invocation(vec![window.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/Window$Callback;.bootstrap")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &set_callback,
            Some(&test_invocation(vec![window.clone(), callback.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_callback, Some(&test_invocation(vec![window]))),
        Some(DexExecutionResult::Value(callback))
    );
}

// cite: frameworks-base ActivityThread.java#handleResumeActivity
#[test]
fn activity_window_attributes_have_base_application_type_aosp_activity_thread() {
    let program = DexProgram::new(Vec::new());
    let window = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/Window;:activity:object:15",
    ));
    let get_attributes = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getAttributes".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(attributes)) =
        program.invoke_method(&get_attributes, Some(&test_invocation(vec![window])))
    else {
        panic!("getAttributes should return the window's layout params");
    };

    assert_eq!(
        crate::window_manager::read_layout_params_from_vm(program.fw(), &attributes).window_type,
        crate::window_manager::TYPE_BASE_APPLICATION
    );
}

#[test]
fn builtin_window_attributes_are_window_scoped_and_replaceable() {
    let program = DexProgram::new(Vec::new());
    let window = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/Window;:activity:object:15",
    ));
    let get_attributes = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getAttributes".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_attributes = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setAttributes".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/WindowManager$LayoutParams;".to_owned()],
        },
    };
    let replacement = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowManager$LayoutParams;:custom",
    ));

    assert_eq!(
        program.invoke_method(&get_attributes, Some(&test_invocation(vec![window.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/WindowManager$LayoutParams;:window:reference:Landroid/view/Window;:activity:object:15"
                .to_owned())
        )))
    );
    assert_eq!(
        program.invoke_method(
            &set_attributes,
            Some(&test_invocation(vec![window.clone(), replacement.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_attributes, Some(&test_invocation(vec![window]))),
        Some(DexExecutionResult::Value(replacement))
    );
}

#[test]
fn builtin_window_manager_layout_params_default_constructor_initializes_android_defaults() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_title = DexMethodId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        name: "setTitle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let get_title = DexMethodId {
        class_descriptor: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
        name: "getTitle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowManager$LayoutParams;:default",
    ));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![layout_params.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &layout_params,
            &view_group_layout_params_int_field("width")
        ),
        Some(DexValue::Int(-1))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &layout_params,
            &view_group_layout_params_int_field("height")
        ),
        Some(DexValue::Int(-1))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &layout_params,
            &window_manager_layout_params_int_field("type")
        ),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &layout_params,
            &window_manager_layout_params_int_field("format")
        ),
        Some(DexValue::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &get_title,
            Some(&test_invocation(vec![layout_params.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(String::new())
        )))
    );
    assert_eq!(
        program.invoke_method(
            &set_title,
            Some(&test_invocation(vec![
                layout_params.clone(),
                DexValue::String(std::rc::Rc::from("popup"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_title,
            Some(&test_invocation(vec![layout_params.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("popup")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &set_title,
            Some(&test_invocation(vec![
                layout_params.clone(),
                DexValue::Null
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_title, Some(&test_invocation(vec![layout_params]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(String::new())
        )))
    );
}

#[test]
fn builtin_window_callback_on_content_changed_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window$Callback;".to_owned(),
        name: "onContentChanged".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_window_callback_on_create_panel_view_returns_null() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window$Callback;".to_owned(),
        name: "onCreatePanelView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/view/Window$Callback;.bootstrap"
                )),
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_window_callback_on_create_panel_menu_returns_true() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window$Callback;".to_owned(),
        name: "onCreatePanelMenu".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZIL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/view/Menu;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/view/Window$Callback;.bootstrap"
                )),
                DexValue::Int(0),
                DexValue::Reference(std::rc::Rc::from("Landroid/view/Menu;:panel")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_window_callback_on_prepare_panel_returns_true() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window$Callback;".to_owned(),
        name: "onPreparePanel".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZILL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Landroid/view/View;".to_owned(),
                "Landroid/view/Menu;".to_owned(),
            ],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/view/Window$Callback;.bootstrap"
                )),
                DexValue::Int(0),
                DexValue::Null,
                DexValue::Reference(std::rc::Rc::from("Landroid/view/Menu;:panel")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base Activity.java#onMenuItemSelected, onNavigateUp
// cite: frameworks-base Window.java#FEATURE_OPTIONS_PANEL
#[test]
fn activity_on_menu_item_selected_routes_home_item_to_navigate_up() {
    let program = DexProgram::new(Vec::new());
    let activity = program.allocate_object("Landroid/app/Activity;".to_owned());
    let on_menu_item_selected = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "onMenuItemSelected".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZIL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/view/MenuItem;".to_owned()],
        },
    };
    let [home_item, other_item] = [16908332, 42].map(|item_id| {
        program
            .fw()
            .new_menu_item(&DexValue::Null, item_id, DexValue::Null)
    });

    let make_activity =
        |class_descriptor: &str, receiver: DexValue| crate::framework::state::RuntimeActivity {
            class_descriptor: class_descriptor.to_owned(),
            receiver,
            method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
            result: "Void".to_owned(),
            content_layout_start: 0,
            inflated_layout_start: 0,
            initial_inflated_layout_end: 0,
            dialog_content_layout_start: 0,
            runtime_view_root_start: 0,
            layout_managed_view_start: 0,
            view_lookup_start: 0,
            needs_recreate: false,
            saved_chrome: None,
            result_target: None,
            result_code: 0,
            result_intent: None,
            adapter_rows_snapshot: HashMap::new(),
            adapter_item_clicks_snapshot: HashMap::new(),
            content_view_children_snapshot: Vec::new(),
            fragment_state: crate::framework::state::FragmentState::default(),
            fragment_manager: None,
            support_fragment_manager: None,
            attached_fragment_managers: Vec::new(),
        };
    let parent = program.allocate_object("Landroid/app/Activity;".to_owned());
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .activity_stack
        .push(make_activity("Lcom/example/MainActivity;", parent));
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .activity_stack
        .push(make_activity(
            "Lcom/example/DetailActivity;",
            activity.clone(),
        ));

    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .action_bar_home_as_up = false;
    assert_eq!(
        program.invoke_method(
            &on_menu_item_selected,
            Some(&test_invocation(vec![
                activity.clone(),
                DexValue::Int(0),
                home_item.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        2
    );

    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .action_bar_home_as_up = true;
    assert_eq!(
        program.invoke_method(
            &on_menu_item_selected,
            Some(&test_invocation(vec![
                activity.clone(),
                DexValue::Int(0),
                other_item,
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        2
    );

    assert_eq!(
        program.invoke_method(
            &on_menu_item_selected,
            Some(&test_invocation(vec![
                activity.clone(),
                DexValue::Int(0),
                home_item.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        2
    );

    let mut program = program;
    program.activity_parents.insert(
        "Lcom/example/DetailActivity;".to_owned(),
        "com.example.MainActivity".to_owned(),
    );
    assert_eq!(
        program.invoke_method(
            &on_menu_item_selected,
            Some(&test_invocation(vec![
                activity,
                DexValue::Int(0),
                home_item,
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        1
    );
}

#[test]
fn builtin_window_add_flags_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "addFlags".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;.bootstrap")),
        DexValue::Int(0x0000_0400),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_window_bar_colors_round_trip() {
    let program = DexProgram::new(Vec::new());
    let window = DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;.bootstrap"));
    let set_status_bar_color = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setStatusBarColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_status_bar_color = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getStatusBarColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_navigation_bar_color = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setNavigationBarColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_navigation_bar_color = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getNavigationBarColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &get_status_bar_color,
            Some(&test_invocation(vec![window.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_status_bar_color,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(-1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_status_bar_color,
            Some(&test_invocation(vec![window.clone()]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &set_navigation_bar_color,
            Some(&test_invocation(vec![
                window.clone(),
                DexValue::Int(0xff00ff)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_navigation_bar_color,
            Some(&test_invocation(vec![window]))
        ),
        Some(DexExecutionResult::Int(0xff00ff))
    );
}

#[test]
fn builtin_window_set_decor_fits_system_windows_stores_state() {
    let program = DexProgram::new(Vec::new());
    let window = DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;.bootstrap"));
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setDecorFitsSystemWindows".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&window, &window_decor_fits_system_windows_field()),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&window, &window_decor_fits_system_windows_field()),
        Some(DexValue::Int(1))
    );
}

#[test]
fn builtin_window_contrast_enforced_round_trips() {
    let program = DexProgram::new(Vec::new());
    let window = DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;.bootstrap"));
    let set_status = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setStatusBarContrastEnforced".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_status = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "isStatusBarContrastEnforced".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_navigation = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setNavigationBarContrastEnforced".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_navigation = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "isNavigationBarContrastEnforced".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&is_status, Some(&test_invocation(vec![window.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_status,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_status, Some(&test_invocation(vec![window.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_navigation,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_navigation, Some(&test_invocation(vec![window]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_window_get_insets_controller_returns_window_scoped_controller() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getInsetsController".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowInsetsController;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let window = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/Window;:activity:object:15",
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![window]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/WindowInsetsController;:window:reference:Landroid/view/Window;:activity:object:15"
                .to_owned())
        )))
    );
}

#[test]
fn builtin_window_insets_controller_system_bars_appearance_uses_mask() {
    let program = DexProgram::new(Vec::new());
    let controller = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowInsetsController;:window:test",
    ));
    let set_appearance = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsController;".to_owned(),
        name: "setSystemBarsAppearance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let get_appearance = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsController;".to_owned(),
        name: "getSystemBarsAppearance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &set_appearance,
            Some(&test_invocation(vec![
                controller.clone(),
                DexValue::Int(0b1010),
                DexValue::Int(0b1111),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_appearance,
            Some(&test_invocation(vec![
                controller.clone(),
                DexValue::Int(0b0101),
                DexValue::Int(0b0011),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_appearance, Some(&test_invocation(vec![controller]))),
        Some(DexExecutionResult::Int(0b1001))
    );
}

#[test]
fn builtin_window_insets_controller_show_accepts_type_mask() {
    let program = DexProgram::new(Vec::new());
    let show = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsController;".to_owned(),
        name: "show".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let controller = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowInsetsController;:window:test",
    ));

    assert_eq!(
        program.invoke_method(
            &show,
            Some(&test_invocation(vec![controller, DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
// cite: frameworks-base Window.java#findViewById
// cite: frameworks-base View.java#findViewById, findViewTraversal
fn builtin_window_find_view_by_id_returns_null_when_id_is_absent() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;.bootstrap")),
        DexValue::Int(2131296365),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.fw().view_snapshot().view_lookup_ids,
        vec![2131296365]
    );
}

#[test]
fn builtin_window_set_content_view_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;.bootstrap")),
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/2131492887")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_activity_set_content_view_attaches_view_to_content_root() {
    let program = DexProgram::new(Vec::new());
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            ],
        },
    };
    let get_parent = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getParent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewParent;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_layout_params = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getLayoutParams".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let activity = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:test"));
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:compose"));
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$LayoutParams;:compose",
    ));

    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![
                activity.clone(),
                view.clone(),
                layout_params.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(view_reference(
            ANDROID_CONTENT_VIEW_ID
        )))
    );
    assert_eq!(
        program.invoke_method(&get_layout_params, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(layout_params))
    );

    assert_eq!(
        program.fw().view_snapshot().runtime_view_roots,
        vec![DexRuntimeViewRoot {
            view_key: "reference:Landroid/view/View;:compose".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
        }]
    );

    let layout_root = layout_reference(42);
    let second_layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$LayoutParams;:layout",
    ));

    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![
                activity,
                layout_root,
                second_layout_params
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program.fw().view_snapshot().runtime_view_roots.is_empty());
}

#[test]
fn builtin_window_manager_get_default_display_returns_bootstrap_display() {
    let program = DexProgram::new(Vec::new());
    let get_default_display = DexMethodId {
        class_descriptor: "Landroid/view/WindowManager;".to_owned(),
        name: "getDefaultDisplay".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Display;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_current_window_metrics = DexMethodId {
        class_descriptor: "Landroid/view/WindowManager;".to_owned(),
        name: "getCurrentWindowMetrics".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowMetrics;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_bounds = DexMethodId {
        class_descriptor: "Landroid/view/WindowMetrics;".to_owned(),
        name: "getBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/Rect;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_size = DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: "getSize".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Point;".to_owned()],
        },
    };
    let get_real_size = DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: "getRealSize".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Point;".to_owned()],
        },
    };
    let get_width = DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: "getWidth".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_height = DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: "getHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_rotation = DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: "getRotation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_refresh_rate = DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: "getRefreshRate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let point_constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Point;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let point = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Point;:display"));
    let display = DexValue::Reference(std::rc::Rc::from("Landroid/view/Display;.bootstrap"));
    let window_manager =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/WindowManager;:main"));

    assert_eq!(
        program.invoke_method(&get_default_display, None),
        Some(DexExecutionResult::Value(display.clone()))
    );
    let metrics = match program.invoke_method(
        &get_current_window_metrics,
        Some(&test_invocation(vec![window_manager])),
    ) {
        Some(DexExecutionResult::Value(value)) => value,
        result => panic!("unexpected WindowManager.getCurrentWindowMetrics result: {result:?}"),
    };
    let bounds = match program.invoke_method(&get_bounds, Some(&test_invocation(vec![metrics]))) {
        Some(DexExecutionResult::Value(value)) => value,
        result => panic!("unexpected WindowMetrics.getBounds result: {result:?}"),
    };
    assert_eq!(
        program.read_stored_instance_field(&bounds, &rect_int_field("left")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&bounds, &rect_int_field("top")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&bounds, &rect_int_field("right")),
        Some(DexValue::Int(BOOTSTRAP_DISPLAY_WIDTH))
    );
    assert_eq!(
        program.read_stored_instance_field(&bounds, &rect_int_field("bottom")),
        Some(DexValue::Int(BOOTSTRAP_DISPLAY_HEIGHT))
    );
    assert_eq!(
        program.invoke_method(&point_constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_size,
            Some(&test_invocation(vec![display.clone(), point.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&point, &point_int_field("x")),
        Some(DexValue::Int(BOOTSTRAP_DISPLAY_WIDTH))
    );
    assert_eq!(
        program.read_stored_instance_field(&point, &point_int_field("y")),
        Some(DexValue::Int(BOOTSTRAP_DISPLAY_HEIGHT))
    );
    assert_eq!(
        program.invoke_method(
            &get_real_size,
            Some(&test_invocation(vec![display.clone(), point.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_width, Some(&test_invocation(vec![display.clone()]))),
        Some(DexExecutionResult::Int(BOOTSTRAP_DISPLAY_WIDTH))
    );
    assert_eq!(
        program.invoke_method(&get_height, Some(&test_invocation(vec![display.clone()]))),
        Some(DexExecutionResult::Int(BOOTSTRAP_DISPLAY_HEIGHT))
    );
    assert_eq!(
        program.invoke_method(&get_rotation, Some(&test_invocation(vec![display]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &get_refresh_rate,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Landroid/view/Display;.bootstrap")
            )]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(60.0)))
    );
}

// cite: frameworks-base Activity.java#setRequestedOrientation, getRequestedOrientation
// cite: frameworks-base ActivityInfo.java#SCREEN_ORIENTATION_UNSPECIFIED
#[test]
fn activity_requested_orientation_defaults_to_unspecified_and_round_trips() {
    let program = DexProgram::new(Vec::new());
    let activity = program.allocate_object("Lcom/example/MainActivity;".to_owned());
    let getter = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getRequestedOrientation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let setter = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "setRequestedOrientation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&getter, Some(&test_invocation(vec![activity.clone()]))),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &setter,
            Some(&test_invocation(vec![activity.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&getter, Some(&test_invocation(vec![activity]))),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_boolean_hash_code_matches_java_constants() {
    // cite: libcore Boolean.java#hashCode
    let program = DexProgram::new(Vec::new());
    let static_hash_code = DexMethodId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IZ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let instance_hash_code = DexMethodId {
        class_descriptor: "Ljava/lang/Boolean;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &static_hash_code,
            Some(&test_invocation(vec![DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(1231))
    );
    assert_eq!(
        program.invoke_method(
            &static_hash_code,
            Some(&test_invocation(vec![DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(1237))
    );
    assert_eq!(
        program.invoke_method(
            &instance_hash_code,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Ljava/lang/Boolean;:true")
            )]))
        ),
        Some(DexExecutionResult::Int(1231))
    );
}

#[test]
fn builtin_accessibility_manager_recommended_timeout_defaults_to_original() {
    // cite: frameworks-base AccessibilityManager.java#getRecommendedTimeoutMillis
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "getRecommendedTimeoutMillis".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/accessibility/AccessibilityManager;.bootstrap",
    ));

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                manager,
                DexValue::Int(2000),
                DexValue::Int(7)
            ]))
        ),
        Some(DexExecutionResult::Int(2000))
    );
}

#[test]
fn builtin_dialog_single_arg_constructor_delegates_to_default_theme() {
    // cite: frameworks-base Dialog.java#Dialog
    let program = DexProgram::new(Vec::new());
    let dialog = DexValue::Object(DexObjectRef {
        id: 804,
        class_descriptor: std::rc::Rc::from("Landroid/app/Dialog;"),
    });
    let context = DexValue::Object(DexObjectRef {
        id: 805,
        class_descriptor: std::rc::Rc::from("Landroid/app/Activity;"),
    });
    let init = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let get_context = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "getContext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/Context;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![dialog.clone(), context.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_context, Some(&test_invocation(vec![dialog]))),
        Some(DexExecutionResult::Value(context))
    );
}

#[test]
fn builtin_dialog_set_content_view_by_resource_inflates_and_links_decor() {
    // cite: frameworks-base Dialog.java#setContentView
    // cite: frameworks-base PhoneWindow.java#setContentView
    let program = DexProgram::new(Vec::new());
    let dialog = DexValue::Object(DexObjectRef {
        id: 806,
        class_descriptor: std::rc::Rc::from("Landroid/app/Dialog;"),
    });
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_parent = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getParent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewParent;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let content_view =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/2131492910"));

    let expected_content = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/widget/FrameLayout;:dialog:{}:id/16908290",
        crate::framework::helpers::map_identity_key(&dialog)
    )));
    let expected_decor = DexValue::Reference(std::rc::Rc::from(format!(
        "Lcom/android/internal/policy/DecorView;:dialog:{}",
        crate::framework::helpers::map_identity_key(&dialog)
    )));
    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![dialog, DexValue::Int(2131492910)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![content_view]))),
        Some(DexExecutionResult::Value(expected_content.clone()))
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![expected_content]))),
        Some(DexExecutionResult::Value(expected_decor))
    );
}

#[test]
fn builtin_dialog_find_view_by_id_returns_registered_inflated_child() {
    // cite: frameworks-base Dialog.java#findViewById
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let dialog = DexValue::Object(DexObjectRef {
        id: 807,
        class_descriptor: std::rc::Rc::from("Landroid/app/Dialog;"),
    });
    let child = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/TextView;:layout/1/id/16908310",
    ));

    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .inflated_view_children
        .insert((map_identity_key(&dialog), 16908310), child.clone());

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![dialog, DexValue::Int(16908310)]))
        ),
        Some(DexExecutionResult::Value(child))
    );
}

#[test]
fn builtin_dialog_find_view_by_id_resolves_through_unshown_content_view() {
    // cite: frameworks-base Dialog.java#setContentView, findViewById
    let program = DexProgram::new(Vec::new());
    let dialog = DexValue::Object(DexObjectRef {
        id: 808,
        class_descriptor: std::rc::Rc::from("Landroid/app/Dialog;"),
    });
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let find_view_by_id = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let root = layout_reference(2130968578);
    let child = layout_child_reference(2130968578, 2131034134, "Landroid/widget/Button;");

    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![
                dialog.clone(),
                DexValue::Int(2130968578)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .inflated_view_children
        .insert((map_identity_key(&root), 2131034134), child.clone());

    assert_eq!(
        program.invoke_method(
            &find_view_by_id,
            Some(&test_invocation(vec![dialog, DexValue::Int(2131034134)]))
        ),
        Some(DexExecutionResult::Value(child))
    );
}

#[test]
fn builtin_dialog_lifecycle_hooks_and_back_dispatcher_no_op_correctly() {
    // cite: frameworks-base Dialog.java#onCreate, onStart, onStop, getOnBackInvokedDispatcher
    let program = DexProgram::new(Vec::new());
    let dialog = DexValue::Object(DexObjectRef {
        id: 801,
        class_descriptor: std::rc::Rc::from("Landroid/app/Dialog;"),
    });
    let void_method = |name: &str, descriptor: &str| DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: if descriptor == "()V" { "V" } else { "VL" }.to_owned(),
            return_type: "V".to_owned(),
            parameters: if descriptor == "()V" {
                Vec::new()
            } else {
                vec!["Landroid/os/Bundle;".to_owned()]
            },
        },
    };

    assert_eq!(
        program.invoke_method(
            &void_method("onCreate", "(Landroid/os/Bundle;)V"),
            Some(&test_invocation(vec![dialog.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &void_method("onStart", "()V"),
            Some(&test_invocation(vec![dialog.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &void_method("onStop", "()V"),
            Some(&test_invocation(vec![dialog.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );

    let get_dispatcher = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "getOnBackInvokedDispatcher".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/window/OnBackInvokedDispatcher;".to_owned(),
            parameters: Vec::new(),
        },
    };
    assert_eq!(
        program.invoke_method(&get_dispatcher, Some(&test_invocation(vec![dialog]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/window/OnBackInvokedDispatcher;.bootstrap")
        )))
    );
}

#[test]
fn builtin_dialog_set_content_view_links_content_view_to_decor() {
    // cite: frameworks-base Window.java#setContentView
    let program = DexProgram::new(Vec::new());
    let dialog = DexValue::Object(DexObjectRef {
        id: 802,
        class_descriptor: std::rc::Rc::from("Landroid/app/Dialog;"),
    });
    let content_view = DexValue::Object(DexObjectRef {
        id: 803,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let get_parent = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getParent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewParent;".to_owned(),
            parameters: Vec::new(),
        },
    };

    let expected_content = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/widget/FrameLayout;:dialog:{}:id/16908290",
        crate::framework::helpers::map_identity_key(&dialog)
    )));
    let expected_decor = DexValue::Reference(std::rc::Rc::from(format!(
        "Lcom/android/internal/policy/DecorView;:dialog:{}",
        crate::framework::helpers::map_identity_key(&dialog)
    )));
    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![dialog, content_view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![content_view]))),
        Some(DexExecutionResult::Value(expected_content.clone()))
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![expected_content]))),
        Some(DexExecutionResult::Value(expected_decor))
    );
}

// cite: frameworks-base Display.java#getWidth, getHeight
// cite: frameworks-base WindowMetricsController.java#getCurrentWindowMetrics, getWindowMetricsInternal
// cite: frameworks-base WindowMetrics.java#getBounds
#[test]
fn display_and_window_metrics_share_configured_non_default_dimensions() {
    let config = FenestraConfig::with_display_size(600, 1000);
    let program = DexProgram::with_config(Vec::new(), config);
    let display_int_getter = |name: &str| DexMethodId {
        class_descriptor: "Landroid/view/Display;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_width = display_int_getter("getWidth");
    let get_height = display_int_getter("getHeight");

    assert_eq!(
        program.invoke_method(&get_width, None),
        Some(DexExecutionResult::Int(600))
    );
    assert_eq!(
        program.invoke_method(&get_height, None),
        Some(DexExecutionResult::Int(1000))
    );

    let metrics = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowMetrics;:configured-display-test",
    ));
    let bounds = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Rect;:configured-display-test",
    ));
    program
        .fw()
        .write_window_metrics_bounds(&metrics, &bounds)
        .expect("window metrics bounds should be written");

    for (name, expected) in [("left", 0), ("top", 0), ("right", 600), ("bottom", 1000)] {
        assert_eq!(
            program.read_stored_instance_field(&bounds, &rect_int_field(name)),
            Some(DexValue::Int(expected))
        );
    }
}

// cite: frameworks-base Activity.java#onCreate, performCreate, performStart, performResume
// cite: frameworks-base Fragment.java#INITIALIZING, CREATED, ACTIVITY_CREATED, STARTED, RESUMED
// cite: frameworks-base FragmentManager.java#moveToState, dispatchCreate, dispatchActivityCreated, dispatchStart, dispatchResume, execPendingActions
#[test]
fn fragment_committed_during_activity_on_create_stops_at_created_until_activity_advances() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let activity = program.allocate_object("Landroid/app/Activity;".to_owned());
    program.fw().push_activity(
        "Landroid/app/Activity;".to_owned(),
        activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );

    assert_eq!(
        invoke(
            "Landroid/app/Activity;",
            "onCreate",
            "V",
            vec!["Landroid/os/Bundle;"],
            vec![activity.clone(), DexValue::Null],
        ),
        Some(DexExecutionResult::Void)
    );

    let fm = match invoke(
        "Landroid/app/Activity;",
        "getFragmentManager",
        "Landroid/app/FragmentManager;",
        vec![],
        vec![activity.clone()],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected FragmentManager, got {other:?}"),
    };
    let fm_key = crate::framework::helpers::map_identity_key(&fm);

    let report_frag = program.allocate_object("Landroid/app/Fragment;".to_owned());
    let report_key = crate::framework::helpers::map_identity_key(&report_frag);

    let tx = match invoke(
        "Landroid/app/FragmentManager;",
        "beginTransaction",
        "Landroid/app/FragmentTransaction;",
        vec![],
        vec![fm.clone()],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected FragmentTransaction, got {other:?}"),
    };
    invoke(
        "Landroid/app/FragmentTransaction;",
        "add",
        "Landroid/app/FragmentTransaction;",
        vec!["Landroid/app/Fragment;", "Ljava/lang/String;"],
        vec![
            tx.clone(),
            report_frag.clone(),
            DexValue::String(std::rc::Rc::from("report_tag")),
        ],
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentTransaction;",
            "commit",
            "I",
            vec![],
            vec![tx],
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "findFragmentByTag",
            "Landroid/app/Fragment;",
            vec!["Ljava/lang/String;"],
            vec![
                fm.clone(),
                DexValue::String(std::rc::Rc::from("report_tag"))
            ],
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );

    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "executePendingTransactions",
            "Z",
            vec![],
            vec![fm.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "executePendingTransactions",
            "Z",
            vec![],
            vec![fm.clone()],
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "findFragmentByTag",
            "Landroid/app/Fragment;",
            vec!["Ljava/lang/String;"],
            vec![
                fm.clone(),
                DexValue::String(std::rc::Rc::from("report_tag"))
            ],
        ),
        Some(DexExecutionResult::Value(report_frag))
    );

    let fragment_state = |expected: crate::framework::state::FragmentState| {
        let app = program.runtime.framework.app.borrow();
        let state = app
            .fragment_managers
            .get(&fm_key)
            .and_then(|mgr| mgr.fragments.iter().find(|f| f.key == report_key))
            .map(|f| f.state);
        assert_eq!(state, Some(expected));
    };

    fragment_state(crate::framework::state::FragmentState::Created);

    program
        .fw()
        .dispatch_activity_fragments_state(
            &activity,
            crate::framework::state::FragmentState::ActivityCreated,
            0,
        )
        .expect("dispatchActivityCreated should succeed");
    fragment_state(crate::framework::state::FragmentState::ActivityCreated);

    program
        .fw()
        .dispatch_activity_fragments_state(
            &activity,
            crate::framework::state::FragmentState::Started,
            0,
        )
        .expect("dispatchStart should succeed");
    fragment_state(crate::framework::state::FragmentState::Started);

    program
        .fw()
        .dispatch_activity_fragments_state(
            &activity,
            crate::framework::state::FragmentState::Resumed,
            0,
        )
        .expect("dispatchResume should succeed");
    fragment_state(crate::framework::state::FragmentState::Resumed);
}

// cite: frameworks-base FragmentManager.java#enqueueAction, execSingleAction, execPendingActions, moveToState
// cite: frameworks-base BackStackRecord.java#commitInternal, commitNow, executePopOps
#[test]
fn fragment_manager_resumed_transactions_concurrent_drafts_back_stack_and_finish_match_aosp() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let activity = program.allocate_object("Landroid/app/Activity;".to_owned());
    program.fw().push_activity(
        "Landroid/app/Activity;".to_owned(),
        activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    program
        .fw()
        .dispatch_activity_fragments_state(
            &activity,
            crate::framework::state::FragmentState::Resumed,
            0,
        )
        .expect("dispatchResume should succeed");

    let fm = match invoke(
        "Landroid/app/Activity;",
        "getFragmentManager",
        "Landroid/app/FragmentManager;",
        vec![],
        vec![activity.clone()],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected FragmentManager, got {other:?}"),
    };
    let fm_key = crate::framework::helpers::map_identity_key(&fm);

    let frag1 = program.allocate_object("Landroid/app/Fragment;".to_owned());
    let frag2 = program.allocate_object("Landroid/app/Fragment;".to_owned());
    let frag1_key = crate::framework::helpers::map_identity_key(&frag1);
    let frag2_key = crate::framework::helpers::map_identity_key(&frag2);

    let tx1 = match invoke(
        "Landroid/app/FragmentManager;",
        "beginTransaction",
        "Landroid/app/FragmentTransaction;",
        vec![],
        vec![fm.clone()],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected tx1, got {other:?}"),
    };
    let tx2 = match invoke(
        "Landroid/app/FragmentManager;",
        "beginTransaction",
        "Landroid/app/FragmentTransaction;",
        vec![],
        vec![fm.clone()],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected tx2, got {other:?}"),
    };

    invoke(
        "Landroid/app/FragmentTransaction;",
        "add",
        "Landroid/app/FragmentTransaction;",
        vec!["I", "Landroid/app/Fragment;", "Ljava/lang/String;"],
        vec![
            tx1.clone(),
            DexValue::Int(0x7f08_0100),
            frag1.clone(),
            DexValue::String(std::rc::Rc::from("first")),
        ],
    );
    invoke(
        "Landroid/app/FragmentTransaction;",
        "replace",
        "Landroid/app/FragmentTransaction;",
        vec!["I", "Landroid/app/Fragment;", "Ljava/lang/String;"],
        vec![
            tx2.clone(),
            DexValue::Int(0x7f08_0100),
            frag2.clone(),
            DexValue::String(std::rc::Rc::from("second")),
        ],
    );
    invoke(
        "Landroid/app/FragmentTransaction;",
        "addToBackStack",
        "Landroid/app/FragmentTransaction;",
        vec!["Ljava/lang/String;"],
        vec![
            tx2.clone(),
            DexValue::String(std::rc::Rc::from("to_second")),
        ],
    );

    assert_eq!(
        invoke(
            "Landroid/app/FragmentTransaction;",
            "commitNow",
            "V",
            vec![],
            vec![tx1],
        ),
        Some(DexExecutionResult::Void)
    );
    {
        let app = program.runtime.framework.app.borrow();
        let f1 = app
            .fragment_managers
            .get(&fm_key)
            .and_then(|mgr| mgr.fragments.iter().find(|f| f.key == frag1_key))
            .expect("frag1 should be present after commitNow");
        assert_eq!(f1.state, crate::framework::state::FragmentState::Resumed);
        assert!(f1.added);
    }

    assert_eq!(
        invoke(
            "Landroid/app/FragmentTransaction;",
            "commit",
            "I",
            vec![],
            vec![tx2],
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert!(program
        .fw()
        .exec_all_pending_fragment_transactions(0)
        .expect("main looper drain should execute queued commit"));

    {
        let app = program.runtime.framework.app.borrow();
        let mgr = app
            .fragment_managers
            .get(&fm_key)
            .expect("manager should exist");
        let f1 = mgr
            .fragments
            .iter()
            .find(|f| f.key == frag1_key)
            .expect("replaced back-stack fragment should remain active");
        let f2 = mgr
            .fragments
            .iter()
            .find(|f| f.key == frag2_key)
            .expect("replacement fragment should be active");
        assert!(!f1.added);
        assert_eq!(f1.state, crate::framework::state::FragmentState::Created);
        assert!(f2.added);
        assert_eq!(f2.state, crate::framework::state::FragmentState::Resumed);
    }

    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "popBackStackImmediate",
            "Z",
            vec![],
            vec![fm.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    {
        let app = program.runtime.framework.app.borrow();
        let mgr = app
            .fragment_managers
            .get(&fm_key)
            .expect("manager should exist");
        assert!(mgr.fragments.iter().all(|f| f.key != frag2_key));
        let f1 = mgr
            .fragments
            .iter()
            .find(|f| f.key == frag1_key)
            .expect("frag1 should be restored");
        assert!(f1.added);
        assert_eq!(f1.state, crate::framework::state::FragmentState::Resumed);
    }

    program
        .fw()
        .finish_activity(&test_invocation(vec![activity]), 0)
        .expect("finish_activity should destroy fragments cleanly");
    assert!(!program
        .runtime
        .framework
        .app
        .borrow()
        .fragment_managers
        .contains_key(&fm_key));
}

// cite: frameworks-base ProviderInfo.java#grantUriPermissions
#[test]
fn provider_info_populates_grant_uri_permissions_from_manifest() {
    let program = DexProgram::new(Vec::new());
    let grant_field = DexFieldId {
        class_descriptor: "Landroid/content/pm/ProviderInfo;".to_owned(),
        name: "grantUriPermissions".to_owned(),
        type_descriptor: "Z".to_owned(),
    };

    let granting = crate::manifest::Provider {
        name: "com.example.AudioFileProvider".to_owned(),
        authorities: Some("com.example.files".to_owned()),
        init_order: 0,
        exported: Some(false),
        enabled: Some(true),
        grant_uri_permissions: Some(true),
        meta_data: Vec::new(),
    };
    let default_provider = crate::manifest::Provider {
        name: "com.example.DefaultProvider".to_owned(),
        authorities: Some("com.example.default".to_owned()),
        init_order: 0,
        exported: Some(false),
        enabled: Some(true),
        grant_uri_permissions: None,
        meta_data: Vec::new(),
    };

    let granting_info =
        crate::framework::android::content::pm::build_provider_info(program.fw(), &granting);
    let default_info = crate::framework::android::content::pm::build_provider_info(
        program.fw(),
        &default_provider,
    );

    assert_eq!(
        program.read_stored_instance_field(&granting_info, &grant_field),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&default_info, &grant_field),
        Some(DexValue::Int(0))
    );
}

// cite: frameworks-base Context.java#getSystemService, ACTIVITY_SERVICE
// cite: frameworks-base ActivityManager.java#isLowRamDevice, getMemoryClass, getLargeMemoryClass
#[test]
fn context_get_system_service_activity_returns_activity_manager_per_aosp() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let ctx = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:ctx"));
    let svc_by_name = match invoke(
        "Landroid/content/Context;",
        "getSystemService",
        "Ljava/lang/Object;",
        vec!["Ljava/lang/String;"],
        vec![ctx.clone(), DexValue::String(std::rc::Rc::from("activity"))],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected ActivityManager service, got {other:?}"),
    };
    let svc_by_class = match invoke(
        "Landroid/content/Context;",
        "getSystemService",
        "Ljava/lang/Object;",
        vec!["Ljava/lang/Class;"],
        vec![
            ctx,
            DexValue::Reference(std::rc::Rc::from(
                "Ljava/lang/Class;:Landroid/app/ActivityManager;",
            )),
        ],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected ActivityManager service by class, got {other:?}"),
    };

    for svc in [svc_by_name, svc_by_class] {
        assert_eq!(
            invoke(
                "Ljava/lang/Class;",
                "isInstance",
                "Z",
                vec!["Ljava/lang/Object;"],
                vec![
                    DexValue::Reference(std::rc::Rc::from(
                        "Ljava/lang/Class;:Landroid/app/ActivityManager;",
                    )),
                    svc.clone(),
                ],
            ),
            Some(DexExecutionResult::Int(1))
        );
        assert_eq!(
            invoke(
                "Landroid/app/ActivityManager;",
                "isLowRamDevice",
                "Z",
                vec![],
                vec![svc.clone()],
            ),
            Some(DexExecutionResult::Int(0))
        );
        assert_eq!(
            invoke(
                "Landroid/app/ActivityManager;",
                "getMemoryClass",
                "I",
                vec![],
                vec![svc.clone()],
            ),
            Some(DexExecutionResult::Int(256))
        );
        assert_eq!(
            invoke(
                "Landroid/app/ActivityManager;",
                "getLargeMemoryClass",
                "I",
                vec![],
                vec![svc],
            ),
            Some(DexExecutionResult::Int(512))
        );
    }
}

// cite: frameworks-base PackageManager.java#resolveContentProvider, GET_META_DATA
#[test]
fn package_manager_resolve_content_provider_matches_authorities_and_metadata_flag() {
    let mut program = DexProgram::new(Vec::new());
    program.manifest_providers = vec![crate::manifest::Provider {
        name: "com.example.AudioFileProvider".to_owned(),
        authorities: Some("com.example.audio;com.example.files".to_owned()),
        init_order: 0,
        exported: Some(false),
        enabled: Some(true),
        grant_uri_permissions: Some(true),
        meta_data: vec![crate::manifest::MetaDataEntry {
            name: "android.support.FILE_PROVIDER_PATHS".to_owned(),
            value: crate::manifest::MetaDataValue::ResourceId(0x7f13_0001),
        }],
    }];

    let invoke = |name: &str, args: Vec<DexValue>| {
        let method = DexMethodId {
            class_descriptor: "Landroid/content/pm/PackageManager;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LLI".to_owned(),
                return_type: "Landroid/content/pm/ProviderInfo;".to_owned(),
                parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };
    let pm = DexValue::Reference(std::rc::Rc::from("Landroid/content/pm/PackageManager;:pm"));

    let resolved = match invoke(
        "resolveContentProvider",
        vec![
            pm.clone(),
            DexValue::String(std::rc::Rc::from("com.example.files")),
            DexValue::Int(128),
        ],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected ProviderInfo, got {other:?}"),
    };
    let meta_field = DexFieldId {
        class_descriptor: "Landroid/content/pm/PackageItemInfo;".to_owned(),
        name: "metaData".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
    };
    assert!(matches!(
        program.read_stored_instance_field(&resolved, &meta_field),
        Some(DexValue::Object(_))
    ));

    let without_meta = match invoke(
        "resolveContentProvider",
        vec![
            pm.clone(),
            DexValue::String(std::rc::Rc::from("com.example.audio")),
            DexValue::Int(0),
        ],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected ProviderInfo without metaData, got {other:?}"),
    };
    assert_eq!(
        program.read_stored_instance_field(&without_meta, &meta_field),
        Some(DexValue::Null)
    );

    assert_eq!(
        invoke(
            "resolveContentProvider",
            vec![
                pm,
                DexValue::String(std::rc::Rc::from("com.example.unknown")),
                DexValue::Int(0),
            ],
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

// cite: frameworks-base Resources.java#getInteger
// cite: frameworks-base ObjectAnimator.java#ofFloat, setDuration
// cite: frameworks-base View.java#getFitsSystemWindows, setFitsSystemWindows, setStateListAnimator, getStateListAnimator
#[test]
fn resources_get_integer_animators_and_view_properties_match_aosp() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let res = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/res/Resources;.bootstrap",
    ));
    assert_eq!(
        invoke(
            "Landroid/content/res/Resources;",
            "getInteger",
            "I",
            vec!["I"],
            vec![res.clone(), DexValue::Int(0x010e_0000)],
        ),
        Some(DexExecutionResult::Int(200))
    );
    assert_eq!(
        invoke(
            "Landroid/content/res/Resources;",
            "getInteger",
            "I",
            vec!["I"],
            vec![res, DexValue::Int(0x010e_0001)],
        ),
        Some(DexExecutionResult::Int(400))
    );

    let view = program.allocate_object("Landroid/view/View;".to_owned());
    let anim = match invoke(
        "Landroid/animation/ObjectAnimator;",
        "ofFloat",
        "Landroid/animation/ObjectAnimator;",
        vec!["Ljava/lang/Object;", "Ljava/lang/String;", "[F"],
        vec![
            view.clone(),
            DexValue::String(std::rc::Rc::from("elevation")),
            DexValue::Null,
        ],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected ObjectAnimator, got {other:?}"),
    };
    assert_eq!(
        invoke(
            "Landroid/animation/ObjectAnimator;",
            "setDuration",
            "Landroid/animation/ObjectAnimator;",
            vec!["J"],
            vec![anim.clone(), DexValue::Long(150), DexValue::Long(150)],
        ),
        Some(DexExecutionResult::Value(anim.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/animation/ValueAnimator;",
            "getDuration",
            "J",
            vec![],
            vec![anim.clone()],
        ),
        Some(DexExecutionResult::Value(DexValue::Long(150)))
    );
    let Some(DexExecutionResult::Value(interpolator)) = invoke(
        "Landroid/animation/ValueAnimator;",
        "getInterpolator",
        "Landroid/animation/TimeInterpolator;",
        vec![],
        vec![anim.clone()],
    ) else {
        panic!("getInterpolator should default to AccelerateDecelerateInterpolator");
    };
    assert_eq!(
        invoke(
            "Landroid/view/animation/AccelerateDecelerateInterpolator;",
            "getInterpolation",
            "F",
            vec!["F"],
            vec![interpolator, DexValue::Float(0.5)],
        ),
        Some(DexExecutionResult::Value(DexValue::Float(0.5)))
    );

    let sla = program.allocate_object("Landroid/animation/StateListAnimator;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "getFitsSystemWindows",
            "Z",
            vec![],
            vec![view.clone()],
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "setFitsSystemWindows",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(1)],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "getFitsSystemWindows",
            "Z",
            vec![],
            vec![view.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "setStateListAnimator",
            "V",
            vec!["Landroid/animation/StateListAnimator;"],
            vec![view.clone(), sla.clone()],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "getStateListAnimator",
            "Landroid/animation/StateListAnimator;",
            vec![],
            vec![view],
        ),
        Some(DexExecutionResult::Value(sla))
    );
}

// cite: frameworks-base Activity.java#attach, onPreparePanel, onMenuItemSelected
#[test]
fn frameworks_activity_window_attaches_activity_as_default_callback_and_handles_panel_methods() {
    let program = DexProgram::new(Vec::new());
    let activity = program.allocate_object("Lcom/example/TestActivity;".to_owned());
    let get_window = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "getWindow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Window;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_callback = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Window$Callback;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_prepare_panel = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "onPreparePanel".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZILL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Landroid/view/View;".to_owned(),
                "Landroid/view/Menu;".to_owned(),
            ],
        },
    };
    let on_menu_item_selected = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "onMenuItemSelected".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZIL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/view/MenuItem;".to_owned()],
        },
    };

    let Some(DexExecutionResult::Value(window)) =
        program.invoke_method(&get_window, Some(&test_invocation(vec![activity.clone()])))
    else {
        panic!("Activity.getWindow should return a window");
    };
    assert_eq!(
        program.invoke_method(&get_callback, Some(&test_invocation(vec![window]))),
        Some(DexExecutionResult::Value(activity.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &on_prepare_panel,
            Some(&test_invocation(vec![
                activity.clone(),
                DexValue::Int(0),
                DexValue::Null,
                DexValue::Reference(std::rc::Rc::from("Landroid/view/Menu;:m")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &on_menu_item_selected,
            Some(&test_invocation(vec![
                activity,
                DexValue::Int(0),
                program
                    .fw()
                    .new_menu_item(&DexValue::Null, 16908332, DexValue::Null),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base Context.java#getSystemService, getSystemServiceName
// cite: frameworks-base NotificationManager.java#createNotificationChannel, getNotificationChannel, notify, cancel
// cite: frameworks-base Notification.java#Builder, Action, build
// cite: frameworks-base PendingIntent.java#getBroadcast
// cite: frameworks-base RemoteViews.java#RemoteViews, getPackage, getLayoutId
#[test]
fn frameworks_notification_stack_channel_builder_pending_intent_and_remote_views() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            match ret {
                "V" => "V",
                "I" => "I",
                "Z" => "Z",
                "J" => "J",
                _ => "L",
            },
            params
                .iter()
                .map(|p| match *p {
                    "I" => 'I',
                    "Z" => 'Z',
                    "J" => 'J',
                    _ => 'L',
                })
                .collect::<String>()
        );
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let ctx = program.allocate_object("Landroid/app/Activity;".to_owned());
    let nm_class = DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Class;:Landroid/app/NotificationManager;",
    ));
    let Some(DexExecutionResult::Value(nm)) = invoke(
        "Landroid/content/Context;",
        "getSystemService",
        "Ljava/lang/Object;",
        vec!["Ljava/lang/Class;"],
        vec![ctx.clone(), nm_class.clone()],
    ) else {
        panic!("getSystemService(NotificationManager.class) should return NotificationManager");
    };
    assert_eq!(
        invoke(
            "Landroid/content/Context;",
            "getSystemServiceName",
            "Ljava/lang/String;",
            vec!["Ljava/lang/Class;"],
            vec![ctx.clone(), nm_class],
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("notification")
        )))
    );

    let channel = program.allocate_object("Landroid/app/NotificationChannel;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/app/NotificationChannel;",
            "<init>",
            "V",
            vec!["Ljava/lang/String;", "Ljava/lang/CharSequence;", "I"],
            vec![
                channel.clone(),
                DexValue::String(std::rc::Rc::from("rec_channel")),
                DexValue::String(std::rc::Rc::from("Recording")),
                DexValue::Int(2),
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/app/NotificationManager;",
            "createNotificationChannel",
            "V",
            vec!["Landroid/app/NotificationChannel;"],
            vec![nm.clone(), channel.clone()],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/app/NotificationManager;",
            "getNotificationChannel",
            "Landroid/app/NotificationChannel;",
            vec!["Ljava/lang/String;"],
            vec![
                nm.clone(),
                DexValue::String(std::rc::Rc::from("rec_channel"))
            ],
        ),
        Some(DexExecutionResult::Value(channel))
    );

    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let Some(DexExecutionResult::Value(pi)) = invoke(
        "Landroid/app/PendingIntent;",
        "getBroadcast",
        "Landroid/app/PendingIntent;",
        vec![
            "Landroid/content/Context;",
            "I",
            "Landroid/content/Intent;",
            "I",
        ],
        vec![ctx.clone(), DexValue::Int(7), intent, DexValue::Int(0)],
    ) else {
        panic!("PendingIntent.getBroadcast should allocate a PendingIntent");
    };

    let rv = program.allocate_object("Landroid/widget/RemoteViews;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/widget/RemoteViews;",
            "<init>",
            "V",
            vec!["Ljava/lang/String;", "I"],
            vec![
                rv.clone(),
                DexValue::String(std::rc::Rc::from("com.example.app")),
                DexValue::Int(42),
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/widget/RemoteViews;",
            "getLayoutId",
            "I",
            vec![],
            vec![rv.clone()],
        ),
        Some(DexExecutionResult::Int(42))
    );

    let builder = program.allocate_object("Landroid/app/Notification$Builder;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/app/Notification$Builder;",
            "<init>",
            "V",
            vec!["Landroid/content/Context;", "Ljava/lang/String;"],
            vec![
                builder.clone(),
                ctx,
                DexValue::String(std::rc::Rc::from("rec_channel")),
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/app/Notification$Builder;",
            "setWhen",
            "Landroid/app/Notification$Builder;",
            vec!["J"],
            vec![
                builder.clone(),
                DexValue::Long(12345),
                DexValue::Long(12345),
            ],
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/app/Notification$Builder;",
            "setOngoing",
            "Landroid/app/Notification$Builder;",
            vec!["Z"],
            vec![builder.clone(), DexValue::Int(1)],
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/app/Notification$Builder;",
            "setContentIntent",
            "Landroid/app/Notification$Builder;",
            vec!["Landroid/app/PendingIntent;"],
            vec![builder.clone(), pi],
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/app/Notification$Builder;",
            "setCustomContentView",
            "Landroid/app/Notification$Builder;",
            vec!["Landroid/widget/RemoteViews;"],
            vec![builder.clone(), rv],
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    let Some(DexExecutionResult::Value(notif)) = invoke(
        "Landroid/app/Notification$Builder;",
        "build",
        "Landroid/app/Notification;",
        vec![],
        vec![builder],
    ) else {
        panic!("Notification.Builder.build should return a Notification");
    };
    assert_eq!(
        invoke(
            "Landroid/app/Notification;",
            "getChannelId",
            "Ljava/lang/String;",
            vec![],
            vec![notif.clone()],
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("rec_channel")
        )))
    );
    assert_eq!(
        invoke(
            "Landroid/app/NotificationManager;",
            "notify",
            "V",
            vec!["I", "Landroid/app/Notification;"],
            vec![nm.clone(), DexValue::Int(1), notif],
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program
        .runtime
        .framework
        .app
        .borrow()
        .notifications
        .contains_key(&(None, 1)));
    assert_eq!(
        invoke(
            "Landroid/app/NotificationManager;",
            "cancel",
            "V",
            vec!["I"],
            vec![nm, DexValue::Int(1)],
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .app
        .borrow()
        .notifications
        .contains_key(&(None, 1)));
}

#[test]
fn aosp_intent_typed_bundle_extras_pending_intent_flags_and_message_obtain() {
    // cite: frameworks-base Intent.java#putExtra, getExtras, setPackage, getPackage
    // cite: frameworks-base PendingIntent.java#getBroadcast, FLAG_NO_CREATE, FLAG_IMMUTABLE, FLAG_MUTABLE
    // cite: frameworks-base Message.java#obtain, sendToTarget
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let _ = invoke(
        "Landroid/content/Intent;",
        "<init>",
        "V",
        vec![],
        vec![intent.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getExtras",
            "Landroid/os/Bundle;",
            vec![],
            vec![intent.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let _ = invoke(
        "Landroid/content/Intent;",
        "putExtra",
        "Landroid/content/Intent;",
        vec!["Ljava/lang/String;", "I"],
        vec![
            intent.clone(),
            DexValue::String(std::rc::Rc::from("count")),
            DexValue::Int(42),
        ],
    );
    let _ = invoke(
        "Landroid/content/Intent;",
        "setPackage",
        "Landroid/content/Intent;",
        vec!["Ljava/lang/String;"],
        vec![
            intent.clone(),
            DexValue::String(std::rc::Rc::from("com.example.pkg")),
        ],
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getPackage",
            "Ljava/lang/String;",
            vec![],
            vec![intent.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("com.example.pkg")
        )))
    );
    let Some(DexExecutionResult::Value(bundle)) = invoke(
        "Landroid/content/Intent;",
        "getExtras",
        "Landroid/os/Bundle;",
        vec![],
        vec![intent.clone()],
    ) else {
        panic!("Intent.getExtras should return Bundle");
    };
    assert_eq!(
        invoke(
            "Landroid/os/BaseBundle;",
            "getInt",
            "I",
            vec!["Ljava/lang/String;", "I"],
            vec![
                bundle,
                DexValue::String(std::rc::Rc::from("count")),
                DexValue::Int(-1),
            ]
        ),
        Some(DexExecutionResult::Int(42))
    );

    let ctx = program.allocate_object("Landroid/content/Context;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/app/PendingIntent;",
            "getBroadcast",
            "Landroid/app/PendingIntent;",
            vec![
                "Landroid/content/Context;",
                "I",
                "Landroid/content/Intent;",
                "I"
            ],
            vec![
                ctx.clone(),
                DexValue::Int(7),
                intent.clone(),
                DexValue::Int(0x2000_0000),
            ]
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert!(matches!(
        invoke(
            "Landroid/app/PendingIntent;",
            "getBroadcast",
            "Landroid/app/PendingIntent;",
            vec![
                "Landroid/content/Context;",
                "I",
                "Landroid/content/Intent;",
                "I"
            ],
            vec![
                ctx,
                DexValue::Int(7),
                intent,
                DexValue::Int(0x0400_0000 | 0x0200_0000),
            ]
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let msg = program.allocate_object("Landroid/os/Message;".to_owned());
    let what_field = DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "what".to_owned(),
    };
    program.write_stored_instance_field(&msg, &what_field, DexValue::Int(99));
    let Some(DexExecutionResult::Value(copy)) = invoke(
        "Landroid/os/Message;",
        "obtain",
        "Landroid/os/Message;",
        vec!["Landroid/os/Message;"],
        vec![msg],
    ) else {
        panic!("Message.obtain(Message) should return copy");
    };
    assert_eq!(
        program.read_stored_instance_field(&copy, &what_field),
        Some(DexValue::Int(99))
    );
    assert!(matches!(
        invoke(
            "Landroid/os/Message;",
            "sendToTarget",
            "V",
            vec![],
            vec![copy]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
}

// cite: frameworks-base Activity.java#finish
// cite: frameworks-base ActivityThread.java#performDestroyActivity
#[test]
fn activity_finish_isolates_runtime_view_roots_and_canvas_frames() {
    let program = DexProgram::new(Vec::new());
    let main_activity = program.allocate_object("Lcom/example/MainActivity;".to_owned());
    let child_activity = program.allocate_object("Lcom/example/RecordActivity;".to_owned());
    program.fw().push_activity(
        "Lcom/example/MainActivity;".to_owned(),
        main_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    program.fw().push_activity(
        "Lcom/example/RecordActivity;".to_owned(),
        child_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    {
        let mut view = program.runtime.framework.view.borrow_mut();
        view.runtime_view_roots.push(DexRuntimeViewRoot {
            view_key: "object:waveform".to_owned(),
            class_descriptor: "Lcom/example/WaveformView;".to_owned(),
        });
        view.layout_managed_views.push(DexRuntimeViewRoot {
            view_key: "object:waveform".to_owned(),
            class_descriptor: "Lcom/example/WaveformView;".to_owned(),
        });
    }
    program
        .runtime
        .framework
        .graphics
        .borrow_mut()
        .runtime_canvas_frames
        .push(crate::framework::state::RuntimeCanvasFrame {
            root_view_key: "object:waveform".to_owned(),
            class_descriptor: "Lcom/example/WaveformView;".to_owned(),
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            canvas_key: "object:canvas".to_owned(),
        });
    assert_eq!(program.fw().view_snapshot().runtime_canvas_frames.len(), 1);

    program
        .fw()
        .finish_activity(&test_invocation(vec![child_activity]), 0)
        .expect("finish_activity should succeed");
    let snapshot = program.fw().view_snapshot();
    assert!(snapshot.runtime_view_roots.is_empty());
    assert!(snapshot.runtime_canvas_frames.is_empty());
    assert!(program
        .runtime
        .framework
        .view
        .borrow()
        .layout_managed_views
        .is_empty());
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        1
    );
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack[0].receiver,
        main_activity
    );
}

// cite: frameworks-base ViewRootImpl.java#setView, dispatchDetachedFromWindow
// cite: frameworks-base SurfaceView.java#onAttachedToWindow, onDetachedFromWindow
#[test]
fn finishing_an_activity_puts_only_the_views_of_the_activity_below_back_on_screen() {
    let program = DexProgram::new(Vec::new());
    let open = |name: &str, contents: &[&DexValue]| {
        let class = format!("Lcom/example/{name};");
        let activity = program.allocate_object(class.clone());
        program.fw().push_activity(
            class,
            activity.clone(),
            "onCreate(Landroid/os/Bundle;)V".to_owned(),
        );
        for content in contents {
            program
                .fw()
                .append_view_child(&view_reference(ANDROID_CONTENT_VIEW_ID), content);
        }
        activity
    };
    let finish = |activity| {
        program
            .fw()
            .finish_activity(&test_invocation(vec![activity]), 0)
            .expect("finish_activity should succeed");
    };
    let is_on_screen = |view| {
        let fw = program.fw();
        let attached = fw.view_value_is_attached_to_window(view);
        assert_eq!(fw.view_value_is_shown(view), attached);
        attached
    };
    let shared = program.fw().layout_reference_for_id(100);
    let [below, splash, video] =
        [(); 3].map(|()| program.allocate_object("Landroid/view/SurfaceView;".to_owned()));
    open("MainActivity", &[&shared, &below]);
    let splash_activity = open("SplashActivity", &[&splash]);
    let player_activity = open("PlayerActivity", &[&shared, &video]);
    finish(splash_activity);
    assert_eq!(
        [&shared, &below, &splash, &video].map(is_on_screen),
        [true, false, false, true]
    );

    finish(player_activity);
    assert_eq!(
        [&shared, &below, &splash, &video].map(is_on_screen),
        [true, true, false, false]
    );
}

const CLOSING: &str = "Ltest/Closing;";
const FINISH: Op = Op::InvokeVirtual {
    owner: CLOSING,
    name: "finish",
    return_type: "V",
    parameters: &[],
    registers: &[1],
};

fn recording(name: &'static str, code: i8, mut rest: Vec<Op>) -> TestMethod {
    let mut ops = vec![
        Op::Sget(0, "order"),
        Op::MulLit8(0, 0, 10),
        Op::AddLit8(0, 0, code),
        Op::Sput(0, "order"),
        Op::SputObject(1, "opened"),
    ];
    ops.append(&mut rest);
    ops.push(Op::ReturnVoid);
    TestMethod {
        name,
        return_type: "V",
        parameters: &[],
        constructor: false,
        registers: 2,
        code: ops,
    }
}

fn recording_with_bundle(name: &'static str, code: i8, rest: Vec<Op>) -> TestMethod {
    TestMethod {
        parameters: &["Landroid/os/Bundle;"],
        registers: 3,
        ..recording(name, code, rest)
    }
}

fn open_closing_activity(on_create: Vec<Op>, on_pause: Vec<Op>) -> DexProgram {
    open_recording_activity(vec![
        recording_with_bundle("onCreate", 1, on_create),
        recording("onStart", 2, Vec::new()),
        recording("onResume", 3, Vec::new()),
        recording("onPause", 4, on_pause),
        recording("onStop", 5, Vec::new()),
        recording("onDestroy", 6, Vec::new()),
        recording("onRestart", 7, Vec::new()),
        TestMethod {
            parameters: &["I", "I", "Landroid/content/Intent;"],
            registers: 5,
            ..recording("onActivityResult", 8, Vec::new())
        },
    ])
}

fn open_recording_activity(mut methods: Vec<TestMethod>) -> DexProgram {
    methods.push(TestMethod {
        name: "<init>",
        return_type: "V",
        parameters: &[],
        constructor: true,
        registers: 1,
        code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
    });
    let class = TestClass {
        descriptor: CLOSING,
        superclass: "Landroid/app/Activity;",
        static_fields: &[
            ("order", "I"),
            ("opened", CLOSING),
            ("saved", "Landroid/os/Bundle;"),
            ("restored", "Landroid/os/Bundle;"),
        ],
        methods,
    };
    let dex = crate::dex::parse_dex_file("closing.dex", build_dex(&class)).expect("closing dex");
    let program = DexProgram::new(vec![dex]);
    program
        .fw()
        .post_main_thread_activity_task(ActivityTask::Launch(ActivityLaunch {
            class_descriptor: CLOSING.to_owned(),
            ..ActivityLaunch::default()
        }));
    run_main_loop(&program);
    program
}

fn run_main_loop(program: &DexProgram) {
    program
        .fw()
        .dispatch_pending_main_loop(420, 760, 0)
        .expect("main loop");
}

fn callback_order_and_finishing(program: &DexProgram) -> [i32; 2] {
    let read = |name: &str, type_descriptor: &str| {
        program.read_static_field(&DexFieldId {
            class_descriptor: CLOSING.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        })
    };
    let opened = read("opened", CLOSING).expect("the activity should have opened");
    let is_finishing = test_method("Landroid/app/Activity;", "isFinishing", "Z", &[]);
    match (
        read("order", "I"),
        program.invoke_method(&is_finishing, Some(&test_invocation(vec![opened]))),
    ) {
        (Some(DexValue::Int(order)), Some(DexExecutionResult::Int(finishing))) => {
            [order, finishing]
        }
        other => panic!("unexpected activity state: {other:?}"),
    }
}

// cite: frameworks-base ActivityThread.java#performPauseActivity, performDestroyActivity
// cite: frameworks-base Activity.java#finish, isFinishing, mFinished
#[test]
fn finishing_an_activity_pauses_stops_and_destroys_it_once_after_the_current_code() {
    let program = open_closing_activity(Vec::new(), vec![FINISH]);
    assert_eq!(callback_order_and_finishing(&program), [123, 0]);

    let activity = program.fw().active_activity_receiver().expect("activity");
    program
        .fw()
        .finish_activity(&test_invocation(vec![activity]), 0)
        .expect("finish");
    assert_eq!(callback_order_and_finishing(&program), [123, 1]);

    run_main_loop(&program);
    assert_eq!(callback_order_and_finishing(&program), [123_456, 1]);
}

// cite: frameworks-base ActivityThread.java#handleStartActivity, performResumeActivity, performDestroyActivity
#[test]
fn an_activity_that_finishes_in_on_create_is_destroyed_without_being_started() {
    let program = open_closing_activity(vec![FINISH], Vec::new());
    assert_eq!(callback_order_and_finishing(&program), [16, 1]);
}

fn take_callback_order(program: &DexProgram) -> i32 {
    let [order, _] = callback_order_and_finishing(program);
    let field = DexFieldId {
        class_descriptor: CLOSING.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "order".to_owned(),
    };
    program.write_static_field(&field, DexValue::Int(0));
    order
}

fn start_another_activity(program: &DexProgram) {
    start_another_activity_with_flags(program, 0);
}

fn start_another_activity_with_flags(program: &DexProgram, flags: i32) {
    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    program.write_stored_instance_field(
        &intent,
        &crate::framework::android::content::intent::intent_flags_field(),
        DexValue::Int(flags),
    );
    let component = crate::framework::android::content::intent::allocate_component_name(
        program.fw(),
        "test",
        "test.Closing",
    );
    program.write_stored_instance_field(
        &intent,
        &crate::framework::android::content::intent::intent_component_field(),
        component,
    );
    let launcher = program.fw().active_activity_receiver().expect("launcher");
    program
        .fw()
        .start_activity_for_result(&test_invocation(vec![launcher, intent]), 1)
        .expect("start");
}

fn finish_top_activity(program: &DexProgram) {
    let activity = program.fw().active_activity_receiver().expect("activity");
    program
        .fw()
        .finish_activity(&test_invocation(vec![activity]), 0)
        .expect("finish");
}

// cite: frameworks-base TaskFragment.java#resumeTopActivity, startPausing, completePause
// cite: frameworks-base TransactionExecutorHelper.java#getLifecyclePath
// cite: frameworks-base ActivityResultItem.java#CALL_ACTIVITY_RESULT_BEFORE_RESUME
#[test]
fn a_covered_activity_is_paused_and_stopped_and_gets_its_result_before_it_resumes() {
    let program = open_closing_activity(Vec::new(), Vec::new());
    assert_eq!(take_callback_order(&program), 123);

    start_another_activity(&program);
    assert_eq!(take_callback_order(&program), 0);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 41_235);

    finish_top_activity(&program);
    assert_eq!(take_callback_order(&program), 0);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 4_728_356);
}

// cite: frameworks-base ActivityRecord.java#finishIfPossible
// cite: frameworks-base TaskFragment.java#completePause, resumeTopActivity
#[test]
fn replacing_an_activity_does_not_bring_back_the_one_below_until_the_new_one_closes() {
    for finish_first in [false, true] {
        let program = open_closing_activity(Vec::new(), Vec::new());
        start_another_activity(&program);
        run_main_loop(&program);
        take_callback_order(&program);

        let replaced = program.fw().active_activity_receiver().expect("activity");
        if finish_first {
            finish_top_activity(&program);
            start_another_activity(&program);
        } else {
            start_another_activity(&program);
            finish_top_activity(&program);
        }
        run_main_loop(&program);
        assert_eq!(take_callback_order(&program), 412_356);
        assert_ne!(program.fw().active_activity_receiver(), Some(replaced));

        finish_top_activity(&program);
        run_main_loop(&program);
        assert_eq!(take_callback_order(&program) % 1_000, 356);
    }
}

// cite: frameworks-base ActivityInfo.java#isTranslucentOrFloating
// cite: frameworks-base ActivityRecord.java#makeInvisible, mOccludesParent
#[test]
fn an_activity_under_a_translucent_one_is_paused_but_not_stopped() {
    const THEME_TRANSLUCENT: u32 = 0x0103_000f;
    let mut program = open_closing_activity(Vec::new(), Vec::new());
    program
        .activity_themes
        .insert(CLOSING.to_owned(), THEME_TRANSLUCENT);
    take_callback_order(&program);

    start_another_activity(&program);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 4_123);

    finish_top_activity(&program);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 48_356);
}

// cite: frameworks-base Activity.java#recreate
// cite: frameworks-base ActivityThread.java#handleRelaunchActivityInner
#[test]
fn recreating_an_activity_destroys_it_before_the_new_one_opens() {
    let program = open_closing_activity(Vec::new(), Vec::new());
    take_callback_order(&program);
    let activity = program.fw().active_activity_receiver().expect("activity");

    program
        .fw()
        .recreate_activity(&test_invocation(vec![activity.clone()]));
    assert_eq!(take_callback_order(&program), 0);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 456_123);
    assert_ne!(program.fw().active_activity_receiver(), Some(activity));
}

fn open_signal_activity() -> DexProgram {
    let calling_super = |name: &'static str, parameters, registers| {
        vec![Op::InvokeSuper {
            owner: "Landroid/app/Activity;",
            name,
            return_type: "V",
            parameters,
            registers,
        }]
    };
    let mut on_save = calling_super("onSaveInstanceState", &["Landroid/os/Bundle;"], &[1, 2]);
    on_save.push(Op::SputObject(2, "saved"));
    let program = open_recording_activity(vec![
        TestMethod {
            code: vec![Op::SputObject(2, "restored"), Op::ReturnVoid],
            ..recording_with_bundle("onCreate", 0, Vec::new())
        },
        recording(
            "onUserInteraction",
            1,
            calling_super("onUserInteraction", &[], &[1]),
        ),
        recording(
            "onUserLeaveHint",
            2,
            calling_super("onUserLeaveHint", &[], &[1]),
        ),
        recording("onPause", 3, Vec::new()),
        recording("onStop", 4, Vec::new()),
        recording_with_bundle("onSaveInstanceState", 5, on_save),
        recording("onResume", 6, Vec::new()),
        recording("onPostResume", 7, calling_super("onPostResume", &[], &[1])),
        recording_with_bundle(
            "onRestoreInstanceState",
            8,
            calling_super("onRestoreInstanceState", &["Landroid/os/Bundle;"], &[1, 2]),
        ),
        recording("onStart", 9, Vec::new()),
    ]);
    assert_eq!(take_callback_order(&program), 967);
    program
}

// cite: frameworks-base Activity.java#performUserLeaving, performResume, onPostResume
// cite: frameworks-base ActivityThread.java#handlePauseActivity, callActivityOnStop, callActivityOnSaveInstanceState
// cite: frameworks-base ActivityRecord.java#finishIfPossible
#[test]
fn an_activity_is_told_that_the_user_leaves_and_saves_its_state_only_when_another_one_covers_it() {
    let program = open_signal_activity();

    start_another_activity(&program);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 12_396_745);

    finish_top_activity(&program);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 39_674);
}

// cite: frameworks-base ActivityThread.java#isPreP, callActivityOnStop
// cite: frameworks-base Intent.java#FLAG_ACTIVITY_NO_USER_ACTION
#[test]
fn an_app_from_before_android_p_saves_before_it_stops_and_an_intent_can_deny_a_user_action() {
    const FLAG_ACTIVITY_NO_USER_ACTION: i32 = 0x0004_0000;
    let mut program = open_signal_activity();
    program.target_sdk_version = 27;

    start_another_activity_with_flags(&program, FLAG_ACTIVITY_NO_USER_ACTION);
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 396_754);
}

// cite: frameworks-base ActivityThread.java#handleRelaunchActivityInner, handleStartActivity
// cite: frameworks-base Activity.java#onRestoreInstanceState
#[test]
fn a_recreated_activity_gets_its_saved_state_back() {
    let program = open_signal_activity();
    let read = |name: &str| {
        program.read_static_field(&DexFieldId {
            class_descriptor: CLOSING.to_owned(),
            type_descriptor: "Landroid/os/Bundle;".to_owned(),
            name: name.to_owned(),
        })
    };
    assert_eq!(read("restored"), Some(DexValue::Null));

    let activity = program.fw().active_activity_receiver().expect("activity");
    program
        .fw()
        .recreate_activity(&test_invocation(vec![activity]));
    run_main_loop(&program);
    assert_eq!(take_callback_order(&program), 3_459_867);
    assert!(matches!(read("saved"), Some(DexValue::Object(_))));
    assert_eq!(read("restored"), read("saved"));
}

// cite: frameworks-base Activity.java#onSaveInstanceState, onRestoreInstanceState
// cite: frameworks-base View.java#dispatchSaveInstanceState, dispatchRestoreInstanceState
// cite: frameworks-base ViewGroup.java#dispatchSaveInstanceState
// cite: frameworks-base EditText.java#getFreezesText
// cite: frameworks-base CompoundButton.java#onSaveInstanceState
#[test]
fn new_views_get_back_what_the_saved_ones_with_the_same_id_held() {
    const TEXT: &str = "Ljava/lang/CharSequence;";
    const BUNDLE: &str = "Landroid/os/Bundle;";
    let program = DexProgram::new(Vec::new());
    let vm = program.fw();
    let call = |view: &DexValue, name: &str, parameters: &[&str], arguments: &[DexValue]| {
        vm.call_java_method(view, name, parameters, "V", arguments, 0)
            .expect("setter")
    };
    let read = |view: &DexValue, name: &str, return_type: &str| {
        vm.call_java_method(view, name, &[], return_type, &[], 0)
            .expect("getter")
    };
    let text = |value: &str| DexValue::String(std::rc::Rc::from(value));
    let open_views = || {
        let content = view_reference(ANDROID_CONTENT_VIEW_ID);
        vm.clear_view_group_children(&content);
        let group = program.allocate_object("Landroid/widget/FrameLayout;".to_owned());
        vm.append_view_child(&content, &group);
        [
            (1, "EditText"),
            (2, "TextView"),
            (3, "EditText"),
            (4, "CheckBox"),
            (5, "SeekBar"),
        ]
        .map(|(id, class)| {
            let view = program.allocate_object(format!("Landroid/widget/{class};"));
            call(&view, "setId", &["I"], &[DexValue::Int(id)]);
            vm.append_view_child(&group, &view);
            view
        })
    };
    let activity = program.allocate_object("Landroid/app/Activity;".to_owned());
    vm.push_activity(
        "Landroid/app/Activity;".to_owned(),
        activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );

    let [typed, label, private, ticked, slider] = open_views();
    for view in [&typed, &label, &private] {
        call(view, "setText", &[TEXT], &[text("hello")]);
    }
    call(
        &typed,
        "setSelection",
        &["I", "I"],
        &[DexValue::Int(1), DexValue::Int(3)],
    );
    call(
        &private,
        "setSaveFromParentEnabled",
        &["Z"],
        &[DexValue::Int(0)],
    );
    call(&ticked, "setChecked", &["Z"], &[DexValue::Int(1)]);
    call(&slider, "setProgress", &["I"], &[DexValue::Int(42)]);
    let state = vm.new_java_object(BUNDLE, &[], &[], 0).expect("bundle");
    let state = std::slice::from_ref(&state);
    call(&activity, "onSaveInstanceState", &[BUNDLE], state);

    let [typed, label, private, ticked, slider] = open_views();
    call(&activity, "onRestoreInstanceState", &[BUNDLE], state);
    assert_eq!(read(&typed, "getText", TEXT), text("hello"));
    assert_eq!(read(&typed, "getSelectionStart", "I"), DexValue::Int(1));
    assert_eq!(read(&typed, "getSelectionEnd", "I"), DexValue::Int(3));
    assert_eq!(read(&label, "getText", TEXT), text(""));
    assert_eq!(read(&private, "getText", TEXT), text(""));
    assert_eq!(read(&ticked, "isChecked", "Z"), DexValue::Int(1));
    assert_eq!(read(&slider, "getProgress", "I"), DexValue::Int(42));
}

// cite: frameworks-base PhoneWindow.java#setContentView
// cite: frameworks-base LayoutInflater.java#inflate, parseInclude
#[test]
fn every_inflated_copy_of_a_layout_has_its_own_views() {
    let (screen_layout, included_layout) = (42, 43);
    let program = DexProgram::new(Vec::new());
    let open_screen = || {
        let activity = program.allocate_object("Lcom/example/SettingsActivity;".to_owned());
        program.fw().push_activity(
            "Lcom/example/SettingsActivity;".to_owned(),
            activity.clone(),
            "onCreate(Landroid/os/Bundle;)V".to_owned(),
        );
        (activity, program.fw().claim_window_layout(screen_layout))
    };

    let (_, first) = open_screen();
    let (second_activity, second) = open_screen();
    assert_ne!(first, second);
    assert_eq!(program.fw().claim_window_layout(screen_layout), second);
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .activity_stack
        .pop();
    program.fw().release_activity_layouts(&second_activity);
    assert_eq!(program.fw().layout_reference_for_id(screen_layout), first);

    let include = |tree_root: &str| {
        program
            .fw()
            .claim_included_layout(included_layout, tree_root, None)
    };
    let heading = include("reference:heading");
    let row = include("reference:row");
    assert_ne!(heading, row);
    assert_eq!(include("reference:heading"), heading);
    assert_eq!(include("reference:row"), row);
}

// cite: frameworks-base Activity.java#recreate
// cite: frameworks-base ActivityThread.java#handleRelaunchActivity
#[test]
fn activity_recreate_marks_non_top_activity_deferred_without_popping_stack() {
    let program = DexProgram::new(Vec::new());
    let main_activity = program.allocate_object("Lcom/example/MainActivity;".to_owned());
    let settings_activity = program.allocate_object("Lcom/example/SettingsActivity;".to_owned());
    program.fw().push_activity(
        "Lcom/example/MainActivity;".to_owned(),
        main_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    program.fw().push_activity(
        "Lcom/example/SettingsActivity;".to_owned(),
        settings_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    program
        .fw()
        .recreate_activity(&test_invocation(vec![main_activity]));
    let app = program.runtime.framework.app.borrow();
    assert_eq!(app.activity_stack.len(), 2);
    assert!(app.activity_stack[0].needs_recreate);
    assert!(!app.activity_stack[1].needs_recreate);
    assert_eq!(app.activity_stack[1].receiver, settings_activity);
}

// cite: frameworks-base Paint.java#setARGB, getColor
#[test]
fn builtin_paint_set_argb_packs_the_color_and_alpha() {
    let program = DexProgram::new(Vec::new());
    let paint = program.allocate_object("Landroid/graphics/Paint;".to_owned());
    let call = |class: &str, name: &str, ret: &str, params: &[&str], args: Vec<DexValue>| {
        program.invoke_method(
            &test_method(class, name, ret, params),
            Some(&test_invocation(args)),
        )
    };
    assert_eq!(
        call(
            "Landroid/graphics/Paint;",
            "setARGB",
            "V",
            &["I", "I", "I", "I"],
            vec![
                paint.clone(),
                DexValue::Int(0x80),
                DexValue::Int(0x11),
                DexValue::Int(0x22),
                DexValue::Int(0x33)
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        call(
            "Landroid/graphics/Paint;",
            "getColor",
            "I",
            &[],
            vec![paint]
        ),
        Some(DexExecutionResult::Int(0x8011_2233_u32 as i32))
    );
}

// cite: frameworks-base Display.java#getMetrics, DisplayMetrics.java#setToDefaults
#[test]
fn builtin_display_get_metrics_copies_the_system_metrics() {
    let program = DexProgram::new(Vec::new());
    let metrics = program.allocate_object("Landroid/util/DisplayMetrics;".to_owned());
    let display = DexValue::Reference(std::rc::Rc::from("Landroid/view/Display;.bootstrap"));
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Landroid/view/Display;",
                "getMetrics",
                "V",
                &["Landroid/util/DisplayMetrics;"]
            ),
            Some(&test_invocation(vec![display, metrics.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    let width = DexFieldId {
        class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "widthPixels".to_owned(),
    };
    let system = DexValue::Reference(std::rc::Rc::from("Landroid/util/DisplayMetrics;.bootstrap"));
    assert_eq!(
        program.read_stored_instance_field(&metrics, &width),
        program.read_bootstrap_instance_field(&system, &width)
    );
    assert_ne!(
        program.read_stored_instance_field(&metrics, &width),
        Some(DexValue::Int(0))
    );
}
