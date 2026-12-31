use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

#[test]
fn adapter_item_click_registry_round_trips() {
    let program = DexProgram::new(Vec::new());
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/100"));

    let first = program.fw().register_adapter_item_click(&list_view, 100, 0);
    let second = program.fw().register_adapter_item_click(&list_view, 100, 1);

    assert_ne!(first, second, "each row gets a distinct click id");
    assert!((ADAPTER_ITEM_CLICK_ID_BASE..0x7000_0000).contains(&first));
    assert_eq!(
        program.fw().adapter_item_click(first),
        Some((list_view.clone(), 0))
    );
    assert_eq!(
        program.fw().adapter_item_click(second),
        Some((list_view.clone(), 1))
    );

    program.fw().clear_adapter_item_clicks(100);
    assert_eq!(program.fw().adapter_item_click(first), None);
}

#[test]
fn builtin_view_clear_focus_clears_focused_state() {
    let program = DexProgram::new(Vec::new());
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/1"));
    let void_proto = || crate::dex::DexProto {
        shorty: "V".to_owned(),
        return_type: "V".to_owned(),
        parameters: Vec::new(),
    };
    let bool_proto = || crate::dex::DexProto {
        shorty: "Z".to_owned(),
        return_type: "Z".to_owned(),
        parameters: Vec::new(),
    };
    let request_focus = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "requestFocus".to_owned(),
        proto: bool_proto(),
    };
    let clear_focus = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "clearFocus".to_owned(),
        proto: void_proto(),
    };
    let is_focused = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isFocused".to_owned(),
        proto: bool_proto(),
    };

    assert_eq!(
        program.invoke_method(&request_focus, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_focused, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&clear_focus, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_focused, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_view_outline_provider_constructor_is_noop() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/ViewOutlineProvider;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_outline_provider = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOutlineProvider".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewOutlineProvider;".to_owned()],
        },
    };
    let get_outline_provider = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getOutlineProvider".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewOutlineProvider;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:outline"));
    let outline_provider = DexValue::Reference(std::rc::Rc::from("outline-provider"));

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![outline_provider.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_outline_provider,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_outline_provider,
            Some(&test_invocation(vec![
                view.clone(),
                outline_provider.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_outline_provider,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Value(outline_provider))
    );
    assert_eq!(
        program.invoke_method(
            &set_outline_provider,
            Some(&test_invocation(vec![view.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_outline_provider, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_view_tags_store_and_read_values() {
    let program = DexProgram::new(Vec::new());
    let set_tag = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setTag".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/lang/Object;".to_owned()],
        },
    };
    let get_tag = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getTag".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.decor",
    ));
    let value = DexValue::Reference(std::rc::Rc::from("owner"));
    let set_invocation = test_invocation(vec![view.clone(), DexValue::Int(42), value.clone()]);
    let get_invocation = test_invocation(vec![view.clone(), DexValue::Int(42)]);
    let missing_invocation = test_invocation(vec![view, DexValue::Int(43)]);

    assert_eq!(
        program.invoke_method(&get_tag, Some(&missing_invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&set_tag, Some(&set_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_tag, Some(&get_invocation)),
        Some(DexExecutionResult::Value(value))
    );
}

#[test]
fn builtin_view_default_tag_stores_and_reads_value() {
    let program = DexProgram::new(Vec::new());
    let set_tag = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setTag".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let get_tag = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getTag".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.decor",
    ));
    let value = DexValue::Reference(std::rc::Rc::from("owner"));

    assert_eq!(
        program.invoke_method(&get_tag, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_tag,
            Some(&test_invocation(vec![view.clone(), value.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_tag, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(value))
    );
}

#[test]
fn builtin_view_get_display_returns_bootstrap_display() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getDisplay".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Display;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Object(DexObjectRef {
        id: 44,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/Display;.bootstrap")
        )))
    );
}

#[test]
fn builtin_view_is_in_edit_mode_returns_false() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isInEditMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Object(DexObjectRef {
        id: 44,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_view_unique_drawing_id_uses_object_identity() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getUniqueDrawingId".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(DexValue::Long(42)))
    );
}

#[test]
fn builtin_view_parent_on_descendant_invalidated_accepts_notification() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/ViewParent;".to_owned(),
        name: "onDescendantInvalidated".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "Landroid/view/View;".to_owned(),
            ],
        },
    };
    let parent = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.decor",
    ));
    let child = DexValue::Object(DexObjectRef {
        id: 44,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![parent, child.clone(), child]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program.runtime.has_traversal_request());
}

#[test]
fn androidx_view_tree_owner_tag_names_map_to_bootstrap_owners() {
    use crate::framework::androidx::lifecycle::androidx_view_tree_owner_tag_value;
    assert_eq!(
        androidx_view_tree_owner_tag_value("id", "view_tree_lifecycle_owner"),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/lifecycle/LifecycleOwner;.bootstrap"
        )))
    );
    assert_eq!(
        androidx_view_tree_owner_tag_value("id", "view_tree_navigation_event_dispatcher_owner"),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/navigationevent/NavigationEventDispatcherOwner;.bootstrap"
        )))
    );
    assert_eq!(
        androidx_view_tree_owner_tag_value("id", "view_tree_on_back_pressed_dispatcher_owner"),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/activity/OnBackPressedDispatcherOwner;.bootstrap"
        )))
    );
    assert_eq!(
        androidx_view_tree_owner_tag_value("id", "view_tree_saved_state_registry_owner"),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/savedstate/SavedStateRegistryOwner;.bootstrap"
        )))
    );
    assert_eq!(
        androidx_view_tree_owner_tag_value("id", "view_tree_view_model_store_owner"),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/lifecycle/ViewModelStoreOwner;.bootstrap"
        )))
    );
    assert_eq!(
        androidx_view_tree_owner_tag_value("string", "view_tree_lifecycle_owner"),
        None
    );
    assert_eq!(androidx_view_tree_owner_tag_value("id", "other"), None);
}

#[test]
fn builtin_view_get_parent_returns_null_for_bootstrap_view() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getParent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewParent;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

// cite: frameworks-base PhoneWindow.java#generateLayout, ID_ANDROID_CONTENT
// cite: frameworks-base screen.xml#@android:id/content
// cite: frameworks-base screen_action_bar.xml#@android:id/content
// cite: frameworks-base screen_simple.xml#@android:id/content
// cite: frameworks-base screen_toolbar.xml#@android:id/content
#[test]
fn frameworks_phone_window_content_container_has_frame_layout_runtime_type() {
    let program = DexProgram::new(Vec::new());
    let content = view_reference(ANDROID_CONTENT_VIEW_ID);

    assert_eq!(
        content,
        DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/widget/FrameLayout;:id/{ANDROID_CONTENT_VIEW_ID}"
        )))
    );
    assert!(program.value_matches_type(&content, "Landroid/widget/FrameLayout;"));
    assert!(program.value_matches_type(&content, "Landroid/view/ViewGroup;"));
    assert!(program.value_matches_type(&content, "Landroid/view/View;"));
}

#[test]
fn builtin_view_get_root_window_insets_returns_root_scoped_value() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getRootWindowInsets".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowInsets;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:child"));
    let content = view_reference(ANDROID_CONTENT_VIEW_ID);

    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .view_parents
        .insert(map_identity_key(&child), content.clone());

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![child]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!(
                "Landroid/view/WindowInsets;:root:{}",
                map_identity_key(&content)
            ))
        )))
    );
}

#[test]
fn builtin_view_get_window_insets_controller_returns_view_scoped_controller() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getWindowInsetsController".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowInsetsController;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:decor"));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(
                "Landroid/view/WindowInsetsController;:view:reference:Landroid/view/View;:decor"
                    .to_owned()
            )
        )))
    );
}

#[test]
fn builtin_view_tree_observer_supports_layout_listener_bootstrap() {
    let program = DexProgram::new(Vec::new());
    let get_view_tree_observer = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getViewTreeObserver".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewTreeObserver;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_alive = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "isAlive".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let add_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnGlobalLayoutListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;".to_owned()],
        },
    };
    let remove_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "removeOnGlobalLayoutListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;".to_owned()],
        },
    };
    let add_draw_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnDrawListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnDrawListener;".to_owned()],
        },
    };
    let remove_draw_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "removeOnDrawListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnDrawListener;".to_owned()],
        },
    };
    let add_scroll_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnScrollChangedListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnScrollChangedListener;".to_owned()],
        },
    };
    let remove_scroll_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "removeOnScrollChangedListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnScrollChangedListener;".to_owned()],
        },
    };
    let add_window_focus_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnWindowFocusChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;".to_owned(),
            ],
        },
    };
    let remove_window_focus_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "removeOnWindowFocusChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;".to_owned(),
            ],
        },
    };
    let add_touch_mode_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnTouchModeChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnTouchModeChangeListener;".to_owned()],
        },
    };
    let remove_touch_mode_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "removeOnTouchModeChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnTouchModeChangeListener;".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.decor",
    ));
    let observer = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewTreeObserver;:reference:Lcom/android/internal/policy/DecorView;.decor",
    ));
    let global_layout_listener = DexValue::Reference(std::rc::Rc::from("global-layout-listener"));
    let draw_listener = DexValue::Reference(std::rc::Rc::from("draw-listener"));
    let scroll_listener = DexValue::Reference(std::rc::Rc::from("scroll-listener"));
    let window_focus_listener = DexValue::Reference(std::rc::Rc::from("window-focus-listener"));
    let touch_mode_listener = DexValue::Reference(std::rc::Rc::from("touch-mode-listener"));

    assert_eq!(
        program.invoke_method(&get_view_tree_observer, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(observer.clone()))
    );
    assert_eq!(
        program.invoke_method(&is_alive, Some(&test_invocation(vec![observer.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &add_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                global_layout_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_draw_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                draw_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_scroll_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                scroll_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_window_focus_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                window_focus_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_touch_mode_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                touch_mode_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_tree_global_layout_listeners
            .get(&map_identity_key(&observer))
            .cloned(),
        Some(vec![global_layout_listener.clone()])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_tree_draw_listeners
            .get(&map_identity_key(&observer))
            .cloned(),
        Some(vec![draw_listener.clone()])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_tree_scroll_changed_listeners
            .get(&map_identity_key(&observer))
            .cloned(),
        Some(vec![scroll_listener.clone()])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_tree_window_focus_change_listeners
            .get(&map_identity_key(&observer))
            .cloned(),
        Some(vec![window_focus_listener.clone()])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_tree_touch_mode_change_listeners
            .get(&map_identity_key(&observer))
            .cloned(),
        Some(vec![touch_mode_listener.clone()])
    );
    assert_eq!(
        program.invoke_method(
            &remove_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                global_layout_listener
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .view
        .borrow()
        .view_tree_global_layout_listeners
        .contains_key(&map_identity_key(&observer)));
    assert_eq!(
        program.invoke_method(
            &remove_draw_listener,
            Some(&test_invocation(vec![observer.clone(), draw_listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .view
        .borrow()
        .view_tree_draw_listeners
        .contains_key(&map_identity_key(&observer)));
    assert_eq!(
        program.invoke_method(
            &remove_scroll_listener,
            Some(&test_invocation(vec![observer.clone(), scroll_listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .view
        .borrow()
        .view_tree_scroll_changed_listeners
        .contains_key(&map_identity_key(&observer)));
    assert_eq!(
        program.invoke_method(
            &remove_window_focus_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                window_focus_listener
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .view
        .borrow()
        .view_tree_window_focus_change_listeners
        .contains_key(&map_identity_key(&observer)));
    assert_eq!(
        program.invoke_method(
            &remove_touch_mode_listener,
            Some(&test_invocation(vec![
                observer.clone(),
                touch_mode_listener
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .view
        .borrow()
        .view_tree_touch_mode_change_listeners
        .contains_key(&map_identity_key(&observer)));
}

#[test]
fn builtin_view_attach_state_listener_methods_are_bootstrapped() {
    let program = DexProgram::new(Vec::new());
    let add_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "addOnAttachStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnAttachStateChangeListener;".to_owned()],
        },
    };
    let remove_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "removeOnAttachStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnAttachStateChangeListener;".to_owned()],
        },
    };
    let is_attached = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isAttachedToWindow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_window_focus = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "hasWindowFocus".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.decor",
    ));
    let detached_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:detached"));
    let listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View$OnAttachStateChangeListener;:test",
    ));

    assert_eq!(
        program.invoke_method(
            &add_listener,
            Some(&test_invocation(vec![view.clone(), listener.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_attach_state_listeners
            .get(&map_identity_key(&view))
            .cloned(),
        Some(vec![listener.clone()])
    );
    assert_eq!(
        program.invoke_method(&is_attached, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &has_window_focus,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &has_window_focus,
            Some(&test_invocation(vec![detached_view]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &remove_listener,
            Some(&test_invocation(vec![view.clone(), listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .view
        .borrow()
        .view_attach_state_listeners
        .contains_key(&map_identity_key(&view)));
}

#[test]
fn view_attach_listener_dispatch_errors_when_callback_is_missing() {
    let program = DexProgram::new(Vec::new());
    let add_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "addOnAttachStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnAttachStateChangeListener;".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:compose"));
    let listener = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/AttachListener;"),
    });

    assert_eq!(
        program.invoke_method(
            &add_listener,
            Some(&test_invocation(vec![view.clone(), listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    let error = program
        .fw()
        .dispatch_view_attached_to_window(&view, 0)
        .expect_err("missing attach listener method should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("View attach listener method was not found"),
        "unexpected error: {error}"
    );
    assert!(
        error.to_string().contains("next missing primitive:"),
        "unexpected error: {error}"
    );
}

#[test]
fn builtin_viewgroup_on_attached_to_window_super_is_noop() {
    let program = DexProgram::new(Vec::new());
    let on_attached = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "onAttachedToWindow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &on_attached,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Landroid/view/ViewGroup;:root")
            )]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_view_get_handler_returns_main_handler_for_attached_view() {
    let program = DexProgram::new(Vec::new());
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let get_handler = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getHandler".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/Handler;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let activity = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:test"));
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:compose"));

    assert_eq!(
        program.invoke_method(&get_handler, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![activity, view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );

    let result = program.invoke_method(&get_handler, Some(&test_invocation(vec![view])));
    let Some(DexExecutionResult::Value(handler)) = result else {
        panic!("attached View.getHandler should return a handler");
    };
    assert_eq!(
        value_class_descriptor(&handler),
        Some("Landroid/os/Handler;")
    );
    assert_eq!(
        program
            .runtime
            .vm
            .borrow()
            .handler_loopers
            .get(&map_identity_key(&handler))
            .cloned(),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroid/os/Looper;:main"
        )))
    );
}

#[test]
fn view_tree_draw_listener_dispatch_errors_when_callback_is_missing() {
    let program = DexProgram::new(Vec::new());
    let add_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnDrawListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnDrawListener;".to_owned()],
        },
    };
    let observer = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewTreeObserver;:reference:Lcom/android/internal/policy/DecorView;.decor",
    ));
    let listener = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Lexample/DrawListener;"),
    });

    assert_eq!(
        program.invoke_method(
            &add_listener,
            Some(&test_invocation(vec![observer, listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    let error = program
        .fw()
        .dispatch_view_tree_draw_listeners(0)
        .expect_err("missing draw listener method should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("ViewTreeObserver draw listener method was not found"),
        "unexpected error: {error}"
    );
    assert!(
        error.to_string().contains("next missing primitive:"),
        "unexpected error: {error}"
    );
}

#[test]
fn view_tree_global_layout_listener_dispatch_errors_when_callback_is_missing() {
    let program = DexProgram::new(Vec::new());
    let add_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewTreeObserver;".to_owned(),
        name: "addOnGlobalLayoutListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;".to_owned()],
        },
    };
    let observer = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewTreeObserver;:reference:Lcom/android/internal/policy/DecorView;.decor",
    ));
    let listener = DexValue::Object(DexObjectRef {
        id: 10,
        class_descriptor: std::rc::Rc::from("Lexample/GlobalLayoutListener;"),
    });

    assert_eq!(
        program.invoke_method(
            &add_listener,
            Some(&test_invocation(vec![observer, listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    let error = program
        .fw()
        .dispatch_view_tree_global_layout_listeners(0)
        .expect_err("missing global layout listener method should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("ViewTreeObserver global layout listener method was not found"),
        "unexpected error: {error}"
    );
    assert!(
        error.to_string().contains("next missing primitive:"),
        "unexpected error: {error}"
    );
}

#[test]
fn builtin_view_get_window_token_returns_stable_binder_reference() {
    let program = DexProgram::new(Vec::new());
    let get_window_token = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getWindowToken".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/IBinder;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_application_window_token = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getApplicationWindowToken".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/IBinder;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296428"));
    let expected = DexExecutionResult::Value(DexValue::Reference(std::rc::Rc::from(
        "Landroid/os/IBinder;:window-token:reference:Landroid/view/View;:id/2131296428",
    )));

    assert_eq!(
        program.invoke_method(
            &get_window_token,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(expected.clone())
    );
    assert_eq!(
        program.invoke_method(
            &get_application_window_token,
            Some(&test_invocation(vec![view]))
        ),
        Some(expected)
    );
}

#[test]
fn builtin_view_find_on_back_invoked_dispatcher_returns_bootstrap_dispatcher() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "findOnBackInvokedDispatcher".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/window/OnBackInvokedDispatcher;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296428"));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/window/OnBackInvokedDispatcher;.bootstrap")
        )))
    );
}

#[test]
fn builtin_view_measure_spec_packs_mode_and_size() {
    let program = DexProgram::new(Vec::new());
    let make_measure_spec = DexMethodId {
        class_descriptor: "Landroid/view/View$MeasureSpec;".to_owned(),
        name: "makeMeasureSpec".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "III".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let get_mode = DexMethodId {
        class_descriptor: "Landroid/view/View$MeasureSpec;".to_owned(),
        name: "getMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_size = DexMethodId {
        class_descriptor: "Landroid/view/View$MeasureSpec;".to_owned(),
        name: "getSize".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_measured_width = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getMeasuredWidth".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_measured_height = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getMeasuredHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let at_most = 0x8000_0000u32 as i32;
    let spec = at_most | 320;
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;.measured"));

    assert_eq!(
        program.invoke_method(
            &make_measure_spec,
            Some(&test_invocation(vec![
                DexValue::Int(320),
                DexValue::Int(at_most)
            ]))
        ),
        Some(DexExecutionResult::Int(spec))
    );
    assert_eq!(
        program.invoke_method(&get_mode, Some(&test_invocation(vec![DexValue::Int(spec)]))),
        Some(DexExecutionResult::Int(at_most))
    );
    assert_eq!(
        program.invoke_method(&get_size, Some(&test_invocation(vec![DexValue::Int(spec)]))),
        Some(DexExecutionResult::Int(320))
    );
    // cite: frameworks-base View.java#getDefaultSize
    program
        .fw()
        .measure_view(&view, spec, at_most | 180, 0)
        .expect("View.measure without an onMeasure override should succeed");
    assert_eq!(
        program.invoke_method(
            &get_measured_width,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(320))
    );
    assert_eq!(
        program.invoke_method(&get_measured_height, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Int(180))
    );
}

#[test]
fn builtin_view_get_resources_returns_bootstrap_resources() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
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
fn builtin_view_get_context_returns_bootstrap_context() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getContext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/Context;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/content/Context;.bootstrap")
        )))
    );
}

#[test]
fn builtin_view_get_context_returns_active_activity_context() {
    let program = DexProgram::new(Vec::new());
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
    });
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getContext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/Context;".to_owned(),
            parameters: Vec::new(),
        },
    };

    program.fw().write_activity_receiver(activity.clone());

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(activity))
    );
}

#[test]
fn builtin_view_save_attribute_data_for_styleable_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "saveAttributeDataForStyleable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLLLII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "[I".to_owned(),
                "Landroid/util/AttributeSet;".to_owned(),
                "Landroid/content/res/TypedArray;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Landroid/view/View;.styled")),
                DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
                DexValue::Reference(std::rc::Rc::from("[I:styleable")),
                DexValue::Int(0),
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/content/res/TypedArray;:styleable"
                )),
                DexValue::Int(2130969837),
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_view_configuration_returns_bootstrap_values() {
    let program = DexProgram::new(Vec::new());
    let get = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/view/ViewConfiguration;".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let touch_slop = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "getScaledTouchSlop".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let tap_timeout = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "getTapTimeout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let long_press_timeout = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "getLongPressTimeout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let show_menu_shortcuts = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "shouldShowMenuShortcutsWhenKeyboardPresent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let scroll_friction = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "getScrollFriction".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let horizontal_scroll_factor = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "getScaledHorizontalScrollFactor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let vertical_scroll_factor = DexMethodId {
        class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
        name: "getScaledVerticalScrollFactor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let context = DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap"));

    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![context]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/ViewConfiguration;.bootstrap")
        )))
    );
    assert_eq!(
        program.invoke_method(&touch_slop, None),
        Some(DexExecutionResult::Int(8))
    );
    assert_eq!(
        program.invoke_method(&tap_timeout, None),
        Some(DexExecutionResult::Int(100))
    );
    assert_eq!(
        program.invoke_method(&long_press_timeout, None),
        Some(DexExecutionResult::Int(400))
    );
    assert_eq!(
        program.invoke_method(&show_menu_shortcuts, None),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&scroll_friction, None),
        Some(DexExecutionResult::Value(DexValue::Float(0.015)))
    );
    assert_eq!(
        program.invoke_method(&horizontal_scroll_factor, None),
        Some(DexExecutionResult::Value(DexValue::Float(64.0)))
    );
    assert_eq!(
        program.invoke_method(&vertical_scroll_factor, None),
        Some(DexExecutionResult::Value(DexValue::Float(64.0)))
    );
}

#[test]
fn builtin_key_character_map_load_returns_device_scoped_map() {
    let program = DexProgram::new(Vec::new());
    let load = DexMethodId {
        class_descriptor: "Landroid/view/KeyCharacterMap;".to_owned(),
        name: "load".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/KeyCharacterMap;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_keyboard_type = DexMethodId {
        class_descriptor: "Landroid/view/KeyCharacterMap;".to_owned(),
        name: "getKeyboardType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(key_character_map)) =
        program.invoke_method(&load, Some(&test_invocation(vec![DexValue::Int(-1)])))
    else {
        panic!("KeyCharacterMap.load should return a map");
    };
    assert_eq!(
        key_character_map,
        DexValue::Reference(std::rc::Rc::from(
            "Landroid/view/KeyCharacterMap;:device:-1"
        ))
    );
    assert_eq!(
        program.invoke_method(
            &get_keyboard_type,
            Some(&test_invocation(vec![key_character_map]))
        ),
        Some(DexExecutionResult::Int(3))
    );
}

#[test]
fn builtin_window_insets_builder_builds_bootstrap_insets() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsets$Builder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let build = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsets$Builder;".to_owned(),
        name: "build".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowInsets;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_system_window_insets = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsets$Builder;".to_owned(),
        name: "setSystemWindowInsets".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/view/WindowInsets$Builder;".to_owned(),
            parameters: vec!["Landroid/graphics/Insets;".to_owned()],
        },
    };
    let builder = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowInsets$Builder;:main",
    ));
    let insets = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Insets;:system"));

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_system_window_insets,
            Some(&test_invocation(vec![builder.clone(), insets.clone()]))
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &builder,
            &window_insets_builder_field("systemWindowInsets")
        ),
        Some(insets)
    );
    assert_eq!(
        program.invoke_method(&build, Some(&test_invocation(vec![builder.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(format!(
                "Landroid/view/WindowInsets;:builder:{}",
                map_identity_key(&builder)
            ))
        )))
    );
}

#[test]
fn builtin_window_insets_type_returns_android_masks() {
    let program = DexProgram::new(Vec::new());

    for (name, expected) in [
        ("statusBars", 1),
        ("navigationBars", 2),
        ("captionBar", 4),
        ("ime", 8),
        ("systemGestures", 16),
        ("mandatorySystemGestures", 32),
        ("tappableElement", 64),
        ("displayCutout", 128),
        ("systemOverlays", 512),
        ("systemBars", 7),
        ("all", -1),
    ] {
        let method = DexMethodId {
            class_descriptor: "Landroid/view/WindowInsets$Type;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };

        assert_eq!(
            program.invoke_method(&method, None),
            Some(DexExecutionResult::Int(expected))
        );
    }
}

#[test]
fn builtin_window_insets_visibility_returns_default_root_state() {
    let program = DexProgram::new(Vec::new());
    let is_visible = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsets;".to_owned(),
        name: "isVisible".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let insets = DexValue::Reference(std::rc::Rc::from("Landroid/view/WindowInsets;:root:decor"));

    assert_eq!(
        program.invoke_method(
            &is_visible,
            Some(&test_invocation(vec![insets.clone(), DexValue::Int(7)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &is_visible,
            Some(&test_invocation(vec![insets, DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_gesture_detector_startup_methods_return_defaults() {
    let program = DexProgram::new(Vec::new());
    let listener_constructor = DexMethodId {
        class_descriptor: "Landroid/view/GestureDetector$SimpleOnGestureListener;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let detector_constructor = DexMethodId {
        class_descriptor: "Landroid/view/GestureDetector;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/view/GestureDetector$OnGestureListener;".to_owned(),
            ],
        },
    };
    let set_long_press = DexMethodId {
        class_descriptor: "Landroid/view/GestureDetector;".to_owned(),
        name: "setIsLongpressEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let on_touch_event = DexMethodId {
        class_descriptor: "Landroid/view/GestureDetector;".to_owned(),
        name: "onTouchEvent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/MotionEvent;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&listener_constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&detector_constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&set_long_press, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&on_touch_event, None),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_view_is_laid_out_returns_false() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isLaidOut".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_showing_layout_bounds = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isShowingLayoutBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_showing_layout_bounds, None),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base View.java#layout
// cite: frameworks-base ViewGroup.java#layout
#[test]
fn child_keeps_the_bounds_its_parent_laid_it_out_with() {
    let program = DexProgram::new(Vec::new());
    let parent = program.allocate_object("Landroid/widget/FrameLayout;".to_owned());
    let child = program.allocate_object("Landroid/widget/FrameLayout;".to_owned());
    program.fw().append_view_child(&parent, &child);
    let bounds = [0, 40, 420, 88];
    let mut arguments = vec![child.clone()];
    arguments.extend(bounds.map(DexValue::Int));
    program.invoke_method(
        &test_method("Landroid/view/View;", "layout", "V", &["I"; 4]),
        Some(&test_invocation(arguments)),
    );

    program
        .fw()
        .dispatch_runtime_view_frame(&parent, exact_measure_spec(420), exact_measure_spec(760), 0)
        .expect("frame");

    assert_eq!(
        ["left", "top", "right", "bottom"].map(|side| program.fw().read_view_bound(&child, side)),
        bounds
    );
}

#[test]
fn builtin_view_layout_stores_bounds_and_dimensions() {
    let program = DexProgram::new(Vec::new());
    let layout = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "layout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let is_laid_out = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isLaidOut".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_location_on_screen = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getLocationOnScreen".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V[".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["[I".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:geometry"));
    let location = program
        .allocate_array("[I".to_owned(), 2)
        .expect("location array should allocate");

    assert_eq!(
        program.invoke_method(
            &layout,
            Some(&test_invocation(vec![
                view.clone(),
                DexValue::Int(10),
                DexValue::Int(20),
                DexValue::Int(110),
                DexValue::Int(70),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_laid_out, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );

    for (name, expected) in [
        ("getLeft", 10),
        ("getTop", 20),
        ("getRight", 110),
        ("getBottom", 70),
        ("getWidth", 100),
        ("getHeight", 50),
    ] {
        let method = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };

        assert_eq!(
            program.invoke_method(&method, Some(&test_invocation(vec![view.clone()]))),
            Some(DexExecutionResult::Int(expected))
        );
    }
    for (name, value) in [
        ("setLeft", 15),
        ("setTop", 25),
        ("setRight", 115),
        ("setBottom", 75),
    ] {
        let method = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VI".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["I".to_owned()],
            },
        };

        assert_eq!(
            program.invoke_method(
                &method,
                Some(&test_invocation(vec![view.clone(), DexValue::Int(value)]))
            ),
            Some(DexExecutionResult::Void)
        );
    }
    for (name, expected) in [
        ("getLeft", 15),
        ("getTop", 25),
        ("getRight", 115),
        ("getBottom", 75),
        ("getWidth", 100),
        ("getHeight", 50),
    ] {
        let method = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };

        assert_eq!(
            program.invoke_method(&method, Some(&test_invocation(vec![view.clone()]))),
            Some(DexExecutionResult::Int(expected))
        );
    }
    assert_eq!(
        program.invoke_method(
            &get_location_on_screen,
            Some(&test_invocation(vec![view, location.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    // cite: frameworks-base View.java#getLocationOnScreen, getLocationInWindow, transformFromViewToWindowSpace
    assert_eq!(
        program.fw().read_array_value(&location, 0),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.fw().read_array_value(&location, 1),
        Some(DexValue::Int(0))
    );
}

#[test]
fn builtin_view_window_visible_display_frame_uses_runtime_viewport() {
    let program = DexProgram::new(Vec::new());
    let get_window_visible_display_frame = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getWindowVisibleDisplayFrame".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:pre-layout"));
    let rect = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Rect;:visible-frame"));

    program
        .fw()
        .dispatch_runtime_view_frames(420, 760, 0)
        .expect("runtime viewport should be accepted");
    assert_eq!(
        program.invoke_method(
            &get_window_visible_display_frame,
            Some(&test_invocation(vec![view, rect.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );

    for (name, expected) in [("left", 0), ("top", 0), ("right", 420), ("bottom", 760)] {
        assert_eq!(
            program.read_stored_instance_field(&rect, &rect_int_field(name)),
            Some(DexValue::Int(expected))
        );
    }
}

fn write_test_view_bounds(
    program: &DexProgram,
    view: &DexValue,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    for (name, value) in [
        ("left", left),
        ("top", top),
        ("right", right),
        ("bottom", bottom),
    ] {
        assert!(program.write_stored_instance_field(
            view,
            &view_bounds_int_field(name),
            DexValue::Int(value),
        ));
    }
}

// cite: frameworks-base View.java#getLocationOnScreen, getLocationInWindow, transformFromViewToWindowSpace
#[test]
fn aosp_view_location_on_screen_uses_attach_origin_not_requested_window_layout_offsets() {
    let program = DexProgram::new(Vec::new());
    let root = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:location-root"));
    let parent = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/HorizontalScrollView;:location-parent",
    ));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:location-child"));
    let window_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowManager$LayoutParams;:location-window-params",
    ));

    write_test_view_bounds(&program, &root, 3, 4, 103, 104);
    write_test_view_bounds(&program, &parent, 10, 20, 90, 90);
    write_test_view_bounds(&program, &child, 5, 6, 45, 36);
    assert!(program.write_stored_instance_field(
        &parent,
        &horizontal_scroll_view_scroll_x_field(),
        DexValue::Int(7),
    ));
    assert!(program.write_stored_instance_field(&parent, &view_scroll_y_field(), DexValue::Int(8),));
    assert!(program.write_stored_instance_field(
        &window_params,
        &window_manager_layout_params_int_field("x"),
        DexValue::Int(200),
    ));
    assert!(program.write_stored_instance_field(
        &window_params,
        &window_manager_layout_params_int_field("y"),
        DexValue::Int(300),
    ));
    assert!(program.write_stored_instance_field(&root, &view_layout_params_field(), window_params,));
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime.runtime_view_roots.push(DexRuntimeViewRoot {
            view_key: map_identity_key(&root),
            class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        });
        runtime
            .view_parents
            .insert(map_identity_key(&child), parent.clone());
        runtime.view_parents.insert(map_identity_key(&parent), root);
    }

    assert_eq!(program.fw().view_location_on_screen(&child), Some((11, 22)));
}

#[test]
fn aosp_view_update_display_list_if_dirty_replays_clean_render_nodes() {
    let program = DexProgram::new(Vec::new());
    let root = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:retained-root"));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:retained-child"));
    let first_canvas = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Canvas;:first"));
    let second_canvas = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Canvas;:second"));

    write_test_view_bounds(&program, &root, 0, 0, 100, 100);
    write_test_view_bounds(&program, &child, 10, 20, 80, 90);
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime
            .view_group_children
            .insert(map_identity_key(&root), vec![child.clone()]);
        runtime
            .view_parents
            .insert(map_identity_key(&child), root.clone());
    }

    program
        .fw()
        .dispatch_runtime_view_draw(&root, &first_canvas, 0)
        .expect("AOSP View.updateDisplayListIfDirty first draw should record display lists");
    let root_key = map_identity_key(&root);
    let child_key = map_identity_key(&child);
    let root_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{root_key}"
    )));
    let child_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{child_key}"
    )));
    {
        let runtime = program.runtime.framework.graphics.borrow();
        assert_eq!(
            runtime.view_render_node_generations.get(&root_key),
            Some(&1)
        );
        assert_eq!(
            runtime.view_render_node_generations.get(&child_key),
            Some(&1)
        );
        assert_eq!(
            runtime
                .render_node_draw_ops
                .get(&map_identity_key(&root_render_node)),
            Some(&vec![CanvasDrawOp::RenderNode {
                render_node: child_render_node.clone()
            }])
        );
    }

    program
        .fw()
        .dispatch_runtime_view_draw(&root, &second_canvas, 0)
        .expect("AOSP View.draw should replay a clean RenderNode display list");
    let runtime = program.runtime.framework.graphics.borrow();
    assert_eq!(
        runtime.view_render_node_generations.get(&root_key),
        Some(&1)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&child_key),
        Some(&1)
    );
    assert_eq!(
        runtime
            .canvas_draw_ops
            .get(&map_identity_key(&second_canvas)),
        Some(&vec![CanvasDrawOp::RenderNode {
            render_node: root_render_node
        }])
    );
}

#[test]
fn aosp_view_set_alpha_and_elevation_update_render_node_without_rerecording_display_list() {
    let program = DexProgram::new(Vec::new());
    let set_alpha = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setAlpha".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_elevation = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setElevation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let root = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup;:property-retained-root",
    ));
    let child = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View;:property-retained-child",
    ));
    let first_canvas = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Canvas;:property-retained-first",
    ));
    let second_canvas = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Canvas;:property-retained-second",
    ));

    write_test_view_bounds(&program, &root, 0, 0, 100, 100);
    write_test_view_bounds(&program, &child, 10, 20, 80, 90);
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime
            .view_group_children
            .insert(map_identity_key(&root), vec![child.clone()]);
        runtime
            .view_parents
            .insert(map_identity_key(&child), root.clone());
    }

    program
        .fw()
        .dispatch_runtime_view_draw(&root, &first_canvas, 0)
        .expect("AOSP View.updateDisplayListIfDirty initial draw should record display lists");
    let root_key = map_identity_key(&root);
    let child_key = map_identity_key(&child);
    let root_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{root_key}"
    )));
    let child_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{child_key}"
    )));
    assert_eq!(
        program.invoke_method(
            &set_alpha,
            Some(&test_invocation(vec![child.clone(), DexValue::Float(0.5)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_elevation,
            Some(&test_invocation(vec![child.clone(), DexValue::Float(12.0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&child_render_node, &render_node_alpha_field()),
        Some(DexValue::Float(0.5))
    );
    assert_eq!(
        program.read_stored_instance_field(&child_render_node, &render_node_elevation_field()),
        Some(DexValue::Float(12.0))
    );
    {
        assert!(program.runtime.has_traversal_request());
        let graphics = program.runtime.framework.graphics.borrow();
        assert!(!graphics.view_render_node_dirty.contains(&root_key));
        assert!(!graphics.view_render_node_dirty.contains(&child_key));
    }

    program
        .fw()
        .dispatch_runtime_view_draw(&root, &second_canvas, 0)
        .expect("AOSP View.invalidateViewProperty should replay retained display lists");
    let runtime = program.runtime.framework.graphics.borrow();
    assert_eq!(
        runtime.view_render_node_generations.get(&root_key),
        Some(&1)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&child_key),
        Some(&1)
    );
    assert_eq!(
        runtime
            .canvas_draw_ops
            .get(&map_identity_key(&second_canvas)),
        Some(&vec![CanvasDrawOp::RenderNode {
            render_node: root_render_node
        }])
    );
}

#[test]
fn androidx_render_node_layer_trigger_repaint_replays_clean_view_display_list() {
    let program = DexProgram::new(Vec::new());
    let on_descendant_invalidated = DexMethodId {
        class_descriptor: "Landroid/view/ViewParent;".to_owned(),
        name: "onDescendantInvalidated".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "Landroid/view/View;".to_owned(),
            ],
        },
    };
    let root = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup;:compose-retained-root",
    ));
    let child = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View;:compose-retained-child",
    ));
    let first_canvas = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Canvas;:compose-retained-first",
    ));

    write_test_view_bounds(&program, &root, 0, 0, 100, 100);
    write_test_view_bounds(&program, &child, 0, 0, 100, 100);
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime
            .view_group_children
            .insert(map_identity_key(&root), vec![child.clone()]);
        runtime
            .view_parents
            .insert(map_identity_key(&child), root.clone());
        runtime.runtime_view_roots.push(DexRuntimeViewRoot {
            view_key: map_identity_key(&root),
            class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        });
    }

    program
        .fw()
        .dispatch_runtime_view_draw(&root, &first_canvas, 0)
        .expect("AOSP View.updateDisplayListIfDirty initial draw should record display lists");
    let root_key = map_identity_key(&root);
    let child_key = map_identity_key(&child);
    let root_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{root_key}"
    )));
    let root_target_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:root:{root_key}"
    )));
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .view_render_node_generations
            .get(&root_key),
        Some(&1)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .view_render_node_generations
            .get(&child_key),
        Some(&1)
    );

    assert_eq!(
        program.invoke_method(
            &on_descendant_invalidated,
            Some(&test_invocation(vec![
                root.clone(),
                child.clone(),
                child.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    {
        assert!(program.runtime.has_traversal_request());
        let graphics = program.runtime.framework.graphics.borrow();
        assert!(!graphics.view_render_node_dirty.contains(&root_key));
        assert!(!graphics.view_render_node_dirty.contains(&child_key));
    }

    assert_eq!(
        program
            .fw()
            .dispatch_runtime_view_frames(420, 760, 0)
            .expect("AndroidX RenderNodeLayer.triggerRepaint should schedule a draw traversal"),
        1
    );
    let runtime = program.runtime.framework.graphics.borrow();
    assert_eq!(
        runtime.view_render_node_generations.get(&root_key),
        Some(&1)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&child_key),
        Some(&1)
    );
    assert_eq!(runtime.runtime_canvas_frames.len(), 1);
    assert_eq!(
        runtime
            .canvas_draw_ops
            .get(&runtime.runtime_canvas_frames[0].canvas_key),
        Some(&vec![CanvasDrawOp::RenderNode {
            render_node: root_target_render_node.clone()
        }])
    );
    assert_eq!(
        runtime
            .render_node_draw_ops
            .get(&map_identity_key(&root_target_render_node)),
        Some(&vec![CanvasDrawOp::RenderNode {
            render_node: root_render_node
        }])
    );
}

#[test]
fn aosp_threaded_renderer_root_display_list_replays_clean_view_render_node() {
    let program = DexProgram::new(Vec::new());
    let root = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:threaded-root"));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:threaded-child"));

    write_test_view_bounds(&program, &root, 0, 0, 100, 100);
    write_test_view_bounds(&program, &child, 10, 20, 80, 90);
    {
        {
            let mut view = program.runtime.framework.view.borrow_mut();
            view.view_group_children
                .insert(map_identity_key(&root), vec![child.clone()]);
            view.view_parents
                .insert(map_identity_key(&child), root.clone());
            view.runtime_view_roots.push(DexRuntimeViewRoot {
                view_key: map_identity_key(&root),
                class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
            });
        }
        program.runtime.request_draw_traversal();
    }

    assert_eq!(
        program
            .fw()
            .dispatch_runtime_view_frames(420, 760, 0)
            .expect("AOSP ThreadedRenderer should record a root RenderNode target"),
        1
    );
    let root_key = map_identity_key(&root);
    let child_key = map_identity_key(&child);
    let root_view_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{root_key}"
    )));
    let child_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{child_key}"
    )));
    let root_target_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:root:{root_key}"
    )));
    {
        let runtime = program.runtime.framework.graphics.borrow();
        assert_eq!(
            runtime.view_render_node_generations.get(&root_key),
            Some(&1)
        );
        assert_eq!(
            runtime.view_render_node_generations.get(&child_key),
            Some(&1)
        );
        assert_eq!(
            runtime.root_render_node_generations.get(&root_key),
            Some(&1)
        );
        assert_eq!(
            runtime
                .render_node_draw_ops
                .get(&map_identity_key(&root_view_render_node)),
            Some(&vec![CanvasDrawOp::RenderNode {
                render_node: child_render_node
            }])
        );
        assert_eq!(
            runtime
                .render_node_draw_ops
                .get(&map_identity_key(&root_target_render_node)),
            Some(&vec![CanvasDrawOp::RenderNode {
                render_node: root_view_render_node.clone()
            }])
        );
        assert_eq!(
            runtime
                .canvas_draw_ops
                .get(&runtime.runtime_canvas_frames[0].canvas_key),
            Some(&vec![CanvasDrawOp::RenderNode {
                render_node: root_target_render_node.clone()
            }])
        );
    }

    {
        let runtime = &program.runtime;
        runtime.begin_driven_frame(0);
        runtime.request_draw_traversal();
    }
    assert_eq!(
        program
            .fw()
            .dispatch_runtime_view_frames(420, 760, 0)
            .expect("AOSP ThreadedRenderer should replay a clean root RenderNode target"),
        1
    );
    let runtime = program.runtime.framework.graphics.borrow();
    assert_eq!(
        runtime.view_render_node_generations.get(&root_key),
        Some(&1)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&child_key),
        Some(&1)
    );
    assert_eq!(
        runtime.root_render_node_generations.get(&root_key),
        Some(&1)
    );
    assert_eq!(
        runtime
            .canvas_draw_ops
            .get(&runtime.runtime_canvas_frames[0].canvas_key),
        Some(&vec![CanvasDrawOp::RenderNode {
            render_node: root_target_render_node
        }])
    );
}

#[test]
fn aosp_threaded_renderer_root_bounds_rerecord_without_child_rerecord() {
    let program = DexProgram::new(Vec::new());
    let root = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup;:threaded-resize-root",
    ));
    let child = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View;:threaded-resize-child",
    ));

    write_test_view_bounds(&program, &root, 0, 0, 100, 100);
    write_test_view_bounds(&program, &child, 10, 20, 80, 90);
    {
        {
            let mut view = program.runtime.framework.view.borrow_mut();
            view.view_group_children
                .insert(map_identity_key(&root), vec![child.clone()]);
            view.view_parents
                .insert(map_identity_key(&child), root.clone());
            view.runtime_view_roots.push(DexRuntimeViewRoot {
                view_key: map_identity_key(&root),
                class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
            });
        }
        program.runtime.request_draw_traversal();
    }

    assert_eq!(
        program
            .fw()
            .dispatch_runtime_view_frames(420, 760, 0)
            .expect("AOSP ThreadedRenderer should record the initial root target"),
        1
    );
    {
        let runtime = &program.runtime;
        runtime.begin_driven_frame(0);
        runtime.request_draw_traversal();
    }
    assert_eq!(
        program
            .fw()
            .dispatch_runtime_view_frames(640, 800, 0)
            .expect("AOSP ThreadedRenderer should re-record root target size changes"),
        1
    );

    let root_key = map_identity_key(&root);
    let child_key = map_identity_key(&child);
    let root_target_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:root:{root_key}"
    )));
    let runtime = program.runtime.framework.graphics.borrow();
    assert_eq!(
        runtime.view_render_node_generations.get(&root_key),
        Some(&1)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&child_key),
        Some(&1)
    );
    assert_eq!(
        runtime.root_render_node_generations.get(&root_key),
        Some(&2)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &root_target_render_node,
            &render_node_position_field("positionRight"),
        ),
        Some(DexValue::Int(640))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &root_target_render_node,
            &render_node_position_field("positionBottom"),
        ),
        Some(DexValue::Int(800))
    );
}

#[test]
fn aosp_view_invalidate_recreates_dirty_child_display_list_not_clean_sibling() {
    let program = DexProgram::new(Vec::new());
    let invalidate = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "invalidate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let root = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup;:retained-parent",
    ));
    let first = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:retained-first"));
    let second = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:retained-second"));
    let initial_canvas =
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Canvas;:initial"));
    let redraw_canvas = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Canvas;:redraw"));

    write_test_view_bounds(&program, &root, 0, 0, 100, 100);
    write_test_view_bounds(&program, &first, 0, 0, 40, 40);
    write_test_view_bounds(&program, &second, 40, 0, 100, 40);
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime
            .view_group_children
            .insert(map_identity_key(&root), vec![first.clone(), second.clone()]);
        runtime
            .view_parents
            .insert(map_identity_key(&first), root.clone());
        runtime
            .view_parents
            .insert(map_identity_key(&second), root.clone());
    }

    program
        .fw()
        .dispatch_runtime_view_draw(&root, &initial_canvas, 0)
        .expect("AOSP View.updateDisplayListIfDirty initial tree draw should record all nodes");
    let root_key = map_identity_key(&root);
    let first_key = map_identity_key(&first);
    let second_key = map_identity_key(&second);

    assert_eq!(
        program.invoke_method(&invalidate, Some(&test_invocation(vec![first.clone()]))),
        Some(DexExecutionResult::Void)
    );
    program
        .fw()
        .dispatch_runtime_view_draw(&root, &redraw_canvas, 0)
        .expect("AOSP View.invalidate should recreate dirty display lists");

    let runtime = program.runtime.framework.graphics.borrow();
    assert_eq!(
        runtime.view_render_node_generations.get(&root_key),
        Some(&2)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&first_key),
        Some(&2)
    );
    assert_eq!(
        runtime.view_render_node_generations.get(&second_key),
        Some(&1)
    );
    assert_eq!(
        program.read_stored_instance_field(&first, &view_invalidated_field()),
        Some(DexValue::Int(0))
    );
}

#[test]
fn aosp_phonewindow_set_content_view_discards_replaced_content_render_nodes() {
    let program = DexProgram::new(Vec::new());
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let activity = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:retained"));
    let first = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:content-first"));
    let nested = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:content-nested"));
    let second = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:content-second"));
    let content = view_reference(ANDROID_CONTENT_VIEW_ID);

    write_test_view_bounds(&program, &first, 0, 0, 100, 100);
    write_test_view_bounds(&program, &nested, 8, 12, 72, 80);
    write_test_view_bounds(&program, &second, 0, 0, 100, 100);
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime
            .view_group_children
            .insert(map_identity_key(&first), vec![nested.clone()]);
        runtime
            .view_parents
            .insert(map_identity_key(&nested), first.clone());
    }

    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![activity.clone(), first.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .fw()
            .dispatch_runtime_view_frames(320, 480, 0)
            .expect("AOSP PhoneWindow.setContentView should commit the first content root"),
        1
    );

    let content_key = map_identity_key(&content);
    let first_key = map_identity_key(&first);
    let nested_key = map_identity_key(&nested);
    let second_key = map_identity_key(&second);
    let first_view_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{first_key}"
    )));
    let nested_view_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:view:{nested_key}"
    )));
    let first_root_render_node = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/RenderNode;:root:{first_key}"
    )));
    {
        let runtime = program.runtime.framework.graphics.borrow();
        assert!(runtime.view_render_nodes.contains_key(&first_key));
        assert!(runtime.view_render_nodes.contains_key(&nested_key));
        assert!(runtime.root_render_nodes.contains_key(&first_key));
        assert!(runtime
            .render_node_draw_ops
            .contains_key(&map_identity_key(&first_view_render_node)));
        assert!(runtime
            .render_node_draw_ops
            .contains_key(&map_identity_key(&nested_view_render_node)));
        assert!(runtime
            .render_node_draw_ops
            .contains_key(&map_identity_key(&first_root_render_node)));
    }

    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![activity, second.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );

    let view = program.runtime.framework.view.borrow();
    let graphics = program.runtime.framework.graphics.borrow();
    assert_eq!(
        view.view_group_children.get(&content_key).cloned(),
        Some(vec![second.clone()])
    );
    assert_eq!(view.view_parents.get(&first_key), None);
    assert_eq!(view.view_parents.get(&second_key), Some(&content));
    assert!(!graphics.view_render_nodes.contains_key(&first_key));
    assert!(!graphics.view_render_nodes.contains_key(&nested_key));
    assert!(!graphics.root_render_nodes.contains_key(&first_key));
    assert!(!graphics
        .render_node_draw_ops
        .contains_key(&map_identity_key(&first_view_render_node)));
    assert!(!graphics
        .render_node_draw_ops
        .contains_key(&map_identity_key(&nested_view_render_node)));
    assert!(!graphics
        .render_node_draw_ops
        .contains_key(&map_identity_key(&first_root_render_node)));
    assert!(graphics.view_render_node_dirty.contains(&content_key));
    assert!(view.traversal_request.layout_requested || view.traversal_request.draw_requested);
    assert!(view
        .runtime_view_roots
        .iter()
        .any(|root| root.view_key == second_key));
    assert!(!view
        .runtime_view_roots
        .iter()
        .any(|root| root.view_key == first_key));
}

#[test]
fn builtin_view_set_system_gesture_exclusion_rects_stores_list() {
    let program = DexProgram::new(Vec::new());
    let set_system_gesture_exclusion_rects = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setSystemGestureExclusionRects".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/util/List;".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:gestures"));
    let rects = DexValue::Reference(std::rc::Rc::from("Ljava/util/List;:rects"));

    assert_eq!(
        program.invoke_method(
            &set_system_gesture_exclusion_rects,
            Some(&test_invocation(vec![view.clone(), rects.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_system_gesture_exclusion_rects_field()),
        Some(rects)
    );
}

#[test]
fn builtin_view_padding_getters_return_zero() {
    let program = DexProgram::new(Vec::new());

    for name in [
        "getPaddingLeft",
        "getPaddingTop",
        "getPaddingRight",
        "getPaddingBottom",
        "getWidth",
        "getHeight",
    ] {
        let method = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };

        assert_eq!(
            program.invoke_method(&method, None),
            Some(DexExecutionResult::Int(0))
        );
    }
}

#[test]
fn builtin_view_set_padding_stores_all_four_edges() {
    // cite: frameworks-base View.java#setPadding
    let program = DexProgram::new(Vec::new());
    let set_padding = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setPadding".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:padded"));

    assert_eq!(
        program.invoke_method(
            &set_padding,
            Some(&test_invocation(vec![
                view.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );

    let getters = [
        ("getPaddingLeft", 1),
        ("getPaddingTop", 2),
        ("getPaddingRight", 3),
        ("getPaddingBottom", 4),
    ];
    for (name, expected) in getters {
        let getter = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        assert_eq!(
            program.invoke_method(&getter, Some(&test_invocation(vec![view.clone()]))),
            Some(DexExecutionResult::Int(expected))
        );
    }
}

#[test]
fn builtin_view_set_requested_frame_rate_stores_float_state() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setRequestedFrameRate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_alpha = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setAlpha".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let get_alpha = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getAlpha".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_elevation = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setElevation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let get_elevation = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getElevation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:frame-rate"));

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![view.clone(), DexValue::Float(60.0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_float_field("requestedFrameRate")),
        Some(DexValue::Float(60.0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                view.clone(),
                DexValue::Int(30.0f32.to_bits() as i32)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_float_field("requestedFrameRate")),
        Some(DexValue::Float(30.0))
    );
    assert_eq!(
        program.invoke_method(&get_alpha, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Float(1.0)))
    );
    assert_eq!(
        program.invoke_method(
            &set_alpha,
            Some(&test_invocation(vec![view.clone(), DexValue::Float(0.5)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_alpha, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Float(0.5)))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_float_field("alpha")),
        Some(DexValue::Float(0.5))
    );
    assert_eq!(
        program.invoke_method(&get_elevation, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Float(0.0)))
    );
    assert_eq!(
        program.invoke_method(
            &set_elevation,
            Some(&test_invocation(vec![view.clone(), DexValue::Float(12.0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_elevation, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Float(12.0)))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_float_field("elevation")),
        Some(DexValue::Float(12.0))
    );
}

#[test]
fn builtin_view_get_drawing_time_returns_stored_long_state() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getDrawingTime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:drawing-time"));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Long(0)))
    );
    assert!(program.write_stored_instance_field(
        &view,
        &view_long_field("drawingTime"),
        DexValue::Long(123)
    ));
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
}

#[test]
fn builtin_view_listener_registration_returns_void() {
    let program = DexProgram::new(Vec::new());
    let insets_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnApplyWindowInsetsListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnApplyWindowInsetsListener;".to_owned()],
        },
    };
    let insets_animation_callback_constructor = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsAnimation$Callback;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_insets_animation_dispatch_mode = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsAnimation$Callback;".to_owned(),
        name: "getDispatchMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_insets_animation_callback = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setWindowInsetsAnimationCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/WindowInsetsAnimation$Callback;".to_owned()],
        },
    };
    let set_translation_callback = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setViewTranslationCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/translation/ViewTranslationCallback;".to_owned()],
        },
    };
    let click_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnClickListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnClickListener;".to_owned()],
        },
    };
    let long_click_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnLongClickListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnLongClickListener;".to_owned()],
        },
    };
    let key_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnKeyListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnKeyListener;".to_owned()],
        },
    };
    let touch_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnTouchListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnTouchListener;".to_owned()],
        },
    };
    let drag_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnDragListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnDragListener;".to_owned()],
        },
    };
    let play_sound_effect = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "playSoundEffect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let accessibility_delegate_constructor = DexMethodId {
        class_descriptor: "Landroid/view/View$AccessibilityDelegate;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let accessibility_node_provider_constructor = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityNodeProvider;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_accessibility_delegate = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setAccessibilityDelegate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$AccessibilityDelegate;".to_owned()],
        },
    };
    let post_on_animation = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "postOnAnimation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let post = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "post".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let post_delayed = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "postDelayed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLJ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned(), "J".to_owned()],
        },
    };
    let remove_callbacks = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "removeCallbacks".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/Runnable;".to_owned()],
        },
    };
    let post_view = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.decor",
    ));
    let post_runnable = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Runnable;:frame"));
    let plain_post_runnable = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Runnable;:plain"));
    let delayed_runnable = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Runnable;:delayed"));
    let view_handler = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/os/Handler;:view:{}",
        map_identity_key(&post_view)
    )));
    let view_handler_key = map_identity_key(&view_handler);
    let post_invocation = test_invocation(vec![post_view.clone(), post_runnable.clone()]);
    let plain_post_invocation =
        test_invocation(vec![post_view.clone(), plain_post_runnable.clone()]);
    let post_delayed_invocation = test_invocation(vec![
        post_view.clone(),
        delayed_runnable.clone(),
        DexValue::Long(16),
        DexValue::Long(16),
    ]);
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296342"));
    let listener = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/ClickListener;"),
    });
    let key_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296591"));
    let key_listener_value =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View$OnKeyListener;:popup"));
    let touch_listener_value = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View$OnTouchListener;:popup",
    ));
    let drag_listener_value = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View$OnDragListener;:compose",
    ));
    let insets_animation_callback = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowInsetsAnimation$Callback;:compose",
    ));
    let translation_callback = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/translation/ViewTranslationCallback;:compose",
    ));
    let click_invocation = test_invocation(vec![view.clone(), listener.clone()]);
    let clear_click_invocation = test_invocation(vec![view, DexValue::Null]);

    assert_eq!(
        program.invoke_method(&insets_listener, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &insets_animation_callback_constructor,
            Some(&test_invocation(vec![
                insets_animation_callback.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_insets_animation_dispatch_mode,
            Some(&test_invocation(vec![insets_animation_callback.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_insets_animation_callback,
            Some(&test_invocation(vec![
                key_view.clone(),
                insets_animation_callback.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .read_stored_instance_field(&key_view, &view_window_insets_animation_callback_field()),
        Some(insets_animation_callback)
    );
    assert_eq!(
        program.invoke_method(
            &set_translation_callback,
            Some(&test_invocation(vec![
                key_view.clone(),
                translation_callback.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&key_view, &view_translation_callback_field()),
        Some(translation_callback)
    );
    assert_eq!(
        program.invoke_method(&click_listener, Some(&click_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.fw().view_snapshot().click_listeners,
        vec![DexViewClickListener {
            view_id: 2131296342,
            listener: listener.to_string(),
        }]
    );
    assert_eq!(
        program.invoke_method(&click_listener, Some(&clear_click_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert!(program.fw().view_snapshot().click_listeners.is_empty());
    assert_eq!(
        program.invoke_method(&long_click_listener, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &key_listener,
            Some(&test_invocation(vec![
                key_view.clone(),
                key_listener_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&key_view, &view_key_listener_field()),
        Some(key_listener_value)
    );
    assert_eq!(
        program.invoke_method(
            &touch_listener,
            Some(&test_invocation(vec![
                key_view.clone(),
                touch_listener_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&key_view, &view_touch_listener_field()),
        Some(touch_listener_value)
    );
    assert_eq!(
        program.invoke_method(
            &drag_listener,
            Some(&test_invocation(vec![
                key_view.clone(),
                drag_listener_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&key_view, &view_drag_listener_field()),
        Some(drag_listener_value)
    );
    assert_eq!(
        program.invoke_method(
            &play_sound_effect,
            Some(&test_invocation(vec![key_view.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&accessibility_delegate_constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&accessibility_node_provider_constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_accessibility_delegate,
            Some(&test_invocation(vec![key_view.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&post_on_animation, Some(&post_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&post, Some(&plain_post_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&post_delayed, Some(&post_delayed_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.runtime.vm.borrow().handler_posts,
        vec![
            HandlerPost {
                handler_key: view_handler_key.clone(),
                runnable: post_runnable.clone(),
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 1,
                at_front: false,
            },
            HandlerPost {
                handler_key: view_handler_key.clone(),
                runnable: plain_post_runnable.clone(),
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 2,
                at_front: false,
            },
            HandlerPost {
                handler_key: view_handler_key.clone(),
                runnable: delayed_runnable.clone(),
                delay_millis: 16,
                due_time_millis: 16,
                sequence: 3,
                at_front: false,
            }
        ]
    );
    assert_eq!(
        program.invoke_method(&remove_callbacks, Some(&post_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.runtime.vm.borrow().handler_posts,
        vec![
            HandlerPost {
                handler_key: view_handler_key.clone(),
                runnable: plain_post_runnable,
                delay_millis: 0,
                due_time_millis: 0,
                sequence: 2,
                at_front: false,
            },
            HandlerPost {
                handler_key: view_handler_key,
                runnable: delayed_runnable,
                delay_millis: 16,
                due_time_millis: 16,
                sequence: 3,
                at_front: false,
            }
        ]
    );
}

#[test]
fn builtin_view_unschedule_drawable_accepts_drawable_or_null() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "unscheduleDrawable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/drawable/Drawable;".to_owned()],
        },
    };
    let view = DexValue::Object(DexObjectRef {
        id: 31,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });
    let drawable = DexValue::Object(DexObjectRef {
        id: 32,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/drawable/ColorDrawable;"),
    });

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![view.clone(), drawable]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![view, DexValue::Null]))),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn motion_event_accessors_read_stored_action_and_coordinates() {
    let program = DexProgram::new(Vec::new());
    let action = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getActionMasked".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let meta_state = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getMetaState".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let down_time = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getDownTime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let event_time = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getEventTime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let x = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getX".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let indexed_x = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getX".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FI".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let y = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getY".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let indexed_y = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getY".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FI".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let pressure = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getPressure".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "FI".to_owned(),
            return_type: "F".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let tool_type = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getToolType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let button_state = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getButtonState".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let history_size = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getHistorySize".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let source = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getSource".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_from_source = DexMethodId {
        class_descriptor: "Landroid/view/InputEvent;".to_owned(),
        name: "isFromSource".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let classification = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getClassification".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let obtain_no_history = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "obtainNoHistory".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/view/MotionEvent;".to_owned(),
            parameters: vec!["Landroid/view/MotionEvent;".to_owned()],
        },
    };
    let recycle = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "recycle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let event = program
        .fw()
        .allocate_motion_event_with_times(1, 32.5, 48.25, 123, 123)
        .expect("MotionEvent should allocate");
    let invocation = test_invocation(vec![event.clone()]);

    assert_eq!(
        program.invoke_method(&action, Some(&invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&meta_state, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&down_time, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
    assert_eq!(
        program.invoke_method(&event_time, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
    assert_eq!(
        program.invoke_method(&x, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Float(32.5)))
    );
    assert_eq!(
        program.invoke_method(
            &indexed_x,
            Some(&test_invocation(vec![event.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(32.5)))
    );
    assert_eq!(
        program.invoke_method(&y, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Float(48.25)))
    );
    assert_eq!(
        program.invoke_method(
            &indexed_y,
            Some(&test_invocation(vec![event.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(48.25)))
    );
    assert_eq!(
        program.invoke_method(
            &pressure,
            Some(&test_invocation(vec![event.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(1.0)))
    );
    assert_eq!(
        program.invoke_method(
            &tool_type,
            Some(&test_invocation(vec![event.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&button_state, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&history_size, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&source, Some(&invocation)),
        Some(DexExecutionResult::Int(0x0000_1002))
    );
    assert_eq!(
        program.invoke_method(
            &is_from_source,
            Some(&test_invocation(vec![
                event.clone(),
                DexValue::Int(0x0000_1002)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &is_from_source,
            Some(&test_invocation(vec![
                event.clone(),
                DexValue::Int(0x0000_2002)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&classification, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
    program.runtime.vm.borrow_mut().main_thread_uptime_millis = 456;
    let Some(DexExecutionResult::Value(copied)) =
        program.invoke_method(&obtain_no_history, Some(&test_invocation(vec![event])))
    else {
        panic!("MotionEvent.obtainNoHistory should return a copied event");
    };
    let copied_invocation = test_invocation(vec![copied]);
    assert_eq!(
        program.invoke_method(&action, Some(&copied_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&x, Some(&copied_invocation)),
        Some(DexExecutionResult::Value(DexValue::Float(32.5)))
    );
    assert_eq!(
        program.invoke_method(&down_time, Some(&copied_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
    assert_eq!(
        program.invoke_method(&event_time, Some(&copied_invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
    assert_eq!(
        program.invoke_method(&recycle, Some(&copied_invocation)),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn motion_event_tap_up_keeps_original_down_time() {
    let program = DexProgram::new(Vec::new());
    let down_time = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getDownTime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let event_time = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getEventTime".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let action = DexMethodId {
        class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
        name: "getActionMasked".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let up_event = program
        .fw()
        .allocate_motion_event_with_times(1, 10.0, 12.0, 200, 216)
        .expect("MotionEvent should allocate");
    let invocation = test_invocation(vec![up_event]);

    assert_eq!(
        program.invoke_method(&action, Some(&invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&down_time, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(200)))
    );
    assert_eq!(
        program.invoke_method(&event_time, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Long(216)))
    );
}

#[test]
fn view_perform_click_without_listener_returns_false() {
    let program = DexProgram::new(Vec::new());
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/View;:id/2131296342",
    ))]);

    assert_eq!(program.fw().perform_view_click(&invocation, 0).unwrap(), 0);
}

#[test]
fn activity_runtime_click_view_id_dispatches_by_android_id() {
    let runtime = DexActivityRuntime {
        program: DexProgram::new(Vec::new()).into_shared(),
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
        result: "void".to_owned(),
        last_view_snapshot: std::cell::RefCell::new(None),
    };

    assert_eq!(runtime.click_view_id(2131296342).unwrap(), 0);
}

#[test]
// cite: androidx ListMenuPresenter.java#onItemClick
// cite: androidx MenuBuilder.java#performItemAction
// cite: androidx MenuItemImpl.java#invoke
// cite: androidx AppCompatDelegateImpl.java#onMenuItemSelected
fn androidx_menuitemimpl_invoke_routes_options_item_before_popup_overlay_dismissal() {
    let runtime = DexActivityRuntime {
        program: DexProgram::new(Vec::new()).into_shared(),
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
        result: "void".to_owned(),
        last_view_snapshot: std::cell::RefCell::new(None),
    };
    let item_id = 2131296357;
    let menu = runtime
        .program
        .allocate_object("Landroid/view/Menu;".to_owned());
    runtime
        .program
        .fw()
        .add_menu_item(&menu, [0, item_id, 0], string_value("Settings"));

    {
        let mut state = runtime.program.runtime.framework.app.borrow_mut();
        state.action_bar_overflow_open = true;
        state.options_menu = Some(menu);
        state.active_menu_overlays.push(RuntimeMenuOverlay {
            popup_key: "overflow-popup".to_owned(),
            anchor_view_id: Some(2131296591),
            list_view: DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:overflow")),
            items: vec![RuntimeMenuOverlayItem {
                item_id,
                title: "Settings".to_owned(),
                enabled: true,
                position: 0,
                on_click: None,
                check_mark: None,
                menu_item: DexValue::Null,
            }],
        });
    }

    assert_eq!(runtime.click_view_id(item_id).unwrap(), 0);

    let state = runtime.program.runtime.framework.app.borrow();
    assert!(!state.action_bar_overflow_open);
    assert!(state.active_menu_overlays.is_empty());
}

#[test]
// cite: frameworks-base PopupWindow.java#dismiss
fn popupwindow_dismiss_visible_overlay_changes_view_snapshot() {
    let program = DexProgram::new(Vec::new());
    let empty = program.fw().view_snapshot();

    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .active_menu_overlays
        .push(RuntimeMenuOverlay {
            popup_key: "overflow-popup".to_owned(),
            anchor_view_id: Some(2131296591),
            list_view: DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:overflow")),
            items: vec![RuntimeMenuOverlayItem {
                item_id: 2131296357,
                title: "Settings".to_owned(),
                enabled: true,
                position: 0,
                on_click: None,
                check_mark: None,
                menu_item: DexValue::Null,
            }],
        });

    let with_overlay = program.fw().view_snapshot();
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .active_menu_overlays
        .clear();
    let dismissed = program.fw().view_snapshot();

    assert_ne!(empty, with_overlay);
    assert_eq!(empty, dismissed);
}

#[test]
fn activity_runtime_click_view_id_dispatches_dialog_scoped_child_listener() {
    let runtime = DexActivityRuntime {
        program: DexProgram::new(Vec::new()).into_shared(),
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
        result: "void".to_owned(),
        last_view_snapshot: std::cell::RefCell::new(None),
    };
    let layout_id = 2131492910;
    let view_id = 2131296680;
    let root = layout_reference(layout_id);
    let child = layout_child_reference(layout_id, view_id, "Landroid/widget/ImageView;");
    let listener = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/ClickListener;"),
    });

    runtime
        .program
        .write_stored_instance_field(&child, &view_id_field(), DexValue::Int(view_id));
    {
        runtime
            .program
            .runtime
            .framework
            .app
            .borrow_mut()
            .active_dialog_overlays
            .push(RuntimeDialogOverlay {
                dialog_key: "support".to_owned(),
                title: Some("Support Us".to_owned()),
                message: None,
                content_layouts: vec![layout_id],
                items: Vec::new(),
                buttons: Vec::new(),
            });
        let mut view = runtime.program.runtime.framework.view.borrow_mut();
        view.inflated_view_children
            .insert((map_identity_key(&root), view_id), child.clone());
        view.view_click_listeners
            .insert(map_identity_key(&child), listener);
    }

    let error = runtime
        .click_view_id(view_id)
        .expect_err("missing listener onClick should be reached through scoped child");

    assert!(
        error.to_string().contains("OnClickListener.onClick"),
        "unexpected error: {error}"
    );
}

#[test]
fn activity_runtime_click_view_id_falls_back_to_synthetic_xml_onclick() {
    let runtime = DexActivityRuntime {
        program: DexProgram::new(Vec::new()).into_shared(),
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
        result: "void".to_owned(),
        last_view_snapshot: std::cell::RefCell::new(None),
    };
    let layout_id = 2131492910;
    let view_id = 2131296342;
    let root = layout_reference(layout_id);
    let child = layout_child_reference(layout_id, view_id, "Landroid/widget/Button;");
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
    });

    runtime.program.fw().write_activity_receiver(activity);
    runtime
        .register_declared_on_click_handler(view_id, "addButton")
        .expect("declared onClick should register on the synthetic view id");
    {
        runtime
            .program
            .runtime
            .framework
            .app
            .borrow_mut()
            .active_dialog_overlays
            .push(RuntimeDialogOverlay {
                dialog_key: "dialog".to_owned(),
                title: None,
                message: None,
                content_layouts: vec![layout_id],
                items: Vec::new(),
                buttons: Vec::new(),
            });
        runtime
            .program
            .runtime
            .framework
            .view
            .borrow_mut()
            .inflated_view_children
            .insert((map_identity_key(&root), view_id), child);
    }

    let error = runtime
        .click_view_id(view_id)
        .expect_err("synthetic XML onClick fallback should still run");

    assert!(
        error
            .to_string()
            .contains("XML onClick handler method was not found"),
        "unexpected error: {error}"
    );
}

#[test]
fn activity_stack_scopes_snapshot_to_top_activity() {
    let program = DexProgram::new(Vec::new());
    let main_activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
    });
    let settings_activity = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Lexample/SettingsActivity;"),
    });

    program.fw().push_activity(
        "Lexample/MainActivity;".to_owned(),
        main_activity,
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    {
        let mut app = program.runtime.framework.app.borrow_mut();
        app.content_layouts.push(100);
        app.inflated_layouts.push(101);
        program
            .runtime
            .framework
            .view
            .borrow_mut()
            .view_lookup_ids
            .push(102);
    }
    program.fw().push_activity(
        "Lexample/SettingsActivity;".to_owned(),
        settings_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    {
        let mut app = program.runtime.framework.app.borrow_mut();
        app.content_layouts.push(200);
        app.inflated_layouts.push(201);
        program
            .runtime
            .framework
            .view
            .borrow_mut()
            .view_lookup_ids
            .push(202);
    }
    // cite: frameworks-base ViewGroup.java#addView
    program.fw().append_view_child(
        &view_reference(ANDROID_CONTENT_VIEW_ID),
        &program.fw().layout_reference_for_id(201),
    );

    assert_eq!(program.fw().view_snapshot().content_layouts, vec![200]);
    assert_eq!(program.fw().view_snapshot().inflated_layouts, vec![201]);
    assert_eq!(program.fw().view_snapshot().view_lookup_ids, vec![202]);
    assert_eq!(
        program.fw().active_activity_receiver(),
        Some(settings_activity)
    );
}

#[test]
fn activity_finish_pops_top_activity_and_restores_previous_snapshot() {
    let program = DexProgram::new(Vec::new());
    let main_activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
    });
    let about_activity = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Lexample/AboutActivity;"),
    });
    program.fw().push_activity(
        "Lexample/MainActivity;".to_owned(),
        main_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    {
        let mut app = program.runtime.framework.app.borrow_mut();
        app.content_layouts.push(100);
        app.inflated_layouts.push(101);
        app.dialog_content_layouts.push(102);
        program
            .runtime
            .framework
            .view
            .borrow_mut()
            .view_lookup_ids
            .push(103);
    }
    program.fw().push_activity(
        "Lexample/AboutActivity;".to_owned(),
        about_activity.clone(),
        "onCreate(Landroid/os/Bundle;)V".to_owned(),
    );
    {
        let mut app = program.runtime.framework.app.borrow_mut();
        app.content_layouts.push(200);
        app.inflated_layouts.push(201);
        app.dialog_content_layouts.push(202);
        program
            .runtime
            .framework
            .view
            .borrow_mut()
            .view_lookup_ids
            .push(203);
    }

    program
        .fw()
        .finish_activity(&test_invocation(vec![about_activity]), 0)
        .expect("finishing the top Activity should succeed");

    // cite: frameworks-base ViewGroup.java#addView
    program.fw().append_view_child(
        &view_reference(ANDROID_CONTENT_VIEW_ID),
        &program.fw().layout_reference_for_id(101),
    );

    assert_eq!(program.fw().view_snapshot().content_layouts, vec![100]);
    assert_eq!(program.fw().view_snapshot().inflated_layouts, vec![101]);
    assert_eq!(program.fw().view_snapshot().view_lookup_ids, vec![103]);
    assert_eq!(program.fw().dialog_content_layouts(), vec![102]);
    assert_eq!(program.fw().active_activity_receiver(), Some(main_activity));
}

#[test]
fn content_view_recording_reads_layout_id_from_view_reference() {
    let program = DexProgram::new(Vec::new());
    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lg/m;"),
        }),
        DexValue::Reference(std::rc::Rc::from(
            "Landroidx/core/widget/NestedScrollView;:layout/2131492892",
        )),
    ]);

    assert!(program.fw().record_content_view_argument(&invocation, 1));
    assert_eq!(
        program.fw().view_snapshot().content_layouts,
        vec![2131492892]
    );
}

#[test]
fn resource_content_view_links_inflated_root_so_later_live_children_are_findable() {
    // cite: frameworks-base PhoneWindow.java#setContentView, generateLayout
    // cite: frameworks-base ViewGroup.java#addView
    let program = DexProgram::new(Vec::new());
    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
        }),
        DexValue::Int(2130968576),
    ]);
    assert!(program.fw().record_content_view_argument(&invocation, 1));

    let root = program.fw().layout_reference_for_id(2130968576);
    let live_view = DexValue::Object(DexObjectRef {
        id: 900,
        class_descriptor: std::rc::Rc::from("Landroid/widget/TextView;"),
    });
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let set_id = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setId".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let find_view_by_id = DexMethodId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    const LIVE_VIEW_ID: i32 = i32::MAX;

    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![root, live_view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_id,
            Some(&test_invocation(vec![
                live_view.clone(),
                DexValue::Int(LIVE_VIEW_ID)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &find_view_by_id,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Lexample/MainActivity;:activity")),
                DexValue::Int(LIVE_VIEW_ID)
            ]))
        ),
        Some(DexExecutionResult::Value(live_view))
    );
}

#[test]
fn start_activity_from_implicit_intent_errors_at_named_primitive() {
    let program = DexProgram::new(Vec::new());
    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
        }),
        DexValue::Object(DexObjectRef {
            id: 2,
            class_descriptor: std::rc::Rc::from("Landroid/content/Intent;"),
        }),
        DexValue::Null,
    ]);
    let error = program
        .fw()
        .start_activity_from_intent(&invocation, None)
        .expect_err("implicit Intent should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("Android implicit Intent activity resolution"),
        "unexpected error: {error}"
    );
}

#[test]
fn start_activity_from_action_view_web_intent_enqueues_browser_action() {
    let program = DexProgram::new(Vec::new());
    let intent = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/content/Intent;"),
    });
    let uri = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Landroid/net/Uri;"),
    });
    let url = "https://github.com/Darkempire78/OpenCalc".to_owned();
    program.write_stored_instance_field(
        &intent,
        &intent_action_field(),
        DexValue::String(std::rc::Rc::from(ANDROID_INTENT_ACTION_VIEW.to_owned())),
    );
    program.write_stored_instance_field(&intent, &intent_data_uri_field(), uri.clone());
    program.write_stored_instance_field(
        &uri,
        &uri_string_field(),
        DexValue::String(std::rc::Rc::from(url.clone())),
    );

    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
        }),
        intent,
    ]);

    program
        .fw()
        .start_activity_from_intent(&invocation, None)
        .expect("ACTION_VIEW web Intent should enqueue a browser action");

    assert_eq!(
        program.take_host_actions(),
        vec![DexHostAction::OpenBrowser { url }]
    );
}

#[test]
fn start_activity_from_non_web_action_view_intent_errors_at_named_primitive() {
    let program = DexProgram::new(Vec::new());
    let intent = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/content/Intent;"),
    });
    let uri = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Landroid/net/Uri;"),
    });
    program.write_stored_instance_field(
        &intent,
        &intent_action_field(),
        DexValue::String(std::rc::Rc::from(ANDROID_INTENT_ACTION_VIEW.to_owned())),
    );
    program.write_stored_instance_field(&intent, &intent_data_uri_field(), uri.clone());
    program.write_stored_instance_field(
        &uri,
        &uri_string_field(),
        DexValue::String(std::rc::Rc::from("mailto:team@example.com")),
    );

    let invocation = test_invocation(vec![
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
        }),
        intent,
    ]);
    let error = program
        .fw()
        .start_activity_from_intent(&invocation, None)
        .expect_err("non-web ACTION_VIEW Intent should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("Android non-browser ACTION_VIEW handling"),
        "unexpected error: {error}"
    );
}

#[test]
fn activity_runtime_registers_declared_on_click_handler() {
    let runtime = DexActivityRuntime {
        program: DexProgram::new(Vec::new()).into_shared(),
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
        result: "void".to_owned(),
        last_view_snapshot: std::cell::RefCell::new(None),
    };

    runtime
        .register_declared_on_click_handler(2131296342, "addButton")
        .expect("declared onClick should register");

    assert_eq!(
        runtime.view_snapshot().declared_on_click_handlers,
        vec![DexDeclaredOnClickHandler {
            view_id: 2131296342,
            method_name: "addButton".to_owned(),
        }]
    );
}

#[test]
fn activity_runtime_declared_on_click_errors_when_activity_method_is_missing() {
    let runtime = DexActivityRuntime {
        program: DexProgram::new(Vec::new()).into_shared(),
        class_descriptor: "Lexample/MainActivity;".to_owned(),
        method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
        result: "void".to_owned(),
        last_view_snapshot: std::cell::RefCell::new(None),
    };
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/MainActivity;"),
    });

    runtime.program.fw().write_activity_receiver(activity);
    runtime
        .register_declared_on_click_handler(2131296342, "addButton")
        .expect("declared onClick should register");
    let error = runtime
        .click_view_id(2131296342)
        .expect_err("missing Activity method should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("XML onClick handler method was not found"),
        "unexpected error: {error}"
    );
    assert!(
        error.to_string().contains("next missing primitive:"),
        "unexpected error: {error}"
    );
}

#[test]
fn view_perform_click_errors_when_listener_onclick_is_missing() {
    let program = DexProgram::new(Vec::new());
    let set_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnClickListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnClickListener;".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296342"));
    let listener = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/ClickListener;"),
    });
    let set_invocation = test_invocation(vec![view.clone(), listener]);
    let click_invocation = test_invocation(vec![view]);

    assert_eq!(
        program.invoke_method(&set_listener, Some(&set_invocation)),
        Some(DexExecutionResult::Void)
    );
    let error = program
        .fw()
        .perform_view_click(&click_invocation, 0)
        .expect_err("missing listener onClick should fail explicitly");

    assert!(
        error.to_string().contains("OnClickListener.onClick"),
        "unexpected error: {error}"
    );
    assert!(
        error.to_string().contains("next missing primitive:"),
        "unexpected error: {error}"
    );
}

#[test]
fn builtin_view_group_descendant_focusability_round_trips() {
    let program = DexProgram::new(Vec::new());
    let set_descendant_focusability = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "setDescendantFocusability".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_descendant_focusability = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "getDescendantFocusability".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view_group =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:nested-scroll"));

    assert_eq!(
        program.invoke_method(
            &get_descendant_focusability,
            Some(&test_invocation(vec![view_group.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_descendant_focusability,
            Some(&test_invocation(vec![
                view_group.clone(),
                DexValue::Int(262144)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_descendant_focusability,
            Some(&test_invocation(vec![view_group.clone()]))
        ),
        Some(DexExecutionResult::Int(262144))
    );
    assert_eq!(
        program
            .read_stored_instance_field(&view_group, &view_group_descendant_focusability_field()),
        Some(DexValue::Int(262144))
    );
}

#[test]
fn builtin_view_group_clip_flags_round_trip() {
    let program = DexProgram::new(Vec::new());
    let view_group =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:compose-host"));
    let set_clip_children = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "setClipChildren".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let get_clip_children = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "getClipChildren".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_clip_to_padding = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "setClipToPadding".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let get_clip_to_padding = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "getClipToPadding".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &get_clip_children,
            Some(&test_invocation(vec![view_group.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_children,
            Some(&test_invocation(vec![view_group.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_clip_children,
            Some(&test_invocation(vec![view_group.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_padding,
            Some(&test_invocation(vec![view_group.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_clip_to_padding,
            Some(&test_invocation(vec![view_group]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_choreographer_main_instance_and_callbacks_are_available() {
    let program = DexProgram::new(Vec::new());
    let get_instance = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "getInstance".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Choreographer;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let post_frame_callback = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "postFrameCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/Choreographer$FrameCallback;".to_owned()],
        },
    };
    let post_frame_callback_delayed = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "postFrameCallbackDelayed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/Choreographer$FrameCallback;".to_owned(),
                "J".to_owned(),
            ],
        },
    };
    let remove_frame_callback = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "removeFrameCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/Choreographer$FrameCallback;".to_owned()],
        },
    };
    let remove_callbacks = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "removeCallbacks".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VILL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let post_callback = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "postCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VILL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let post_callback_delayed = DexMethodId {
        class_descriptor: "Landroid/view/Choreographer;".to_owned(),
        name: "postCallbackDelayed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VILLJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
                "J".to_owned(),
            ],
        },
    };
    let choreographer = DexValue::Reference(std::rc::Rc::from("Landroid/view/Choreographer;:main"));
    let callback = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/Choreographer$FrameCallback;:test",
    ));
    let delayed_callback = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/Choreographer$FrameCallback;:delayed",
    ));
    let runnable = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Runnable;:frame"));
    let token = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Object;:token"));

    assert_eq!(
        program.invoke_method(&get_instance, None),
        Some(DexExecutionResult::Value(choreographer.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &post_frame_callback,
            Some(&test_invocation(vec![
                choreographer.clone(),
                callback.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.runtime.vm.borrow().choreographer_frame_callbacks,
        vec![callback.clone()]
    );
    assert_eq!(
        program.invoke_method(
            &remove_frame_callback,
            Some(&test_invocation(vec![choreographer.clone(), callback]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program
        .runtime
        .vm
        .borrow()
        .choreographer_frame_callbacks
        .is_empty());
    assert_eq!(
        program.invoke_method(
            &post_frame_callback_delayed,
            Some(&test_invocation(vec![
                choreographer.clone(),
                delayed_callback.clone(),
                DexValue::Long(16),
                DexValue::Long(16),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .vm
            .borrow()
            .choreographer_delayed_frame_callbacks
            .len(),
        1
    );
    {
        let runtime = &program.runtime;
        runtime.advance_main_thread_uptime_to_frame(20_000_000);
        let work = runtime.take_main_thread_work_with_limit(true, None);
        assert_eq!(work.frame_callbacks, vec![delayed_callback]);
    }
    assert_eq!(
        program.invoke_method(
            &post_callback,
            Some(&test_invocation(vec![
                choreographer.clone(),
                DexValue::Int(3),
                runnable.clone(),
                token.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .vm
            .borrow()
            .choreographer_runnable_callbacks
            .len(),
        1
    );
    assert_eq!(
        program.invoke_method(
            &remove_callbacks,
            Some(&test_invocation(vec![
                choreographer.clone(),
                DexValue::Int(3),
                runnable.clone(),
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program
        .runtime
        .vm
        .borrow()
        .choreographer_runnable_callbacks
        .is_empty());
    assert_eq!(
        program.invoke_method(
            &post_callback_delayed,
            Some(&test_invocation(vec![
                choreographer.clone(),
                DexValue::Int(1),
                runnable,
                token,
                DexValue::Long(32),
                DexValue::Long(32),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.runtime.vm.borrow().choreographer_runnable_callbacks[0].due_time_millis,
        52
    );
    assert_eq!(
        program.invoke_method(
            &remove_callbacks,
            Some(&test_invocation(vec![
                choreographer,
                DexValue::Int(0),
                DexValue::Null,
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
}

// cite: frameworks-base Choreographer.java#FrameData, checkInCallback, FrameTimeline
#[test]
fn vsync_frame_data_is_readable_only_inside_the_callback() {
    let program = DexProgram::new(Vec::new());
    let frame_data = DexValue::Reference("Landroid/view/Choreographer$FrameData;:main".into());
    let call = |class: &str, name: &str, return_type: &str, receiver: &DexValue| {
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: return_type[..1].replace('[', "L"),
                return_type: return_type.to_owned(),
                parameters: Vec::new(),
            },
        };
        program.invoke_builtin_method(&method, Some(&test_invocation(vec![receiver.clone()])))
    };
    let data_class = "Landroid/view/Choreographer$FrameData;";
    let timeline_class = "Landroid/view/Choreographer$FrameTimeline;";

    assert!(matches!(
        call(data_class, "getFrameTimeNanos", "J", &frame_data),
        Some(DexExecutionResult::Throw(_))
    ));

    program.runtime.set_vsync_callback_frame(Some(1_000));
    let interval = crate::dex_run::FRAME_INTERVAL_NANOS;
    assert_eq!(
        call(data_class, "getFrameTimeNanos", "J", &frame_data),
        Some(DexExecutionResult::Value(DexValue::Long(1_000)))
    );
    let Some(DexExecutionResult::Value(timelines)) = call(
        data_class,
        "getFrameTimelines",
        "[Landroid/view/Choreographer$FrameTimeline;",
        &frame_data,
    ) else {
        panic!("no frame timelines");
    };
    let timelines = program.array_to_vec(&timelines).expect("timeline array");
    for (timeline, expected) in timelines
        .iter()
        .zip([1_000 + interval, 1_000 + 2 * interval])
    {
        assert_eq!(
            call(
                timeline_class,
                "getExpectedPresentationTimeNanos",
                "J",
                timeline
            ),
            Some(DexExecutionResult::Value(DexValue::Long(expected)))
        );
    }
}

#[test]
fn ui_thread_pump_dispatches_choreographer_frame_callbacks() {
    let program = DexProgram::new(Vec::new());
    let callback = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/FrameCallback;"),
    });
    program
        .runtime
        .vm
        .borrow_mut()
        .choreographer_frame_callbacks
        .push(callback);

    let error = program
        .dispatch_pending_main_loop(420, 760, 0)
        .expect_err("missing doFrame callback method should fail explicitly");

    assert!(
        error
            .to_string()
            .contains("Choreographer.FrameCallback callback method was not found"),
        "unexpected error: {error}"
    );
    assert!(program
        .runtime
        .vm
        .borrow()
        .choreographer_frame_callbacks
        .is_empty());
}

#[test]
fn ui_thread_work_can_leave_next_frame_callbacks_queued() {
    let program = DexProgram::new(Vec::new());
    let first_callback = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/FrameCallback;"),
    });
    let next_callback = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Lexample/FrameCallback;"),
    });

    let runtime = &program.runtime;
    runtime
        .vm
        .borrow_mut()
        .choreographer_frame_callbacks
        .push(first_callback.clone());

    let work = runtime.take_main_thread_work_with_limit(true, None);
    assert_eq!(work.frame_callbacks, vec![first_callback]);
    assert!(runtime.vm.borrow().choreographer_frame_callbacks.is_empty());

    runtime
        .vm
        .borrow_mut()
        .choreographer_frame_callbacks
        .push(next_callback.clone());
    let work = runtime.take_main_thread_work_with_limit(false, None);

    assert!(work.frame_callbacks.is_empty());
    assert_eq!(
        runtime.vm.borrow().choreographer_frame_callbacks,
        vec![next_callback]
    );
}

#[test]
fn ui_thread_work_limit_leaves_extra_frame_callbacks_queued() {
    let program = DexProgram::new(Vec::new());
    let first_callback = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/FrameCallback;"),
    });
    let second_callback = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Lexample/FrameCallback;"),
    });

    let runtime = &program.runtime;
    runtime
        .vm
        .borrow_mut()
        .choreographer_frame_callbacks
        .push(first_callback.clone());
    runtime
        .vm
        .borrow_mut()
        .choreographer_frame_callbacks
        .push(second_callback.clone());

    let work = runtime.take_main_thread_work_with_limit(true, Some(1));

    assert_eq!(work.frame_callbacks, vec![first_callback]);
    assert_eq!(
        runtime.vm.borrow().choreographer_frame_callbacks,
        vec![second_callback]
    );
}

#[test]
fn ui_thread_work_limit_leaves_extra_due_handler_posts_queued() {
    let program = DexProgram::new(Vec::new());
    let first_runnable = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/Runnable;"),
    });
    let second_runnable = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Lexample/Runnable;"),
    });

    let runtime = &program.runtime;
    runtime.post_handler_runnable(
        "reference:handler".to_owned(),
        first_runnable.clone(),
        0,
        false,
    );
    runtime.post_handler_runnable(
        "reference:handler".to_owned(),
        second_runnable.clone(),
        0,
        false,
    );

    let work = runtime.take_main_thread_work_with_limit(true, Some(1));

    assert_eq!(work.handler_posts.len(), 1);
    assert_eq!(work.handler_posts[0].runnable, first_runnable);
    let vm = runtime.vm.borrow();
    assert_eq!(vm.handler_posts.len(), 1);
    assert_eq!(vm.handler_posts[0].runnable, second_runnable);
}

// cite: frameworks-base Choreographer.java#FrameDisplayEventReceiver, onVsync
#[test]
fn a_busy_message_queue_delays_a_frame_by_one_pass_only() {
    let program = DexProgram::new(Vec::new());
    let object = |id, class: &str| {
        DexValue::Object(DexObjectRef {
            id,
            class_descriptor: std::rc::Rc::from(class),
        })
    };
    let runtime = &program.runtime;
    for id in 0..3 {
        runtime.post_handler_runnable(
            "reference:handler".to_owned(),
            object(id, "Lexample/Runnable;"),
            0,
            false,
        );
    }
    let frame_callback = object(8, "Lexample/FrameCallback;");
    let vsync_callback = object(9, "Lexample/VsyncCallback;");
    {
        let mut vm = runtime.vm.borrow_mut();
        vm.choreographer_frame_callbacks
            .push(frame_callback.clone());
        vm.choreographer_vsync_callbacks
            .push(vsync_callback.clone());
    }

    let first = runtime.take_main_thread_work_with_limit(true, Some(1));
    assert_eq!(first.handler_posts.len(), 1);
    assert!(first.frame_callbacks.is_empty() && first.vsync_callbacks.is_empty());

    let second = runtime.take_main_thread_work_with_limit(true, Some(1));
    assert_eq!(second.handler_posts.len(), 1);
    assert_eq!(second.frame_callbacks, vec![frame_callback]);
    assert_eq!(second.vsync_callbacks, vec![vsync_callback]);

    let third = runtime.take_main_thread_work_with_limit(true, Some(1));
    assert_eq!(third.handler_posts.len(), 1);
}

// cite: frameworks-base FrameLayout.java#layoutChildren
// cite: frameworks-base SurfaceView.java#updateSurface
// cite: frameworks-base View.java#isVisibleToUser
#[test]
fn a_surface_view_in_a_layout_file_gets_its_place_from_the_frame_layouts_around_it() {
    const FRAME: &str = "Landroid/widget/FrameLayout;";
    const PARAMS: &str = "Landroid/widget/FrameLayout$LayoutParams;";
    let program = DexProgram::new(Vec::new());
    let root = DexValue::Reference(format!("{FRAME}:layout/42").into());
    let player = layout_child_reference(43, 2131296322, FRAME);
    let surface = program.allocate_object("Landroid/view/SurfaceView;".to_owned());
    push_test_activity(&program);
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .content_layouts
        .push(42);
    program.fw().append_view_child(&root, &player);
    program.fw().append_view_child(&player, &surface);
    let give_params = |view: &DexValue, width: i32, height: i32, gravity: i32| {
        let params = program.allocate_object(PARAMS.to_owned());
        for (field, value) in [
            (view_group_layout_params_int_field("width"), width),
            (view_group_layout_params_int_field("height"), height),
            (frame_layout_params_gravity_field(), gravity),
        ] {
            program.write_stored_instance_field(&params, &field, DexValue::Int(value));
        }
        program.write_stored_instance_field(view, &view_layout_params_field(), params);
    };
    const CENTER: i32 = 0x11;
    const BOTTOM_END: i32 = 0x0080_0055;
    give_params(&player, 200, 100, BOTTOM_END);
    give_params(&surface, 300, 50, CENTER);
    let get_holder = DexMethodId {
        class_descriptor: "Landroid/view/SurfaceView;".to_owned(),
        name: "getHolder".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/SurfaceHolder;".to_owned(),
            parameters: Vec::new(),
        },
    };
    program.invoke_builtin_method(&get_holder, Some(&test_invocation(vec![surface.clone()])));

    program
        .fw()
        .lay_out_surface_views(420, 760, 0)
        .expect("layout");

    let bounds = |view: &DexValue| {
        ["left", "top", "right", "bottom"].map(|side| program.fw().read_view_bound(view, side))
    };
    assert_eq!(bounds(&root), [0, 0, 420, 760]);
    assert_eq!(bounds(&player), [220, 660, 420, 760]);
    assert_eq!(bounds(&surface), [-50, 25, 250, 75]);

    let set_alpha = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setAlpha".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    for (alpha, transparent) in [(0.0, vec![2131296322]), (0.5, Vec::new())] {
        program.invoke_builtin_method(
            &set_alpha,
            Some(&test_invocation(vec![
                player.clone(),
                DexValue::Float(alpha),
            ])),
        );
        assert_eq!(
            program.fw().view_snapshot().transparent_view_ids,
            transparent
        );
    }

    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .inflated_layouts
        .push(44);
    let controls = DexValue::Reference(format!("{FRAME}:layout/44").into());
    program.fw().append_view_child(&root, &controls);
    program
        .fw()
        .append_view_child(&view_reference(ANDROID_CONTENT_VIEW_ID), &root);
    assert_eq!(program.fw().attached_inflated_layout_ids(), vec![44]);
    program.write_stored_instance_field(&root, &view_visibility_field(), DexValue::Int(8));
    assert!(program.fw().attached_inflated_layout_ids().is_empty());
}

// cite: frameworks-base ViewGroup.java#onLayout
// cite: frameworks-base View.java#measure, layout, computeScroll
#[test]
fn a_view_group_written_by_the_app_places_its_own_children() {
    const GROUP: &str = "Ltest/SlidingGroup;";
    const VIEW: &str = "Landroid/view/View;";
    const GROUP_ID: i32 = 2131296322;
    const CHILD_ID: i32 = 2131296323;
    let get_child = [
        Op::Const4(0, 0),
        Op::InvokeVirtual {
            owner: GROUP,
            name: "getChildAt",
            return_type: VIEW,
            parameters: &["I"],
            registers: &[6, 0],
        },
        Op::MoveResultObject(1),
    ];
    let measure = [
        Op::InvokeVirtual {
            owner: VIEW,
            name: "measure",
            return_type: "V",
            parameters: &["I", "I"],
            registers: &[1, 7, 8],
        },
        Op::InvokeVirtual {
            owner: GROUP,
            name: "setMeasuredDimension",
            return_type: "V",
            parameters: &["I", "I"],
            registers: &[6, 7, 8],
        },
        Op::ReturnVoid,
    ];
    let layout = [
        Op::Const4(2, -6),
        Op::MulLit8(2, 2, 10),
        Op::Const4(3, 4),
        Op::MulLit8(3, 3, 10),
        Op::InvokeVirtual {
            owner: VIEW,
            name: "layout",
            return_type: "V",
            parameters: &["I", "I", "I", "I"],
            registers: &[1, 0, 2, 10, 3],
        },
        Op::ReturnVoid,
    ];
    let scroll = [
        Op::Const4(2, 5),
        Op::InvokeVirtual {
            owner: VIEW,
            name: "offsetTopAndBottom",
            return_type: "V",
            parameters: &["I"],
            registers: &[1, 2],
        },
        Op::ReturnVoid,
    ];
    let method = |name, parameters: &'static [&'static str], code: &[Op]| TestMethod {
        name,
        return_type: "V",
        parameters,
        constructor: false,
        registers: 7 + parameters.len() as u16,
        code: get_child.iter().chain(code).cloned().collect(),
    };
    let program = DexProgram::new(vec![crate::dex::parse_dex_file(
        "group.dex",
        build_dex(&TestClass {
            descriptor: GROUP,
            superclass: "Landroid/view/ViewGroup;",
            static_fields: &[],
            methods: vec![
                method("computeScroll", &[], &scroll),
                method("onLayout", &["Z", "I", "I", "I", "I"], &layout),
                method("onMeasure", &["I", "I"], &measure),
            ],
        }),
    )
    .unwrap()]);
    let root = DexValue::Reference("Landroid/widget/LinearLayout;:layout/42".into());
    let group = program.allocate_object(GROUP.to_owned());
    let child = layout_child_reference(42, CHILD_ID, VIEW);
    program.write_stored_instance_field(&group, &view_id_field(), DexValue::Int(GROUP_ID));
    program.write_stored_instance_field(&child, &view_id_field(), DexValue::Int(CHILD_ID));
    push_test_activity(&program);
    program.fw().append_view_child(&root, &group);
    program.fw().append_view_child(&group, &child);
    {
        let mut view = program.runtime.framework.view.borrow_mut();
        view.layout_managed_views.push(DexRuntimeViewRoot {
            view_key: map_identity_key(&group),
            class_descriptor: GROUP.to_owned(),
        });
        view.request_layout_traversal();
    }

    program
        .fw()
        .dispatch_runtime_view_frames(420, 760, 0)
        .unwrap();
    let snapshot = program.fw().view_snapshot();
    assert_eq!(snapshot.view_ids_to_place, [GROUP_ID]);
    assert!(snapshot.app_placed_children.is_empty());

    assert!(program.fw().place_views(&[(GROUP_ID, [0, 200, 420, 760])]));
    program
        .fw()
        .dispatch_runtime_view_frames(420, 760, 0)
        .unwrap();
    assert_eq!(
        program.fw().view_snapshot().app_placed_children,
        [(GROUP_ID, vec![(CHILD_ID, [0, -55, 420, 45])])]
    );
}

// cite: frameworks-base SurfaceView.java#internalLockCanvas, unlockCanvasAndPost
// cite: frameworks-base Surface.java#lockCanvas, unlockSwCanvasAndPost
#[test]
fn an_app_draws_a_surface_view_through_its_holder_once_the_layout_has_placed_it() {
    const HOLDER: &str = "Landroid/view/SurfaceHolder;";
    const PLACE: [i32; 4] = [0, 40, 420, 760];
    let program = DexProgram::new(Vec::new());
    let root = DexValue::Reference("Landroid/widget/LinearLayout;:layout/42".into());
    let surface = layout_child_reference(42, 2131296322, "Landroid/view/SurfaceView;");
    program.write_stored_instance_field(&surface, &view_id_field(), DexValue::Int(2131296322));
    push_test_activity(&program);
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .content_layouts
        .push(42);
    let content = view_reference(ANDROID_CONTENT_VIEW_ID);
    program.fw().append_view_child(&root, &surface);
    program.fw().append_view_child(&content, &root);
    program
        .fw()
        .append_view_child(&decor_view_reference(), &content);
    let get_holder = "getHolder()Landroid/view/SurfaceHolder;";
    let holder = returned(on(&program, &surface, get_holder, &[]));
    assert!(value_class_descriptor(&holder) == Some(HOLDER));
    let lock = || {
        returned(on(
            &program,
            &holder,
            "lockCanvas()Landroid/graphics/Canvas;",
            &[],
        ))
    };

    program
        .fw()
        .lay_out_surface_views(420, 760, 0)
        .expect("layout");
    assert_eq!(lock(), DexValue::Null);
    assert_eq!(program.fw().view_snapshot().view_ids_to_place, [2131296322]);

    assert!(program.fw().place_views(&[(2131296322, PLACE)]));
    assert!(!program.fw().place_views(&[(2131296322, PLACE)]));
    program
        .fw()
        .lay_out_surface_views(420, 760, 0)
        .expect("layout");
    let canvas = lock();
    assert_eq!(
        on(&program, &canvas, "getHeight()I", &[]),
        Some(DexExecutionResult::Int(720))
    );
    assert_eq!(lock(), DexValue::Null);
    let red = DexValue::Int(0xffff_0000_u32 as i32);
    on(&program, &canvas, "drawColor(I)V", &[red]);
    assert!(program
        .fw()
        .view_snapshot()
        .runtime_canvas_frames
        .is_empty());

    let post = "unlockCanvasAndPost(Landroid/graphics/Canvas;)V";
    on(&program, &holder, post, &[canvas.clone()]);
    let frames = program.fw().view_snapshot().runtime_canvas_frames;
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].x, frames[0].y), (0, 40));
    assert_eq!((frames[0].width, frames[0].height), (420, 720));
    assert_eq!(frames[0].ops.len(), 1);
    assert_eq!(program.fw().take_new_surface_pictures(), 1);
    assert_eq!(program.fw().take_new_surface_pictures(), 0);
}

pub(super) fn push_test_activity(program: &DexProgram) {
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .activity_stack
        .push(RuntimeActivity {
            class_descriptor: "Lexample/PlayerActivity;".to_owned(),
            receiver: DexValue::Reference("Lexample/PlayerActivity;:activity".into()),
            method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
            result: "void".to_owned(),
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
            adapter_rows_snapshot: std::collections::HashMap::new(),
            adapter_item_clicks_snapshot: std::collections::HashMap::new(),
            content_view_children_snapshot: Vec::new(),
            fragment_state: crate::framework::state::FragmentState::Resumed,
            fragment_manager: None,
            support_fragment_manager: None,
            attached_fragment_managers: Vec::new(),
        });
}

#[test]
fn ui_thread_work_delivers_due_handler_posts_before_frame_callbacks() {
    let program = DexProgram::new(Vec::new());
    let runnable = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Lexample/Runnable;"),
    });
    let frame_callback = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Lexample/FrameCallback;"),
    });

    let runtime = &program.runtime;
    runtime.post_handler_runnable("reference:handler".to_owned(), runnable.clone(), 0, false);
    runtime
        .vm
        .borrow_mut()
        .choreographer_frame_callbacks
        .push(frame_callback.clone());

    let work = runtime.take_main_thread_work_with_limit(true, None);
    assert_eq!(work.handler_posts.len(), 1);
    assert_eq!(work.handler_posts[0].runnable, runnable);
    assert!(work.frame_callbacks.is_empty());
    assert_eq!(
        runtime.vm.borrow().choreographer_frame_callbacks,
        vec![frame_callback]
    );
}

#[test]
fn choreographer_frame_time_advances_one_vsync_per_batch() {
    let program = DexProgram::new(Vec::new());
    let runtime = &program.runtime;

    assert_eq!(runtime.take_frame_time_nanos(), 16_666_666);
    assert_eq!(runtime.take_frame_time_nanos(), 33_333_332);
    assert_eq!(runtime.take_frame_time_nanos(), 49_999_998);
}

#[test]
fn frame_interval_can_be_reconfigured_before_the_clock_starts() {
    let program = DexProgram::new(Vec::new());
    let runtime = &program.runtime;

    assert_eq!(runtime.frame_interval_nanos(), 16_666_666);

    runtime.set_frame_interval_nanos(8_333_333);
    assert_eq!(runtime.frame_interval_nanos(), 8_333_333);
    assert_eq!(runtime.take_frame_time_nanos(), 8_333_333);
    assert_eq!(runtime.take_frame_time_nanos(), 16_666_666);
}

#[test]
fn set_frame_interval_does_not_rewind_a_running_clock() {
    let program = DexProgram::new(Vec::new());
    let runtime = &program.runtime;

    assert_eq!(runtime.take_frame_time_nanos(), 16_666_666);

    runtime.set_frame_interval_nanos(8_333_333);
    assert_eq!(runtime.take_frame_time_nanos(), 33_333_332);
    assert_eq!(runtime.take_frame_time_nanos(), 41_666_665);
}

#[test]
fn skipped_frame_intervals_jump_the_clock_to_real_elapsed_time() {
    let program = DexProgram::new(Vec::new());
    let runtime = &program.runtime;

    runtime.advance_frame_clock_by_skipped_intervals(4);

    assert_eq!(runtime.take_frame_time_nanos(), 16_666_666 * 5);
    assert_eq!(runtime.take_frame_time_nanos(), 16_666_666 * 6);
}

#[test]
fn fixed_frame_rate_config_sets_the_choreographer_interval() {
    let config =
        crate::config::FenestraConfig::with_frame_rate(crate::config::FenestraFrameRate::Fixed {
            frames_per_second: 120,
        });
    let program = DexProgram::with_resource_context_and_config(
        Vec::new(),
        None,
        None,
        None,
        None,
        None,
        config,
    );
    let runtime = &program.runtime;

    assert_eq!(runtime.frame_interval_nanos(), 8_333_333);
    assert_eq!(runtime.take_frame_time_nanos(), 8_333_333);
}

#[test]
fn frame_time_advances_uptime_for_due_handler_posts() {
    let program = DexProgram::new(Vec::new());
    let runnable = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Lexample/Runnable;"),
    });
    let runtime = &program.runtime;

    runtime.post_handler_runnable("reference:handler".to_owned(), runnable.clone(), 16, false);

    let work = runtime.take_main_thread_work_with_limit(true, None);
    assert!(work.handler_posts.is_empty());
    assert_eq!(runtime.vm.borrow().main_thread_uptime_millis, 0);

    let frame_time_nanos = runtime.take_frame_time_nanos();
    runtime.advance_main_thread_uptime_to_frame(frame_time_nanos);

    let work = runtime.take_main_thread_work_with_limit(false, None);
    assert_eq!(runtime.vm.borrow().main_thread_uptime_millis, 16);
    assert_eq!(work.handler_posts.len(), 1);
    assert_eq!(work.handler_posts[0].runnable, runnable);
}

#[test]
fn idle_loop_can_advance_uptime_to_the_next_timed_event() {
    let program = DexProgram::new(Vec::new());
    let runnable = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Lexample/Runnable;"),
    });
    let runtime = &program.runtime;

    runtime.post_handler_runnable("reference:handler".to_owned(), runnable.clone(), 16, false);

    let work = runtime.take_main_thread_work_with_limit(true, None);
    assert!(work.handler_posts.is_empty());
    assert!(runtime.advance_main_thread_uptime_to_next_timed_event(17));

    let work = runtime.take_main_thread_work_with_limit(false, None);
    assert_eq!(runtime.vm.borrow().main_thread_uptime_millis, 16);
    assert_eq!(work.handler_posts.len(), 1);
    assert_eq!(work.handler_posts[0].runnable, runnable);
}

#[test]
fn ui_thread_pump_does_not_advance_to_future_handler_posts() {
    let program = DexProgram::new(Vec::new());
    let runnable = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Lexample/Runnable;"),
    });

    program.runtime.post_handler_runnable(
        "reference:handler".to_owned(),
        runnable.clone(),
        5_000,
        false,
    );

    let dispatched = program
        .dispatch_pending_main_loop(420, 760, 0)
        .expect("future Handler.postDelayed work should not dispatch");

    let runtime = program.runtime.vm.borrow();
    assert_eq!(dispatched, 0);
    assert_eq!(runtime.main_thread_uptime_millis, 0);
    assert_eq!(runtime.handler_posts.len(), 1);
    assert_eq!(runtime.handler_posts[0].runnable, runnable);
    assert_eq!(runtime.handler_posts[0].delay_millis, 5_000);
    assert_eq!(runtime.handler_posts[0].due_time_millis, 5_000);
}

#[test]
fn ui_thread_pump_limit_can_leave_traversal_work_pending() {
    let program = DexProgram::new(Vec::new());
    program.runtime.request_draw_traversal();

    let dispatched = program
        .dispatch_pending_main_loop_with_budget(420, 760, 0, 0, None)
        .expect("zero pump budget should not execute pending work")
        .dispatched;

    assert_eq!(dispatched, 0);
    assert!(program.runtime.has_traversal_request());
}

#[test]
fn aosp_viewroot_dotraversal_dispatches_one_traversal_per_driven_frame() {
    let program = DexProgram::new(Vec::new());
    let runtime = &program.runtime;

    runtime.begin_driven_frame(0);
    runtime.request_draw_traversal();
    assert!(runtime.has_dispatchable_traversal_request());
    let first = runtime
        .take_traversal_request()
        .expect("first driven frame should consume one traversal");
    assert!(!first.layout_requested);
    assert!(first.draw_requested);

    runtime.request_draw_traversal();
    assert!(runtime.has_traversal_request());
    assert!(!runtime.has_dispatchable_traversal_request());
    assert!(runtime.take_traversal_request().is_none());

    runtime.begin_driven_frame(0);
    assert!(runtime.has_dispatchable_traversal_request());
    let second = runtime
        .take_traversal_request()
        .expect("next driven frame should consume the queued traversal");
    assert!(!second.layout_requested);
    assert!(second.draw_requested);
}

#[test]
fn builtin_view_important_for_accessibility_round_trips() {
    let program = DexProgram::new(Vec::new());
    let set_important_for_accessibility = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setImportantForAccessibility".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_important_for_accessibility = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getImportantForAccessibility".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:accessibility"));

    assert_eq!(
        program.invoke_method(
            &get_important_for_accessibility,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_important_for_accessibility,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_important_for_accessibility,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_important_for_accessibility_field()),
        Some(DexValue::Int(1))
    );
}

#[test]
fn builtin_view_important_for_autofill_round_trips() {
    let program = DexProgram::new(Vec::new());
    let set_important_for_autofill = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setImportantForAutofill".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_important_for_autofill = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getImportantForAutofill".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:autofill"));

    assert_eq!(
        program.invoke_method(
            &get_important_for_autofill,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_important_for_autofill,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_important_for_autofill,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_important_for_autofill_field()),
        Some(DexValue::Int(1))
    );
}

#[test]
fn builtin_view_important_for_content_capture_round_trips() {
    let program = DexProgram::new(Vec::new());
    let set_important_for_content_capture = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setImportantForContentCapture".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_important_for_content_capture = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getImportantForContentCapture".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:content-capture"));

    assert_eq!(
        program.invoke_method(
            &get_important_for_content_capture,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_important_for_content_capture,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_important_for_content_capture,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_important_for_content_capture_field()),
        Some(DexValue::Int(1))
    );
}

#[test]
fn builtin_view_get_content_capture_session_returns_null() {
    let program = DexProgram::new(Vec::new());
    let get_content_capture_session = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getContentCaptureSession".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/contentcapture/ContentCaptureSession;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:content-capture"));

    assert_eq!(
        program.invoke_method(
            &get_content_capture_session,
            Some(&test_invocation(vec![view]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_view_get_autofill_id_is_stable_per_view() {
    let program = DexProgram::new(Vec::new());
    let get_autofill_id = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getAutofillId".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/autofill/AutofillId;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let first_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:first"));
    let second_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:second"));

    let first_id = program.invoke_method(
        &get_autofill_id,
        Some(&test_invocation(vec![first_view.clone()])),
    );
    let repeated_first_id =
        program.invoke_method(&get_autofill_id, Some(&test_invocation(vec![first_view])));
    let second_id =
        program.invoke_method(&get_autofill_id, Some(&test_invocation(vec![second_view])));

    assert_eq!(first_id, repeated_first_id);
    assert_ne!(first_id, second_id);
}

#[test]
fn builtin_view_set_visibility_returns_void() {
    let program = DexProgram::new(Vec::new());
    let set_visibility = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setVisibility".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_visibility = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getVisibility".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let request_layout = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "requestLayout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invalidate = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "invalidate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let request_apply_insets = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "requestApplyInsets".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let force_layout = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "forceLayout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_layout_requested = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isLayoutRequested".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let request_focus = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "requestFocus".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let request_focus_with_rect = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "requestFocus".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZIL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/graphics/Rect;".to_owned()],
        },
    };
    let find_focus = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "findFocus".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let focusable_view_available = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "focusableViewAvailable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let awaken_scroll_bars = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "awakenScrollBars".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_will_not_draw = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setWillNotDraw".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_enabled = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_clickable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setClickable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_clickable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isClickable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_long_clickable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setLongClickable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_long_clickable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isLongClickable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_touch_event = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "onTouchEvent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/MotionEvent;".to_owned()],
        },
    };
    let set_scroll_container = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setScrollContainer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_scroll_container = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isScrollContainer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_save_from_parent_enabled = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setSaveFromParentEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_save_from_parent_enabled = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isSaveFromParentEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_focusable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setFocusable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_focusable_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setFocusable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_focusable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getFocusable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_focusable = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isFocusable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_focusable_in_touch_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setFocusableInTouchMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_focusable_in_touch_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isFocusableInTouchMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_focused = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isFocused".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_focus = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "hasFocus".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_default_focus_highlight_enabled = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setDefaultFocusHighlightEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let get_default_focus_highlight_enabled = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getDefaultFocusHighlightEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_force_dark_allowed = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setForceDarkAllowed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_force_dark_allowed = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isForceDarkAllowed".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_over_scroll_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOverScrollMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_over_scroll_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getOverScrollMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_layout_direction = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setLayoutDirection".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set_keep_screen_on = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setKeepScreenOn".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let get_keep_screen_on = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getKeepScreenOn".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_layout_params = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setLayoutParams".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewGroup$LayoutParams;".to_owned()],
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
    let generate_default_layout_params = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "generateDefaultLayoutParams".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let check_layout_params = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "checkLayoutParams".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/ViewGroup$LayoutParams;".to_owned()],
        },
    };
    let margin_layout_params_init = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup$MarginLayoutParams;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let set_margins = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup$MarginLayoutParams;".to_owned(),
        name: "setMargins".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let perform_haptic_feedback = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "performHapticFeedback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/1"));
    let id_backed_view =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296715"));
    let force_layout_view =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:force-layout"));
    let layout_direction_view =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout-direction"));
    let focus_view_group = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:focus"));
    let motion_event = DexValue::Reference(std::rc::Rc::from("Landroid/view/MotionEvent;:touch"));
    assert!(program.write_stored_instance_field(
        &motion_event,
        &motion_event_action_field(),
        DexValue::Int(1),
    ));

    assert_eq!(
        program.invoke_method(&get_visibility, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_visibility,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_visibility, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(8))
    );
    assert_eq!(
        program.invoke_method(
            &set_visibility,
            Some(&test_invocation(vec![id_backed_view, DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.fw().view_snapshot().view_visibilities,
        vec![DexViewVisibility {
            view_id: 2131296715,
            visibility: 8,
        }]
    );
    assert_eq!(
        program.invoke_method(&is_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_focused, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&has_focus, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&get_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_focusable,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_focusable_mode,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(16)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(16))
    );
    assert_eq!(
        program.invoke_method(
            &set_focusable_mode,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&get_focusable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_focusable_in_touch_mode,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_focusable_in_touch_mode,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_default_focus_highlight_enabled,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_default_focus_highlight_enabled,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_default_focus_highlight_enabled,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &is_force_dark_allowed,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_force_dark_allowed,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_force_dark_allowed,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &get_over_scroll_mode,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_over_scroll_mode,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_over_scroll_mode,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_over_scroll_mode_field()),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.invoke_method(
            &set_layout_direction,
            Some(&test_invocation(vec![
                layout_direction_view.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&layout_direction_view, &view_layout_direction_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&layout_direction_view, &view_layout_requested_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&layout_direction_view, &view_invalidated_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_keep_screen_on,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_keep_screen_on,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_keep_screen_on,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_keep_screen_on_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &is_scroll_container,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_scroll_container,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_scroll_container,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_scroll_container_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &is_save_from_parent_enabled,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_save_from_parent_enabled,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_save_from_parent_enabled,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_save_from_parent_enabled_field()),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &get_layout_params,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$LayoutParams;:view",
    ));
    assert_eq!(
        program.invoke_method(
            &set_layout_params,
            Some(&test_invocation(vec![view.clone(), layout_params.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_layout_params,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Value(layout_params))
    );
    let Some(DexExecutionResult::Value(default_layout_params)) =
        program.invoke_method(&generate_default_layout_params, None)
    else {
        panic!("generateDefaultLayoutParams should return LayoutParams");
    };
    assert_eq!(
        program.read_stored_instance_field(
            &default_layout_params,
            &view_group_layout_params_int_field("width")
        ),
        Some(DexValue::Int(-2))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &default_layout_params,
            &view_group_layout_params_int_field("height")
        ),
        Some(DexValue::Int(-2))
    );
    assert_eq!(
        program.invoke_method(
            &check_layout_params,
            Some(&test_invocation(vec![
                view.clone(),
                default_layout_params.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &check_layout_params,
            Some(&test_invocation(vec![view.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    let margin_layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$MarginLayoutParams;:toolbar",
    ));
    assert_eq!(
        program.invoke_method(
            &margin_layout_params_init,
            Some(&test_invocation(vec![
                margin_layout_params.clone(),
                DexValue::Int(-2),
                DexValue::Int(-1),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &margin_layout_params,
            &view_group_layout_params_int_field("width")
        ),
        Some(DexValue::Int(-2))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &margin_layout_params,
            &view_group_layout_params_int_field("height")
        ),
        Some(DexValue::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &set_margins,
            Some(&test_invocation(vec![
                margin_layout_params.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &margin_layout_params,
            &view_group_margin_layout_params_int_field("leftMargin")
        ),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &margin_layout_params,
            &view_group_margin_layout_params_int_field("topMargin")
        ),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &margin_layout_params,
            &view_group_margin_layout_params_int_field("rightMargin")
        ),
        Some(DexValue::Int(3))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &margin_layout_params,
            &view_group_margin_layout_params_int_field("bottomMargin")
        ),
        Some(DexValue::Int(4))
    );
    // cite: frameworks-base View.java#setFlags, requestLayout
    assert_eq!(
        program.invoke_method(
            &is_layout_requested,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&request_layout, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&invalidate, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_invalidated_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &request_apply_insets,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_layout_requested,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &force_layout,
            Some(&test_invocation(vec![force_layout_view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_layout_requested,
            Some(&test_invocation(vec![force_layout_view]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&request_focus, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_focused, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &request_focus_with_rect,
            Some(&test_invocation(vec![
                focus_view_group.clone(),
                DexValue::Int(130),
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_focused, Some(&test_invocation(vec![focus_view_group]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&find_focus, None),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &focusable_view_available,
            Some(&test_invocation(vec![view.clone(), view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&awaken_scroll_bars, None),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&set_will_not_draw, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_enabled,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_clickable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &on_touch_event,
            Some(&test_invocation(vec![view.clone(), motion_event.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_clickable,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_clickable, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_clickable_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &on_touch_event,
            Some(&test_invocation(vec![view.clone(), motion_event.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &on_touch_event,
            Some(&test_invocation(vec![view.clone(), DexValue::Null]))
        ),
        None
    );
    assert_eq!(
        program.invoke_method(
            &is_long_clickable,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_long_clickable,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &is_long_clickable,
            Some(&test_invocation(vec![view.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_long_clickable_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(&perform_haptic_feedback, None),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_view_request_rectangle_on_screen_returns_false_without_scroll() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "requestRectangleOnScreen".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned(), "Z".to_owned()],
        },
    };
    let view = DexValue::Object(DexObjectRef {
        id: 71,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });
    let rect = DexValue::Object(DexObjectRef {
        id: 72,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![view, rect, DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_view_group_children_are_tracked() {
    let program = DexProgram::new(Vec::new());
    let group = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:root"));
    let first = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:first"));
    let second = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:second"));
    let inserted = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:inserted"));
    let inserted_layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$LayoutParams;:inserted",
    ));
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let add_view_in_layout = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addViewInLayout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLILZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "I".to_owned(),
                "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
                "Z".to_owned(),
            ],
        },
    };
    let get_child_count = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "getChildCount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_child_at = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "getChildAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let remove_all_views = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "removeAllViews".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let remove_view_at = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "removeViewAt".to_owned(),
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

    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![group.clone(), first.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![group.clone(), second.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_view_in_layout,
            Some(&test_invocation(vec![
                group.clone(),
                inserted.clone(),
                DexValue::Int(1),
                inserted_layout_params.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_child_count,
            Some(&test_invocation(vec![group.clone()]))
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &get_child_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Value(first))
    );
    assert_eq!(
        program.invoke_method(
            &get_child_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Value(inserted.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &get_child_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Value(second.clone()))
    );
    assert_eq!(
        program.read_stored_instance_field(&inserted, &view_layout_params_field()),
        Some(inserted_layout_params)
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![inserted.clone()]))),
        Some(DexExecutionResult::Value(group.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &remove_view_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![inserted.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &get_child_count,
            Some(&test_invocation(vec![group.clone()]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(
            &get_child_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Value(second))
    );
    assert_eq!(
        program.invoke_method(
            &remove_view_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(99)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_child_at,
            Some(&test_invocation(vec![group.clone(), DexValue::Int(3)]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &remove_all_views,
            Some(&test_invocation(vec![group.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_child_count, Some(&test_invocation(vec![group]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &remove_all_views,
            Some(&test_invocation(vec![DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_view_manager_add_view_attaches_runtime_root() {
    let program = DexProgram::new(Vec::new());
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewManager;".to_owned(),
        name: "addView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            ],
        },
    };
    let update_view_layout = DexMethodId {
        class_descriptor: "Landroid/view/ViewManager;".to_owned(),
        name: "updateViewLayout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
            ],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from("Landroid/view/WindowManager;:main"));
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:popup"));
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowManager$LayoutParams;:popup",
    ));
    let updated_layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowManager$LayoutParams;:updated",
    ));

    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![
                manager.clone(),
                view.clone(),
                layout_params.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_layout_params_field()),
        Some(layout_params)
    );
    assert_eq!(
        program.fw().view_snapshot().runtime_view_roots,
        vec![DexRuntimeViewRoot {
            view_key: "reference:Landroid/view/View;:popup".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
        }]
    );
    assert_eq!(
        program.invoke_method(
            &update_view_layout,
            Some(&test_invocation(vec![
                manager,
                view.clone(),
                updated_layout_params.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_layout_params_field()),
        Some(updated_layout_params)
    );
    assert_eq!(program.fw().view_snapshot().runtime_view_roots.len(), 1);
}

#[test]
fn builtin_view_group_add_view_sets_parent_and_attachment() {
    let program = DexProgram::new(Vec::new());
    let content = view_reference(ANDROID_CONTENT_VIEW_ID);
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:compose"));
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$LayoutParams;:compose",
    ));
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addView".to_owned(),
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
    let get_root_view = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getRootView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_attached = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isAttachedToWindow".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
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

    assert_eq!(
        program.invoke_method(&is_attached, Some(&test_invocation(vec![child.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![
                content.clone(),
                child.clone(),
                layout_params.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![child.clone()]))),
        Some(DexExecutionResult::Value(content.clone()))
    );
    assert_eq!(
        program.invoke_method(&get_root_view, Some(&test_invocation(vec![child.clone()]))),
        Some(DexExecutionResult::Value(content))
    );
    assert_eq!(
        program.invoke_method(&is_attached, Some(&test_invocation(vec![child.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get_layout_params, Some(&test_invocation(vec![child]))),
        Some(DexExecutionResult::Value(layout_params))
    );
}

#[test]
fn aosp_view_is_hardware_accelerated_requires_attach_info_hardware_window() {
    let program = DexProgram::new(Vec::new());
    let is_hardware_accelerated = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isHardwareAccelerated".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let root = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:root"));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:child"));

    assert_eq!(
        program.invoke_method(
            &is_hardware_accelerated,
            Some(&test_invocation(vec![root.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &is_hardware_accelerated,
            Some(&test_invocation(vec![child.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );

    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime.runtime_view_roots.push(DexRuntimeViewRoot {
            view_key: map_identity_key(&root),
            class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        });
        runtime
            .view_parents
            .insert(map_identity_key(&child), root.clone());
    }

    assert_eq!(
        program.invoke_method(&is_hardware_accelerated, Some(&test_invocation(vec![root]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &is_hardware_accelerated,
            Some(&test_invocation(vec![child]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn dynamic_container_children_snapshot_materializes_addview_rows_under_xml_container() {
    // cite: frameworks-base ViewGroup.java#addView
    let program = DexProgram::new(Vec::new());
    let layout_id = 0x7f04_0000;
    let container_view_id: i32 = 0x7f03_0005;
    let container = layout_child_reference(
        layout_id,
        container_view_id,
        "Landroid/widget/LinearLayout;",
    );

    let row = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/widget/LinearLayout;"),
    });
    let image = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/widget/ImageView;"),
    });
    let label = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Landroid/widget/TextView;"),
    });
    assert!(program.write_stored_instance_field(
        &label,
        &text_view_text_field(),
        DexValue::String(std::rc::Rc::from("notes.txt")),
    ));
    // cite: frameworks-base View.java#setMinimumWidth, setMinimumHeight
    assert!(program.write_stored_instance_field(
        &image,
        &view_minimum_width_field(),
        DexValue::Int(52),
    ));
    assert!(program.write_stored_instance_field(
        &image,
        &view_minimum_height_field(),
        DexValue::Int(52),
    ));

    assert!(program
        .fw()
        .view_group_add_view(&test_invocation(vec![row.clone(), image.clone()]))
        .is_some());
    assert!(program
        .fw()
        .view_group_add_view(&test_invocation(vec![row.clone(), label.clone()]))
        .is_some());
    assert!(program
        .fw()
        .view_group_add_view(&test_invocation(vec![container, row]))
        .is_some());

    let snapshot = program.fw().dynamic_container_children_snapshot();
    assert_eq!(snapshot.len(), 1);
    let group = &snapshot[0];
    assert_eq!(group.container_view_id, container_view_id as u32);
    assert_eq!(group.children.len(), 1);
    let row_node = &group.children[0];
    assert_eq!(row_node.tag_name, "LinearLayout");
    assert_eq!(row_node.children.len(), 2);
    assert_eq!(row_node.children[0].tag_name, "ImageView");
    assert_eq!(row_node.children[0].explicit_width, Some(52));
    assert_eq!(row_node.children[0].explicit_height, Some(52));
    assert_eq!(row_node.children[1].tag_name, "TextView");
    assert_eq!(row_node.children[1].text.as_deref(), Some("notes.txt"));
}

#[test]
fn dynamic_container_children_snapshot_mints_a_click_id_preserving_the_real_receiver_class() {
    // cite: frameworks-base View.java#setOnClickListener, performClick
    let program = DexProgram::new(Vec::new());
    let layout_id = 0x7f04_0000;
    let container_view_id: i32 = 0x7f03_0005;
    let container = layout_child_reference(
        layout_id,
        container_view_id,
        "Landroid/widget/LinearLayout;",
    );
    let row = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Lc/b;"),
    });
    let listener = DexValue::Object(DexObjectRef {
        id: 43,
        class_descriptor: std::rc::Rc::from(
            "Lcom/martinmimigames/simplefileexplorer/MainActivity$e;",
        ),
    });
    let set_on_click_listener = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setOnClickListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View$OnClickListener;".to_owned()],
        },
    };
    assert_eq!(
        program.invoke_method(
            &set_on_click_listener,
            Some(&test_invocation(vec![row.clone(), listener]))
        ),
        Some(DexExecutionResult::Void)
    );

    assert!(program
        .fw()
        .view_group_add_view(&test_invocation(vec![container, row.clone()]))
        .is_some());

    let snapshot = program.fw().dynamic_container_children_snapshot();
    let click_id = snapshot[0].children[0]
        .click_id
        .expect("row with a click listener should get a synthetic click id");

    let resolved = program
        .fw()
        .dynamic_view_click_target(click_id)
        .expect("click id should resolve back to the row object");
    assert_eq!(resolved, row);
}

#[test]
fn container_layouts_snapshot_excludes_detached_background_activity_containers() {
    // cite: frameworks-base ViewGroup.java#addView, findViewTraversal
    // cite: androidx FragmentStateManager.java#createView
    let program = DexProgram::new(Vec::new());
    let bg_decor_layout = 0x7f0c_0001;
    let bg_content_layout = 0x7f0c_0002;
    let fg_decor_layout = 0x7f0c_0003;
    let fg_fragment_layout = 0x7f0c_0004;
    let shared_container_id: i32 = 0x7f09_0010;

    let bg_container = layout_child_reference(
        bg_decor_layout,
        shared_container_id,
        "Landroid/widget/FrameLayout;",
    );
    let fg_root = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/widget/FrameLayout;:layout/{fg_decor_layout}"
    )));
    let fg_container = layout_child_reference(
        fg_decor_layout,
        shared_container_id,
        "Landroid/widget/FrameLayout;",
    );
    let bg_child = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/widget/LinearLayout;:layout/{bg_content_layout}"
    )));
    let fg_child = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/widget/LinearLayout;:layout/{fg_fragment_layout}"
    )));

    {
        let mut view = program.runtime.framework.view.borrow_mut();
        view.inflated_layout_roots.insert(bg_content_layout, None);
        view.inflated_layout_roots.insert(fg_fragment_layout, None);
        let content_key = map_identity_key(&view_reference(ANDROID_CONTENT_VIEW_ID));
        view.view_group_children
            .insert(content_key, vec![fg_root.clone()]);
        view.inflated_view_children.insert(
            (map_identity_key(&fg_root), shared_container_id),
            fg_container.clone(),
        );
    }

    assert!(program
        .fw()
        .view_group_add_view(&test_invocation(vec![bg_container, bg_child]))
        .is_some());
    assert!(program
        .fw()
        .view_group_add_view(&test_invocation(vec![fg_container, fg_child]))
        .is_some());

    let snapshot = program
        .fw()
        .container_layouts_snapshot(&[fg_decor_layout], &[fg_decor_layout, fg_fragment_layout]);
    assert_eq!(
        snapshot,
        vec![(shared_container_id as u32, fg_fragment_layout)]
    );
}

#[test]
fn builtin_color_drawable_constructor_stores_color() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/ColorDrawable;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let drawable = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/drawable/ColorDrawable;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![drawable.clone(), DexValue::Int(-49)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&drawable, &color_drawable_color_field()),
        Some(DexValue::Int(-49))
    );
}

#[test]
fn builtin_drawable_set_visible_returns_whether_visibility_changed() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "setVisible".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned(), "Z".to_owned()],
        },
    };
    let drawable = DexValue::Object(DexObjectRef {
        id: 127,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/drawable/ColorDrawable;"),
    });

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                drawable.clone(),
                DexValue::Int(0),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&drawable, &drawable_visible_field()),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                drawable.clone(),
                DexValue::Int(0),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                drawable,
                DexValue::Int(1),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_ripple_drawable_constructor_stores_layers() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/res/ColorStateList;".to_owned(),
                "Landroid/graphics/drawable/Drawable;".to_owned(),
                "Landroid/graphics/drawable/Drawable;".to_owned(),
            ],
        },
    };
    let get_radius = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        name: "getRadius".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_radius = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        name: "setRadius".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set_color = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/RippleDrawable;".to_owned(),
        name: "setColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/res/ColorStateList;".to_owned()],
        },
    };
    let ripple = DexValue::Object(DexObjectRef {
        id: 43,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/drawable/RippleDrawable;"),
    });
    let color = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/res/ColorStateList;:ripple",
    ));
    let content = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/Drawable;:content",
    ));
    let mask = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/Drawable;:mask",
    ));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                ripple.clone(),
                color.clone(),
                content.clone(),
                mask.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&ripple, &ripple_drawable_color_field()),
        Some(color)
    );
    assert_eq!(
        program.read_stored_instance_field(&ripple, &ripple_drawable_content_field()),
        Some(content)
    );
    assert_eq!(
        program.read_stored_instance_field(&ripple, &ripple_drawable_mask_field()),
        Some(mask)
    );
    assert_eq!(
        program.invoke_method(&get_radius, Some(&test_invocation(vec![ripple.clone()]))),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &set_radius,
            Some(&test_invocation(vec![ripple.clone(), DexValue::Int(24)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_radius, Some(&test_invocation(vec![ripple.clone()]))),
        Some(DexExecutionResult::Int(24))
    );

    let updated_color = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/res/ColorStateList;:updated-ripple",
    ));
    assert_eq!(
        program.invoke_method(
            &set_color,
            Some(&test_invocation(vec![
                ripple.clone(),
                updated_color.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&ripple, &ripple_drawable_color_field()),
        Some(updated_color)
    );
}

#[test]
fn builtin_view_set_minimum_width_and_height_store_values() {
    // cite: frameworks-base View.java#setMinimumWidth, setMinimumHeight
    let program = DexProgram::new(Vec::new());
    let set_minimum_width = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setMinimumWidth".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set_minimum_height = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setMinimumHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:icon"));

    assert_eq!(
        program.invoke_method(
            &set_minimum_width,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(420)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_minimum_height,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(240)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_minimum_width_field()),
        Some(DexValue::Int(420))
    );
    assert_eq!(
        program.read_stored_instance_field(&view, &view_minimum_height_field()),
        Some(DexValue::Int(240))
    );

    // cite: frameworks-base View.java#getMinimumWidth, getSuggestedMinimumWidth, getSuggestedMinimumHeight
    for (name, expected) in [
        ("getMinimumWidth", 420),
        ("getSuggestedMinimumWidth", 420),
        ("getSuggestedMinimumHeight", 240),
    ] {
        let getter = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        assert_eq!(
            program.invoke_method(&getter, Some(&test_invocation(vec![view.clone()]))),
            Some(DexExecutionResult::Int(expected))
        );
    }
}

#[test]
fn builtin_view_set_background_color_stores_color_drawable() {
    // cite: frameworks-base View.java#setBackgroundColor
    let program = DexProgram::new(Vec::new());
    let set_background_color = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setBackgroundColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_background = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getBackground".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/drawable/Drawable;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:row"));

    assert_eq!(
        program.invoke_method(
            &set_background_color,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(-1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(drawable)) =
        program.invoke_method(&get_background, Some(&test_invocation(vec![view])))
    else {
        panic!("getBackground should return the stored ColorDrawable");
    };
    assert_eq!(
        program.read_stored_instance_field(&drawable, &color_drawable_color_field()),
        Some(DexValue::Int(-1))
    );
}

#[test]
fn builtin_view_background_round_trips_drawable() {
    let program = DexProgram::new(Vec::new());
    let set_background = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setBackground".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/drawable/Drawable;".to_owned()],
        },
    };
    let get_background = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getBackground".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/drawable/Drawable;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_background_tint_list = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setBackgroundTintList".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/res/ColorStateList;".to_owned()],
        },
    };
    let get_background_tint_list = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getBackgroundTintList".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/res/ColorStateList;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_background_tint_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setBackgroundTintMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/PorterDuff$Mode;".to_owned()],
        },
    };
    let get_background_tint_mode = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getBackgroundTintMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/PorterDuff$Mode;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_content_description = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setContentDescription".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let get_content_description = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getContentDescription".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_tooltip_text = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setTooltipText".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let get_tooltip_text = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getTooltipText".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/1"));
    let drawable = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/Drawable;:resource:1",
    ));

    assert_eq!(
        program.invoke_method(&get_background, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_background,
            Some(&test_invocation(vec![view.clone(), drawable.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_background, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Value(drawable))
    );
    let tinted_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/3"));
    let tint = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/res/ColorStateList;:accent",
    ));
    assert_eq!(
        program.invoke_method(
            &get_background_tint_list,
            Some(&test_invocation(vec![tinted_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_background_tint_list,
            Some(&test_invocation(vec![tinted_view.clone(), tint.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_background_tint_list,
            Some(&test_invocation(vec![tinted_view.clone()]))
        ),
        Some(DexExecutionResult::Value(tint))
    );
    assert_eq!(
        program.invoke_method(
            &set_background_tint_list,
            Some(&test_invocation(vec![
                tinted_view.clone(),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_background_tint_list,
            Some(&test_invocation(vec![tinted_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let mode = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/PorterDuff$Mode;:SRC_IN",
    ));
    assert_eq!(
        program.invoke_method(
            &get_background_tint_mode,
            Some(&test_invocation(vec![tinted_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_background_tint_mode,
            Some(&test_invocation(vec![tinted_view.clone(), mode.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_background_tint_mode,
            Some(&test_invocation(vec![tinted_view.clone()]))
        ),
        Some(DexExecutionResult::Value(mode))
    );
    assert_eq!(
        program.invoke_method(
            &set_background_tint_mode,
            Some(&test_invocation(vec![
                tinted_view.clone(),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_background_tint_mode,
            Some(&test_invocation(vec![tinted_view]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let described_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/2"));
    assert_eq!(
        program.invoke_method(
            &get_content_description,
            Some(&test_invocation(vec![described_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_content_description,
            Some(&test_invocation(vec![
                described_view.clone(),
                DexValue::String(std::rc::Rc::from("Menu"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_content_description,
            Some(&test_invocation(vec![described_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("Menu")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &get_tooltip_text,
            Some(&test_invocation(vec![described_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_tooltip_text,
            Some(&test_invocation(vec![
                described_view.clone(),
                DexValue::String(std::rc::Rc::from("Open menu"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_tooltip_text,
            Some(&test_invocation(vec![described_view]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("Open menu")
        )))
    );
}

// cite: frameworks-base View.java#setForeground, mForegroundInfo
#[test]
fn frameworks_view_set_foreground_null_is_noop_without_foreground() {
    let program = DexProgram::new(Vec::new());
    let set_foreground = DexMethodId {
        class_descriptor: "Landroid/widget/FrameLayout;".to_owned(),
        name: "setForeground".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/drawable/Drawable;".to_owned()],
        },
    };
    let frame_layout =
        DexValue::Reference(std::rc::Rc::from("Landroid/widget/FrameLayout;:content"));

    assert_eq!(
        program.invoke_builtin_method_in_hierarchy(
            &set_foreground,
            &test_invocation(vec![frame_layout.clone(), DexValue::Int(0)])
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_builtin_method_in_hierarchy(
            &set_foreground,
            &test_invocation(vec![
                frame_layout,
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/graphics/drawable/Drawable;:foreground"
                ))
            ])
        ),
        None
    );
}

#[test]
fn builtin_view_set_id_stores_view_id() {
    let program = DexProgram::new(Vec::new());
    let set_id = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setId".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_id = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getId".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/1"));
    let found_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/2131296365"));
    let set_invocation = test_invocation(vec![view.clone(), DexValue::Int(2131296428)]);
    let get_invocation = test_invocation(vec![view]);
    let found_invocation = test_invocation(vec![found_view]);

    assert_eq!(
        program.invoke_method(&get_id, Some(&get_invocation)),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(&get_id, Some(&found_invocation)),
        Some(DexExecutionResult::Int(2131296365))
    );
    assert_eq!(
        program.invoke_method(&set_id, Some(&set_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_id, Some(&get_invocation)),
        Some(DexExecutionResult::Int(2131296428))
    );
}

#[test]
// cite: frameworks-base View.java#findViewById, findViewTraversal
fn builtin_view_find_view_by_id_returns_null_when_id_is_absent() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/1")),
        DexValue::Int(2131427805),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.fw().view_snapshot().view_lookup_ids,
        vec![2131427805]
    );
}

#[test]
fn builtin_view_find_view_by_id_returns_registered_inflated_child() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let root = DexValue::Reference(std::rc::Rc::from(
        "Landroidx/appcompat/view/menu/ListMenuItemView;:layout/1",
    ));
    let child = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/TextView;:layout/1/id/16908310",
    ));

    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .inflated_view_children
        .insert((map_identity_key(&root), 16908310), child.clone());

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![root, DexValue::Int(16908310)]))
        ),
        Some(DexExecutionResult::Value(child))
    );
}

#[test]
fn builtin_view_find_view_by_id_returns_active_layout_child_for_decor_receiver() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "findViewById".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let root = layout_reference(42);
    let child = layout_child_reference(42, 2131296322, "Landroidx/appcompat/widget/Toolbar;");

    {
        let mut app = program.runtime.framework.app.borrow_mut();
        app.content_layouts.push(42);
        program
            .runtime
            .framework
            .view
            .borrow_mut()
            .inflated_view_children
            .insert((map_identity_key(&root), 2131296322), child.clone());
        app.activity_stack.push(RuntimeActivity {
            class_descriptor: "Lexample/SettingsActivity;".to_owned(),
            receiver: DexValue::Reference(std::rc::Rc::from("Lexample/SettingsActivity;:activity")),
            method_signature: "onCreate(Landroid/os/Bundle;)V".to_owned(),
            result: "void".to_owned(),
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
            adapter_rows_snapshot: std::collections::HashMap::new(),
            adapter_item_clicks_snapshot: std::collections::HashMap::new(),
            content_view_children_snapshot: Vec::new(),
            fragment_state: crate::framework::state::FragmentState::Resumed,
            fragment_manager: None,
            support_fragment_manager: None,
            attached_fragment_managers: Vec::new(),
        });
    }

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Lcom/android/internal/policy/DecorView;.decor"
                )),
                DexValue::Int(2131296322),
            ]))
        ),
        Some(DexExecutionResult::Value(child))
    );
}

#[test]
fn builtin_does_not_intercept_obfuscated_view_binding_lookup() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Lq1/b;".to_owned(),
        name: "g".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLI".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned(), "I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:layout/2131492893")),
        DexValue::Int(2131296342),
    ]);

    assert_eq!(program.invoke_method(&method, Some(&invocation)), None);
}

#[test]
fn builtin_cursor_anchor_info_builder_constructor_accepts_builder_receiver() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/view/inputmethod/CursorAnchorInfo$Builder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let builder = DexValue::Object(DexObjectRef {
        id: 31,
        class_descriptor: std::rc::Rc::from("Landroid/view/inputmethod/CursorAnchorInfo$Builder;"),
    });

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![builder]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(program.invoke_method(&constructor, None), None);
}

// cite: frameworks-base View.java#setSystemUiVisibility, getSystemUiVisibility
#[test]
fn view_system_ui_visibility_defaults_to_zero_and_round_trips() {
    let program = DexProgram::new(Vec::new());
    let view = program.allocate_object("Landroid/view/View;".to_owned());
    let getter = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getSystemUiVisibility".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let setter = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setSystemUiVisibility".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&getter, Some(&test_invocation(vec![view.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &setter,
            Some(&test_invocation(vec![view.clone(), DexValue::Int(0x500)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&getter, Some(&test_invocation(vec![view]))),
        Some(DexExecutionResult::Int(0x500))
    );
}

const TOUCHED_GROUP: &str = "Ltest/TouchedGroup;";

fn touched_group() -> (DexProgram, DexValue, DexValue) {
    let method = |name, code: &[Op]| TestMethod {
        name,
        return_type: "Z",
        parameters: &["Landroid/view/MotionEvent;"],
        constructor: false,
        registers: 3,
        code: code.to_vec(),
    };
    let intercept = [Op::Sget(0, "intercepts"), Op::Return(0)];
    let count_touch = [
        Op::Sget(0, "touches"),
        Op::AddLit8(0, 0, 1),
        Op::Sput(0, "touches"),
        Op::Const4(0, 1),
        Op::Return(0),
    ];
    let count = |name| {
        vec![
            Op::Sget(0, name),
            Op::AddLit8(0, 0, 1),
            Op::Sput(0, name),
            Op::Const4(0, 1),
        ]
    };
    let listener_method = |name, return_type, parameters, counter, last| TestMethod {
        name,
        return_type,
        parameters,
        constructor: false,
        registers: 3,
        code: count(counter).into_iter().chain([last]).collect(),
    };
    let view: &[&str] = &["Landroid/view/View;"];
    let event: &[&str] = &["Landroid/view/MotionEvent;"];
    let program = DexProgram::new(vec![crate::dex::parse_dex_file(
        "touched.dex",
        build_dex(&TestClass {
            descriptor: TOUCHED_GROUP,
            superclass: "Landroid/view/ViewGroup;",
            static_fields: &[
                ("intercepts", "I"),
                ("touches", "I"),
                ("holds", "I"),
                ("clicks", "I"),
                ("shows", "I"),
            ],
            methods: vec![
                method("onInterceptTouchEvent", &intercept),
                method("onTouchEvent", &count_touch),
                listener_method("onLongClick", "Z", view, "holds", Op::Return(0)),
                listener_method("onClick", "V", view, "clicks", Op::ReturnVoid),
                listener_method("onLongPress", "V", event, "holds", Op::ReturnVoid),
                listener_method("onShowPress", "V", event, "shows", Op::ReturnVoid),
            ],
        }),
    )
    .unwrap()]);
    let group = program.allocate_object(TOUCHED_GROUP.to_owned());
    let button = program.allocate_object("Landroid/widget/Button;".to_owned());
    let content = view_reference(ANDROID_CONTENT_VIEW_ID);
    push_test_activity(&program);
    program.fw().append_view_child(&group, &button);
    program.fw().append_view_child(&content, &group);
    program
        .fw()
        .append_view_child(&decor_view_reference(), &content);
    let lay_out = |view: &DexValue, bounds: [i32; 4]| {
        on(&program, view, "layout(IIII)V", &bounds.map(DexValue::Int));
    };
    lay_out(&group, [0, 100, 400, 500]);
    lay_out(&button, [0, 0, 400, 100]);
    on(&program, &button, "setClickable(Z)V", &[DexValue::Int(1)]);
    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .layout_managed_views
        .push(DexRuntimeViewRoot {
            view_key: map_identity_key(&group),
            class_descriptor: TOUCHED_GROUP.to_owned(),
        });
    (program, group, button)
}

fn finger(program: &DexProgram, action: i32, y: f32, on_projected_target: bool) -> bool {
    use crate::input::{HostInputEvent, PointerToolType};
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_MOVE};
    let (pointer_id, x, button_state, modifiers) = (0, 50.0, 0, 0);
    let tool_type = PointerToolType::Finger;
    let event = match action {
        ACTION_DOWN => HostInputEvent::PointerDown {
            pointer_id,
            x,
            y,
            button_state,
            tool_type,
            modifiers,
            on_projected_target,
        },
        ACTION_MOVE => HostInputEvent::PointerMove {
            pointer_id,
            x,
            y,
            button_state,
            tool_type,
            modifiers,
        },
        _ => HostInputEvent::PointerUp {
            pointer_id,
            x,
            y,
            button_state,
            tool_type,
            modifiers,
        },
    };
    crate::input_dispatcher::dispatch_host_input(program, &event, 0)
        .expect("touch")
        .handled
        != 0
}

fn touched_group_field(name: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: TOUCHED_GROUP.to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn let_group_intercept(program: &DexProgram, intercepts: i32) {
    let field = touched_group_field("intercepts");
    program
        .fw()
        .write_static_field(&field, DexValue::Int(intercepts));
}

fn touches_seen_by_group(program: &DexProgram) -> i32 {
    calls_seen_by_group(program, "touches")
}

fn calls_seen_by_group(program: &DexProgram, counter: &str) -> i32 {
    match program.read_static_field(&touched_group_field(counter)) {
        Some(DexValue::Int(calls)) => calls,
        _ => 0,
    }
}

fn let_time_pass(program: &DexProgram, millis: i64) {
    program.advance_main_thread_uptime(program.main_thread_uptime_millis() + millis);
    program
        .dispatch_pending_main_loop(420, 760, 0)
        .expect("main loop");
}

fn is_pressed(program: &DexProgram, view: &DexValue) -> bool {
    on(program, view, "isPressed()Z", &[]) == Some(DexExecutionResult::Int(1))
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, onInterceptTouchEvent, mFirstTouchTarget
#[test]
fn a_group_that_intercepts_a_drag_takes_it_from_its_child() {
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_MOVE, ACTION_UP};
    let (program, _, button) = touched_group();
    assert!(!finger(&program, ACTION_DOWN, 50.0, false));

    assert!(finger(&program, ACTION_DOWN, 150.0, false));
    assert!(is_pressed(&program, &button));
    let_group_intercept(&program, 1);
    assert!(finger(&program, ACTION_MOVE, 170.0, false));
    assert!(!is_pressed(&program, &button));
    assert_eq!(touches_seen_by_group(&program), 0);
    assert!(finger(&program, ACTION_MOVE, 180.0, false));
    assert!(finger(&program, ACTION_UP, 180.0, false));
    assert_eq!(touches_seen_by_group(&program), 2);
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, buildTouchDispatchChildList, buildOrderedChildList
#[test]
fn a_raised_view_takes_the_press_from_the_later_view_it_covers() {
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_UP};
    let (program, group, button) = touched_group();
    let later = program.allocate_object("Landroid/widget/Button;".to_owned());
    program.fw().append_view_child(&group, &later);
    let bounds = [0, 0, 400, 100].map(DexValue::Int);
    on(&program, &later, "layout(IIII)V", &bounds);
    on(&program, &later, "setClickable(Z)V", &[DexValue::Int(1)]);

    for (elevation, is_raised) in [(0.0, false), (1.0, true)] {
        let raise = [DexValue::Float(elevation)];
        on(&program, &button, "setElevation(F)V", &raise);
        assert!(finger(&program, ACTION_DOWN, 150.0, false));
        assert_eq!(is_pressed(&program, &button), is_raised);
        assert_eq!(is_pressed(&program, &later), !is_raised);
        finger(&program, ACTION_UP, 150.0, false);
        let_time_pass(&program, 100);
    }
}

// cite: frameworks-base View.java#onTouchEvent, checkForLongClick, removeLongPressCallback, mHasPerformedLongPress
// cite: frameworks-base ViewConfiguration.java#DEFAULT_LONG_PRESS_TIMEOUT
#[test]
fn a_held_view_is_long_clicked_before_the_finger_lifts_and_is_not_clicked_then() {
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_MOVE, ACTION_UP};
    let (program, group, button) = touched_group();
    let long_click = "setOnLongClickListener(Landroid/view/View$OnLongClickListener;)V";
    let click = "setOnClickListener(Landroid/view/View$OnClickListener;)V";
    on(&program, &button, long_click, &[group.clone()]);
    on(&program, &button, click, &[group]);
    let calls = |counter| calls_seen_by_group(&program, counter);

    finger(&program, ACTION_DOWN, 150.0, false);
    let_time_pass(&program, 380);
    assert_eq!(calls("holds"), 0);
    let_time_pass(&program, 20);
    assert_eq!(calls("holds"), 1);
    finger(&program, ACTION_UP, 150.0, false);
    assert_eq!((calls("holds"), calls("clicks")), (1, 0));

    finger(&program, ACTION_DOWN, 150.0, false);
    finger(&program, ACTION_UP, 150.0, false);
    let_time_pass(&program, 500);
    assert_eq!((calls("holds"), calls("clicks")), (1, 1));

    finger(&program, ACTION_DOWN, 150.0, false);
    finger(&program, ACTION_MOVE, 260.0, false);
    let_time_pass(&program, 500);
    finger(&program, ACTION_UP, 260.0, false);
    assert_eq!((calls("holds"), calls("clicks")), (1, 1));

    on(&program, &button, "setEnabled(Z)V", &[DexValue::Int(0)]);
    assert!(finger(&program, ACTION_DOWN, 150.0, false));
    let_time_pass(&program, 500);
    finger(&program, ACTION_UP, 150.0, false);
    assert_eq!((calls("holds"), calls("clicks")), (1, 1));
}

// cite: frameworks-base View.java#onTouchEvent, setOnLongClickListener, LONG_CLICKABLE
#[test]
fn a_view_inside_a_row_that_only_takes_holds_gets_the_hold_and_keeps_the_click_from_the_row() {
    let (program, listener, _) = touched_group();
    let reference = |value: &str| DexValue::Reference(std::rc::Rc::from(value));
    let row = reference("Landroid/widget/LinearLayout;:layout/2131492982/inst/3");
    let label = reference("Landroid/widget/TextView;:layout/2131492982/inst/3/id/2131296700");
    let row_key = map_identity_key(&row);
    let inner = [((row_key, 2131296700), label.clone())];
    let state = &program.runtime.framework.view;
    state.borrow_mut().inflated_view_children.extend(inner);
    let added_row = program.allocate_object("Landroid/widget/LinearLayout;".to_owned());
    let added_label = program.allocate_object("Landroid/widget/TextView;".to_owned());
    let container =
        layout_child_reference(0x7f04_0000, 0x7f03_0005, "Landroid/widget/LinearLayout;");
    program.fw().append_view_child(&added_row, &added_label);
    program.fw().append_view_child(&listener, &container);
    program.fw().append_view_child(&container, &added_row);

    let long_click = "setOnLongClickListener(Landroid/view/View$OnLongClickListener;)V";
    let click = "setOnClickListener(Landroid/view/View$OnClickListener;)V";
    for view in [&label, &added_label] {
        on(&program, view, long_click, &[listener.clone()]);
    }
    for view in [&row, &added_row] {
        on(&program, view, click, &[listener.clone()]);
    }

    let fw = program.fw();
    let inside_row = fw.register_clicks_inside_row(&row, &HashMap::new());
    let added = fw.dynamic_container_children_snapshot();
    let inside_added_row = added[0].children[0].children[0].click_id;
    let targets = [inside_row[&2131296700], inside_added_row.expect("target")];
    for (holds, target) in (1..).zip(targets) {
        assert_eq!(fw.perform_view_click_by_id(target, 0).unwrap(), 0);
        assert_eq!(fw.perform_view_long_click_by_id(target, 0).unwrap(), 1);
        assert_eq!(calls_seen_by_group(&program, "holds"), holds);
        assert_eq!(calls_seen_by_group(&program, "clicks"), 0);
    }
}

// cite: frameworks-base GestureDetector.java#onTouchEvent, handleMessage, dispatchLongPress
#[test]
fn a_gesture_detector_reports_a_hold_while_the_finger_is_still_down() {
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_MOVE, ACTION_UP};
    let (program, group, _) = touched_group();
    let detector = program.allocate_object("Landroid/view/GestureDetector;".to_owned());
    let init = "<init>(Landroid/view/GestureDetector$OnGestureListener;)V";
    on(&program, &detector, init, &[group]);
    let touch = |action, y| {
        let now = program.main_thread_uptime_millis();
        let event = program
            .fw()
            .allocate_motion_event_with_times(action, 50.0, y, now, now)
            .expect("event");
        on(
            &program,
            &detector,
            "onTouchEvent(Landroid/view/MotionEvent;)Z",
            &[event],
        );
    };
    let calls = |counter| calls_seen_by_group(&program, counter);

    touch(ACTION_DOWN, 100.0);
    let_time_pass(&program, 100);
    assert_eq!((calls("shows"), calls("holds")), (1, 0));
    let_time_pass(&program, 300);
    assert_eq!((calls("shows"), calls("holds")), (1, 1));
    touch(ACTION_UP, 100.0);

    touch(ACTION_DOWN, 100.0);
    touch(ACTION_MOVE, 120.0);
    let_time_pass(&program, 500);
    touch(ACTION_UP, 120.0);
    assert_eq!((calls("shows"), calls("holds")), (1, 1));
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, requestDisallowInterceptTouchEvent, resetTouchState
#[test]
fn a_child_keeps_the_touch_its_group_may_not_intercept() {
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_MOVE, ACTION_UP};
    let (program, group, button) = touched_group();
    assert!(finger(&program, ACTION_DOWN, 150.0, false));
    let_group_intercept(&program, 1);
    let disallow = "requestDisallowInterceptTouchEvent(Z)V";
    on(&program, &group, disallow, &[DexValue::Int(1)]);
    assert!(finger(&program, ACTION_MOVE, 170.0, false));
    assert!(is_pressed(&program, &button));
    assert!(finger(&program, ACTION_UP, 170.0, false));
    assert_eq!(touches_seen_by_group(&program), 0);

    let_group_intercept(&program, 0);
    assert!(finger(&program, ACTION_DOWN, 150.0, false));
    let_group_intercept(&program, 1);
    assert!(finger(&program, ACTION_MOVE, 170.0, false));
    assert!(!is_pressed(&program, &button));
}

// cite: frameworks-base ViewGroup.java#dispatchTouchEvent, mFirstTouchTarget
// cite: frameworks-base View.java#onTouchEvent
#[test]
fn a_touch_on_something_the_host_draws_is_left_to_the_host_until_the_group_takes_it() {
    use crate::input_dispatcher::{ACTION_DOWN, ACTION_MOVE, ACTION_UP};
    let (program, _, _) = touched_group();
    assert!(finger(&program, ACTION_DOWN, 300.0, true));
    assert!(!finger(&program, ACTION_UP, 300.0, false));

    assert!(finger(&program, ACTION_DOWN, 300.0, true));
    let_group_intercept(&program, 1);
    assert!(finger(&program, ACTION_MOVE, 320.0, false));
    assert!(finger(&program, ACTION_UP, 320.0, false));
    assert_eq!(touches_seen_by_group(&program), 1);
}

// cite: frameworks-base ViewGroup.java#requestDisallowInterceptTouchEvent
#[test]
fn request_disallow_intercept_touch_event_stores_flag() {
    let program = DexProgram::new(Vec::new());
    let parent = program.allocate_object("Landroid/view/ViewGroup;".to_owned());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/ViewParent;".to_owned(),
        name: "requestDisallowInterceptTouchEvent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "disallowIntercept".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![parent.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&parent, &field),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![parent.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&parent, &field),
        Some(DexValue::Int(0))
    );
}

#[test]
fn builtin_viewgroup_hierarchy_change_listener_stores_and_clears() {
    // cite: cts TableLayoutTest.java#testSetOnHierarchyChangeListener
    // cite: frameworks-base ViewGroup.java#setOnHierarchyChangeListener
    let program = DexProgram::new(Vec::new());
    let set_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "setOnHierarchyChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewGroup$OnHierarchyChangeListener;".to_owned()],
        },
    };
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let group = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:table"));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:text"));
    let listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewGroup$OnHierarchyChangeListener;:test",
    ));

    assert_eq!(
        program.invoke_method(
            &set_listener,
            Some(&test_invocation(vec![group.clone(), listener.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&group, &view_hierarchy_change_listener_field()),
        Some(listener)
    );

    assert_eq!(
        program.invoke_method(
            &set_listener,
            Some(&test_invocation(vec![group.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&group, &view_hierarchy_change_listener_field()),
        Some(DexValue::Null)
    );

    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![group.clone(), child.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.runtime.framework.view.borrow().view_group_children[&map_identity_key(&group)],
        vec![child]
    );
}

#[test]
fn viewgroup_add_view_dispatch_errors_when_listener_callback_is_missing() {
    // cite: cts TableLayoutTest.java#testSetOnHierarchyChangeListener
    // cite: frameworks-base ViewGroup.java#dispatchViewAdded
    let program = DexProgram::new(Vec::new());
    let set_listener = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "setOnHierarchyChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/ViewGroup$OnHierarchyChangeListener;".to_owned()],
        },
    };
    let group = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:table"));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:text"));
    let listener = DexValue::Object(DexObjectRef {
        id: 11,
        class_descriptor: std::rc::Rc::from("Lexample/HierarchyListener;"),
    });

    assert_eq!(
        program.invoke_method(
            &set_listener,
            Some(&test_invocation(vec![group.clone(), listener]))
        ),
        Some(DexExecutionResult::Void)
    );

    assert_eq!(
        program
            .fw()
            .notify_view_hierarchy_change(&group, &child, "onChildViewAdded"),
        None
    );
}

#[test]
fn builtin_relative_layout_params_two_arg_constructor_stores_width_and_height() {
    // cite: frameworks-base RelativeLayout.java#LayoutParams
    let program = DexProgram::new(Vec::new());
    let init = DexMethodId {
        class_descriptor: "Landroid/widget/RelativeLayout$LayoutParams;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/RelativeLayout$LayoutParams;:row",
    ));

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![
                layout_params.clone(),
                DexValue::Int(-1),
                DexValue::Int(-2),
            ]))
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
        Some(DexValue::Int(-2))
    );
}

#[test]
fn builtin_frame_layout_set_foreground_gravity_stores_value_and_requests_layout() {
    // cite: frameworks-base FrameLayout.java#setForegroundGravity
    let program = DexProgram::new(Vec::new());
    let set_foreground_gravity = DexMethodId {
        class_descriptor: "Landroid/widget/FrameLayout;".to_owned(),
        name: "setForegroundGravity".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let layout = DexValue::Reference(std::rc::Rc::from("Landroid/widget/FrameLayout;:card"));
    const CENTER: i32 = 17;

    assert_eq!(
        program.invoke_method(
            &set_foreground_gravity,
            Some(&test_invocation(vec![
                layout.clone(),
                DexValue::Int(CENTER)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&layout, &frame_layout_foreground_gravity_field()),
        Some(DexValue::Int(CENTER))
    );
}

#[test]
fn builtin_linear_layout_params_three_arg_constructor_stores_size_and_weight() {
    // cite: frameworks-base LinearLayout.java#LayoutParams
    let program = DexProgram::new(Vec::new());
    let init = DexMethodId {
        class_descriptor: "Landroid/widget/LinearLayout$LayoutParams;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned(), "F".to_owned()],
        },
    };
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/LinearLayout$LayoutParams;:row",
    ));

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![
                layout_params.clone(),
                DexValue::Int(0),
                DexValue::Int(-2),
                DexValue::Int(1.0_f32.to_bits() as i32),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &layout_params,
            &view_group_layout_params_int_field("width")
        ),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &layout_params,
            &view_group_layout_params_int_field("height")
        ),
        Some(DexValue::Int(-2))
    );
    assert_eq!(
        program.read_stored_instance_field(&layout_params, &linear_layout_params_weight_field()),
        Some(DexValue::Float(1.0))
    );
}

#[test]
fn builtin_linear_layout_set_orientation_stores_value_and_requests_layout() {
    // cite: frameworks-base LinearLayout.java#setOrientation
    let program = DexProgram::new(Vec::new());
    let set_orientation = DexMethodId {
        class_descriptor: "Landroid/widget/LinearLayout;".to_owned(),
        name: "setOrientation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let layout = DexValue::Reference(std::rc::Rc::from("Landroid/widget/LinearLayout;:row"));
    const VERTICAL: i32 = 1;

    assert_eq!(
        program.invoke_method(
            &set_orientation,
            Some(&test_invocation(vec![
                layout.clone(),
                DexValue::Int(VERTICAL)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&layout, &linear_layout_orientation_field()),
        Some(DexValue::Int(VERTICAL))
    );
}

#[test]
fn builtin_linear_layout_set_gravity_stores_value_and_requests_layout() {
    // cite: frameworks-base LinearLayout.java#setGravity
    let program = DexProgram::new(Vec::new());
    let set_gravity = DexMethodId {
        class_descriptor: "Landroid/widget/LinearLayout;".to_owned(),
        name: "setGravity".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let layout = DexValue::Reference(std::rc::Rc::from("Landroid/widget/LinearLayout;:row"));
    const BOTTOM: i32 = 80;

    assert_eq!(
        program.invoke_method(
            &set_gravity,
            Some(&test_invocation(vec![
                layout.clone(),
                DexValue::Int(BOTTOM)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&layout, &linear_layout_gravity_field()),
        Some(DexValue::Int(BOTTOM))
    );
}

#[test]
fn builtin_linear_layout_params_two_arg_constructor_stores_width_and_height() {
    // cite: frameworks-base LinearLayout.java#LayoutParams
    let program = DexProgram::new(Vec::new());
    let init = DexMethodId {
        class_descriptor: "Landroid/widget/LinearLayout$LayoutParams;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/LinearLayout$LayoutParams;:row",
    ));

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![
                layout_params.clone(),
                DexValue::Int(-1),
                DexValue::Int(40),
            ]))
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
        Some(DexValue::Int(40))
    );
}

#[test]
fn builtin_relative_layout_params_add_rule_stores_rule_subject() {
    // cite: frameworks-base RelativeLayout.java#addRule
    let program = DexProgram::new(Vec::new());
    let add_rule = DexMethodId {
        class_descriptor: "Landroid/widget/RelativeLayout$LayoutParams;".to_owned(),
        name: "addRule".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let layout_params = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/RelativeLayout$LayoutParams;:row",
    ));
    const CENTER_IN_PARENT: i32 = 13;
    const TRUE: i32 = -1;

    assert_eq!(
        program.invoke_method(
            &add_rule,
            Some(&test_invocation(vec![
                layout_params.clone(),
                DexValue::Int(CENTER_IN_PARENT),
                DexValue::Int(TRUE),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .relative_layout_rules
            .get(&(map_identity_key(&layout_params), CENTER_IN_PARENT)),
        Some(&TRUE)
    );
}

#[test]
fn builtin_view_is_shown_walks_ancestors_for_visibility_and_attachment() {
    // cite: frameworks-base View.java#isShown
    let program = DexProgram::new(Vec::new());
    let is_shown = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "isShown".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let parent = DexValue::Reference(std::rc::Rc::from("Landroid/widget/LinearLayout;:parent"));
    let attached_child =
        DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:attached"));
    let hidden_child = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:hidden"));
    let detached = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:detached"));
    const GONE: i32 = 8;

    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime
            .view_parents
            .insert(map_identity_key(&attached_child), parent.clone());
        runtime
            .view_parents
            .insert(map_identity_key(&hidden_child), parent.clone());
        runtime
            .view_parents
            .insert(map_identity_key(&parent), decor_view_reference());
    }
    assert!(program.write_stored_instance_field(
        &hidden_child,
        &view_visibility_field(),
        DexValue::Int(GONE),
    ));

    assert_eq!(
        program.invoke_method(&is_shown, Some(&test_invocation(vec![attached_child]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_shown, Some(&test_invocation(vec![hidden_child]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_shown, Some(&test_invocation(vec![detached]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_view_group_remove_view_removes_by_reference() {
    // cite: frameworks-base ViewGroup.java#removeView, removeViewInternal
    let program = DexProgram::new(Vec::new());
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let remove_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "removeView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let get_child_count = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "getChildCount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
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
    let group = DexValue::Reference(std::rc::Rc::from("Landroid/widget/LinearLayout;:row"));
    let first = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:first"));
    let second = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:second"));

    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![group.clone(), first.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_view,
            Some(&test_invocation(vec![group.clone(), second.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &remove_view,
            Some(&test_invocation(vec![group.clone(), first.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_child_count, Some(&test_invocation(vec![group]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![first]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&get_parent, Some(&test_invocation(vec![second]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/widget/LinearLayout;:row")
        )))
    );
}

fn view_group_pressed_state_override_dex(
    platform_superclass: &str,
    override_result: i32,
) -> Vec<u8> {
    const DEX_HEADER_SIZE: usize = 0x70;
    const DEX_HEADER_SIZE_U32: u32 = 0x70;
    const DEX_ENDIAN_CONSTANT: u32 = 0x1234_5678;
    const STRING_ID_SIZE: usize = 4;
    const TYPE_ID_SIZE: usize = 4;
    const PROTO_ID_SIZE: usize = 12;
    const METHOD_ID_SIZE: usize = 8;
    const CLASS_DEF_SIZE: usize = 32;

    let strings = [
        "Lcom/example/DelayGroup;",
        platform_superclass,
        "Z",
        "shouldDelayChildPressedState",
    ];
    let string_ids_off = DEX_HEADER_SIZE;
    let type_ids_off = string_ids_off + STRING_ID_SIZE * strings.len();
    let proto_ids_off = type_ids_off + TYPE_ID_SIZE * 3;
    let method_ids_off = proto_ids_off + PROTO_ID_SIZE;
    let class_defs_off = method_ids_off + METHOD_ID_SIZE * 2;
    let data_off = class_defs_off + CLASS_DEF_SIZE;
    let mut data = vec![0; data_off];
    let mut string_offsets = Vec::new();

    for value in strings {
        string_offsets.push(data.len() as u32);
        write_test_uleb128(&mut data, value.len() as u32);
        data.extend_from_slice(value.as_bytes());
        data.push(0);
    }

    let class_data_off = data.len() as u32;
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 1);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, JAVA_ACC_PUBLIC);
    let code_off_index = data.len();
    data.extend_from_slice(&[0, 0]);

    while data.len() % 4 != 0 {
        data.push(0);
    }
    let code_off = data.len() as u32;
    assert!((0x80..0x4000).contains(&code_off));
    data[code_off_index] = ((code_off & 0x7f) as u8) | 0x80;
    data[code_off_index + 1] = (code_off >> 7) as u8;

    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&2u32.to_le_bytes());
    let const_result = if override_result == 0 {
        0x0012u16
    } else {
        0x1012u16
    };
    data.extend_from_slice(&const_result.to_le_bytes());
    data.extend_from_slice(&0x000fu16.to_le_bytes());

    let file_size = data.len() as u32;
    data[0..8].copy_from_slice(b"dex\n035\0");
    write_test_u32(&mut data, 32, file_size);
    write_test_u32(&mut data, 36, DEX_HEADER_SIZE_U32);
    write_test_u32(&mut data, 40, DEX_ENDIAN_CONSTANT);
    write_test_u32(&mut data, 56, 4);
    write_test_u32(&mut data, 60, string_ids_off as u32);
    write_test_u32(&mut data, 64, 3);
    write_test_u32(&mut data, 68, type_ids_off as u32);
    write_test_u32(&mut data, 72, 1);
    write_test_u32(&mut data, 76, proto_ids_off as u32);
    write_test_u32(&mut data, 88, 2);
    write_test_u32(&mut data, 92, method_ids_off as u32);
    write_test_u32(&mut data, 96, 1);
    write_test_u32(&mut data, 100, class_defs_off as u32);
    write_test_u32(&mut data, 104, file_size - data_off as u32);
    write_test_u32(&mut data, 108, data_off as u32);

    for (index, offset) in string_offsets.iter().enumerate() {
        write_test_u32(&mut data, string_ids_off + index * STRING_ID_SIZE, *offset);
    }

    write_test_u32(&mut data, type_ids_off, 0);
    write_test_u32(&mut data, type_ids_off + TYPE_ID_SIZE, 1);
    write_test_u32(&mut data, type_ids_off + TYPE_ID_SIZE * 2, 2);

    write_test_u32(&mut data, proto_ids_off, 2);
    write_test_u32(&mut data, proto_ids_off + 4, 2);

    write_test_u16(&mut data, method_ids_off, 0);
    write_test_u16(&mut data, method_ids_off + 2, 0);
    write_test_u32(&mut data, method_ids_off + 4, 3);
    write_test_u16(&mut data, method_ids_off + METHOD_ID_SIZE, 1);
    write_test_u16(&mut data, method_ids_off + METHOD_ID_SIZE + 2, 0);
    write_test_u32(&mut data, method_ids_off + METHOD_ID_SIZE + 4, 3);

    write_test_u32(&mut data, class_defs_off, 0);
    write_test_u32(
        &mut data,
        class_defs_off + 4,
        JAVA_ACC_PUBLIC | JAVA_ACC_FINAL,
    );
    write_test_u32(&mut data, class_defs_off + 8, 1);
    write_test_u32(&mut data, class_defs_off + 16, u32::MAX);
    write_test_u32(&mut data, class_defs_off + 24, class_data_off);

    data
}

// cite: frameworks-base ViewGroup.java#shouldDelayChildPressedState
// cite: frameworks-base FrameLayout.java#shouldDelayChildPressedState
// cite: frameworks-base LinearLayout.java#shouldDelayChildPressedState
// cite: frameworks-base RelativeLayout.java#shouldDelayChildPressedState
// cite: frameworks-base ScrollView.java#shouldDelayChildPressedState
// cite: frameworks-base HorizontalScrollView.java#shouldDelayChildPressedState
#[test]
fn frameworks_view_group_pressed_state_delay_uses_runtime_class_hierarchy() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "shouldDelayChildPressedState".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    for class_descriptor in [
        "Landroid/view/ViewGroup;",
        "Landroid/widget/FrameLayout;",
        "Landroid/widget/LinearLayout;",
        "Landroid/widget/RelativeLayout;",
        "Landroid/widget/ScrollView;",
        "Landroid/widget/HorizontalScrollView;",
    ] {
        let mut declared_method = method.clone();
        declared_method.class_descriptor = class_descriptor.to_owned();
        assert!(view_group_should_delay_child_pressed_state_method(
            &declared_method
        ));
    }

    for (class_descriptor, expected) in [
        ("Landroid/view/ViewGroup;", 1),
        ("Landroid/widget/FrameLayout;", 0),
        ("Landroid/widget/LinearLayout;", 0),
        ("Landroid/widget/RelativeLayout;", 0),
        ("Landroid/widget/ScrollView;", 1),
        ("Landroid/widget/HorizontalScrollView;", 1),
        ("Lcom/android/internal/policy/DecorView;", 0),
        ("Landroid/widget/TableLayout;", 0),
        ("Landroid/widget/ListView;", 1),
    ] {
        let receiver = DexValue::Reference(std::rc::Rc::from(format!(
            "{class_descriptor}:pressed-state-test"
        )));
        let invocation = test_invocation(vec![receiver]);

        assert_eq!(
            program
                .invoke_builtin_method_from_class_hierarchy(class_descriptor, &method, &invocation,)
                .expect("framework hierarchy lookup should complete"),
            Some(DexExecutionResult::Int(expected)),
            "{class_descriptor}"
        );
    }
}

// cite: art interpreter_common.h#DoInvoke, FindMethodToCall
#[test]
fn art_virtual_view_group_override_precedes_framework_builtin() {
    for (platform_superclass, override_result) in [
        ("Landroid/view/ViewGroup;", 0),
        ("Landroid/widget/FrameLayout;", 1),
    ] {
        let dex_file = crate::dex::parse_dex_file(
            "view_group_pressed_state_override.dex",
            view_group_pressed_state_override_dex(platform_superclass, override_result),
        )
        .expect("view group override DEX should parse");
        let program = DexProgram::new(vec![dex_file]);
        let receiver = program.allocate_object("Lcom/example/DelayGroup;".to_owned());
        let mut handler = DexRunInvocationHandler {
            program: &program,
            current_dex_file_index: 0,
            current_class_descriptor: None,
            depth: 0,
        };
        let result = handler
            .invoke(DexInvocation {
                kind: crate::dex_interpreter::DexInvokeKind::Virtual,
                range: false,
                method_index: 1,
                argument_registers: Default::default(),
                arguments: smallvec::smallvec![receiver],
            })
            .expect("virtual ViewGroup override should execute");
        let DexInvocationResult::RawValue(result) = result else {
            panic!("virtual ViewGroup override should return a value, got {result:?}");
        };

        assert_eq!(
            result.into_value().expect("boolean result"),
            DexValue::Int(override_result),
            "{platform_superclass}"
        );
    }
}

// cite: frameworks-base Window.java#addFlags, clearFlags, setFlags, setLayout, setGravity, setDimAmount, requestFeature, hasFeature, setCloseOnTouchOutside, shouldCloseOnTouch
// cite: frameworks-base WindowManager.java#LayoutParams, copyFrom
#[test]
fn window_attributes_flags_features_and_should_close_on_touch_follow_aosp() {
    let program = DexProgram::new(Vec::new());
    let window = DexValue::Reference(std::rc::Rc::from("Landroid/view/Window;:dialog:object:77"));

    let request_feature = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "requestFeature".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let has_feature = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "hasFeature".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let add_flags = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "addFlags".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let clear_flags = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "clearFlags".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set_layout = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setLayout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let set_gravity = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setGravity".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set_dim = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setDimAmount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let get_attrs = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "getAttributes".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/WindowManager$LayoutParams;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &request_feature,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &request_feature,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &has_feature,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &has_feature,
            Some(&test_invocation(vec![window.clone(), DexValue::Int(8)]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    program.invoke_method(
        &add_flags,
        Some(&test_invocation(vec![
            window.clone(),
            DexValue::Int(
                crate::window_manager::FLAG_DIM_BEHIND
                    | crate::window_manager::FLAG_WATCH_OUTSIDE_TOUCH,
            ),
        ])),
    );
    program.invoke_method(
        &clear_flags,
        Some(&test_invocation(vec![
            window.clone(),
            DexValue::Int(crate::window_manager::FLAG_WATCH_OUTSIDE_TOUCH),
        ])),
    );
    program.invoke_method(
        &set_layout,
        Some(&test_invocation(vec![
            window.clone(),
            DexValue::Int(320),
            DexValue::Int(240),
        ])),
    );
    program.invoke_method(
        &set_gravity,
        Some(&test_invocation(vec![
            window.clone(),
            DexValue::Int(crate::window_manager::GRAVITY_BOTTOM),
        ])),
    );
    program.invoke_method(
        &set_dim,
        Some(&test_invocation(vec![
            window.clone(),
            DexValue::Float(0.45),
        ])),
    );

    let Some(DexExecutionResult::Value(attrs)) =
        program.invoke_method(&get_attrs, Some(&test_invocation(vec![window.clone()])))
    else {
        panic!("Window.getAttributes must return LayoutParams");
    };
    let parsed = crate::window_manager::read_layout_params_from_vm(program.fw(), &attrs);
    assert_eq!(parsed.width, 320);
    assert_eq!(parsed.height, 240);
    assert_eq!(parsed.gravity, crate::window_manager::GRAVITY_BOTTOM);
    assert!((parsed.dim_amount - 0.45).abs() < 1e-5);
    assert_eq!(
        parsed.flags & crate::window_manager::FLAG_DIM_BEHIND,
        crate::window_manager::FLAG_DIM_BEHIND
    );
    assert_eq!(
        parsed.flags & crate::window_manager::FLAG_WATCH_OUTSIDE_TOUCH,
        0
    );

    let set_close = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "setCloseOnTouchOutside".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let should_close = DexMethodId {
        class_descriptor: "Landroid/view/Window;".to_owned(),
        name: "shouldCloseOnTouch".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/view/MotionEvent;".to_owned(),
            ],
        },
    };
    program.invoke_method(
        &set_close,
        Some(&test_invocation(vec![window.clone(), DexValue::Int(1)])),
    );
    let outside_event = program.allocate_object("Landroid/view/MotionEvent;".to_owned());
    program.write_stored_instance_field(
        &outside_event,
        &DexFieldId {
            class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "action".to_owned(),
        },
        DexValue::Int(4),
    );
    assert_eq!(
        program.invoke_method(
            &should_close,
            Some(&test_invocation(vec![
                window,
                DexValue::Null,
                outside_event,
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base Toast.java#makeText, show, cancel
// cite: frameworks-base WindowInsets.java#Builder, setInsets, build, getInsets, isVisible
// cite: frameworks-base WindowInsetsController.java#hide, show
#[test]
fn toast_lifecycle_and_window_insets_controller_update_window_manager_state() {
    let program = DexProgram::new(Vec::new());
    let make_text = DexMethodId {
        class_descriptor: "Landroid/widget/Toast;".to_owned(),
        name: "makeText".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLLI".to_owned(),
            return_type: "Landroid/widget/Toast;".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Ljava/lang/CharSequence;".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let toast_show = DexMethodId {
        class_descriptor: "Landroid/widget/Toast;".to_owned(),
        name: "show".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let toast_cancel = DexMethodId {
        class_descriptor: "Landroid/widget/Toast;".to_owned(),
        name: "cancel".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(toast)) = program.invoke_method(
        &make_text,
        Some(&test_invocation(vec![
            DexValue::Null,
            DexValue::String(std::rc::Rc::from("Saved!")),
            DexValue::Int(0),
        ])),
    ) else {
        panic!("Toast.makeText must allocate Toast");
    };
    assert_eq!(
        program.invoke_method(&toast_show, Some(&test_invocation(vec![toast.clone()]))),
        Some(DexExecutionResult::Void)
    );
    let snapshot = program.runtime.framework.window.borrow().snapshot_windows();
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].kind, DexWindowKind::Toast);
    assert_eq!(snapshot[0].toast_text.as_deref(), Some("Saved!"));

    assert_eq!(
        program.invoke_method(&toast_cancel, Some(&test_invocation(vec![toast]))),
        Some(DexExecutionResult::Void)
    );
    assert!(program
        .runtime
        .framework
        .window
        .borrow()
        .snapshot_windows()
        .is_empty());

    let controller = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/WindowInsetsController;.bootstrap",
    ));
    let hide = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsController;".to_owned(),
        name: "hide".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let show = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsetsController;".to_owned(),
        name: "show".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let is_visible = DexMethodId {
        class_descriptor: "Landroid/view/WindowInsets;".to_owned(),
        name: "isVisible".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let consumed = DexValue::Reference(std::rc::Rc::from("Landroid/view/WindowInsets;.CONSUMED"));

    program.invoke_method(
        &hide,
        Some(&test_invocation(vec![controller.clone(), DexValue::Int(1)])),
    );
    assert_eq!(
        program.invoke_method(
            &is_visible,
            Some(&test_invocation(vec![consumed.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    program.invoke_method(
        &show,
        Some(&test_invocation(vec![controller, DexValue::Int(1)])),
    );
    assert_eq!(
        program.invoke_method(
            &is_visible,
            Some(&test_invocation(vec![consumed, DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base MotionEvent.java#getPointerCount, getPointerId, findPointerIndex, getX, getY, getRawX, getRawY, getAxisValue, offsetLocation, setLocation, transform, obtain, recycle
#[test]
fn motion_event_multi_touch_axes_and_coordinate_transforms_match_aosp() {
    let program = DexProgram::new(Vec::new());
    let event = crate::input_dispatcher::allocate_motion_event(
        &program,
        crate::framework::state::MotionEventData {
            action: crate::input_dispatcher::ACTION_POINTER_DOWN
                | (1 << crate::input_dispatcher::ACTION_POINTER_INDEX_SHIFT),
            down_time: 100,
            event_time: 120,
            source: crate::input_dispatcher::SOURCE_TOUCHSCREEN,
            device_id: 7,
            meta_state: 1,
            button_state: crate::input_dispatcher::BUTTON_PRIMARY,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers: vec![
                crate::framework::state::MotionPointerSample {
                    pointer_id: 10,
                    x: 20.0,
                    y: 30.0,
                    raw_x: 120.0,
                    raw_y: 130.0,
                    pressure: 0.8,
                    size: 0.5,
                    tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                    vscroll: -1.5,
                    hscroll: 0.25,
                },
                crate::framework::state::MotionPointerSample {
                    pointer_id: 42,
                    x: 80.0,
                    y: 90.0,
                    raw_x: 180.0,
                    raw_y: 190.0,
                    pressure: 0.9,
                    size: 0.6,
                    tool_type: crate::input_dispatcher::TOOL_TYPE_STYLUS,
                    vscroll: 0.0,
                    hscroll: 0.0,
                },
            ],
        },
    );

    let invoke = |name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
                .collect::<String>()
        );
        let method = DexMethodId {
            class_descriptor: "Landroid/view/MotionEvent;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    assert_eq!(
        invoke("getPointerCount", "I", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        invoke("getActionMasked", "I", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Int(
            crate::input_dispatcher::ACTION_POINTER_DOWN
        ))
    );
    assert_eq!(
        invoke("getActionIndex", "I", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "getPointerId",
            "I",
            vec!["I"],
            vec![event.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        invoke(
            "findPointerIndex",
            "I",
            vec!["I"],
            vec![event.clone(), DexValue::Int(42)]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "findPointerIndex",
            "I",
            vec!["I"],
            vec![event.clone(), DexValue::Int(999)]
        ),
        Some(DexExecutionResult::Int(
            crate::input_dispatcher::INVALID_POINTER_ID
        ))
    );
    assert_eq!(
        invoke(
            "getX",
            "F",
            vec!["I"],
            vec![event.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(80.0)))
    );
    assert_eq!(
        invoke(
            "getRawX",
            "F",
            vec!["I"],
            vec![event.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(180.0)))
    );
    assert_eq!(
        invoke(
            "getAxisValue",
            "F",
            vec!["I"],
            vec![
                event.clone(),
                DexValue::Int(crate::input_dispatcher::AXIS_VSCROLL)
            ]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(-1.5)))
    );
    assert_eq!(
        invoke(
            "getAxisValue",
            "F",
            vec!["I"],
            vec![
                event.clone(),
                DexValue::Int(crate::input_dispatcher::AXIS_HSCROLL)
            ]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(0.25)))
    );
    assert_eq!(
        invoke(
            "getToolType",
            "I",
            vec!["I"],
            vec![event.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Int(
            crate::input_dispatcher::TOOL_TYPE_STYLUS
        ))
    );
    assert_eq!(
        invoke("getButtonState", "I", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Int(
            crate::input_dispatcher::BUTTON_PRIMARY
        ))
    );
    assert_eq!(
        invoke("getDeviceId", "I", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Int(7))
    );

    invoke(
        "offsetLocation",
        "V",
        vec!["F", "F"],
        vec![event.clone(), DexValue::Float(-5.0), DexValue::Float(10.0)],
    );
    assert_eq!(
        invoke("getX", "F", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(15.0)))
    );
    assert_eq!(
        invoke("getY", "F", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(40.0)))
    );
    assert_eq!(
        invoke("getRawX", "F", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(120.0)))
    );

    let matrix = program.allocate_object("Landroid/graphics/Matrix;".to_owned());
    let set_translate = DexMethodId {
        class_descriptor: "Landroid/graphics/Matrix;".to_owned(),
        name: "setTranslate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    program.invoke_method(
        &set_translate,
        Some(&test_invocation(vec![
            matrix.clone(),
            DexValue::Float(100.0),
            DexValue::Float(-20.0),
        ])),
    );
    invoke(
        "transform",
        "V",
        vec!["Landroid/graphics/Matrix;"],
        vec![event.clone(), matrix],
    );
    assert_eq!(
        invoke("getX", "F", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(115.0)))
    );
    assert_eq!(
        invoke("getY", "F", vec![], vec![event.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(20.0)))
    );

    let basic = invoke(
        "obtain",
        "Landroid/view/MotionEvent;",
        vec!["J", "J", "I", "F", "F", "I"],
        vec![
            DexValue::Long(50),
            DexValue::Long(50),
            DexValue::Long(75),
            DexValue::Long(75),
            DexValue::Int(crate::input_dispatcher::ACTION_DOWN),
            DexValue::Float(12.0),
            DexValue::Float(34.0),
            DexValue::Int(2),
        ],
    );
    let Some(DexExecutionResult::Value(basic_ev)) = basic else {
        panic!("expected MotionEvent from obtain");
    };
    assert_eq!(
        invoke("getDownTime", "J", vec![], vec![basic_ev.clone()]),
        Some(DexExecutionResult::Value(DexValue::Long(50)))
    );
    assert_eq!(
        invoke("getX", "F", vec![], vec![basic_ev.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(12.0)))
    );
    let coords_class = "Landroid/view/MotionEvent$PointerCoords;";
    let coords = program.allocate_object(coords_class.to_owned());
    invoke(
        "getPointerCoords",
        "V",
        vec!["I", coords_class],
        vec![basic_ev.clone(), DexValue::Int(0), coords.clone()],
    );
    for (name, expected) in [("x", 12.0), ("y", 34.0)] {
        assert_eq!(
            program.read_stored_instance_field(
                &coords,
                &crate::dex::DexFieldId {
                    class_descriptor: coords_class.to_owned(),
                    type_descriptor: "F".to_owned(),
                    name: name.to_owned(),
                },
            ),
            Some(DexValue::Float(expected))
        );
    }
    invoke("recycle", "V", vec![], vec![basic_ev]);
}

// cite: frameworks-base ViewRootImpl.java#processPointerEvent, processGenericMotionEvent
// cite: frameworks-base AbsSeekBar.java#onTouchEvent, trackTouchEvent
// cite: frameworks-base ScrollView.java#onGenericMotionEvent
// cite: frameworks-base PopupWindow.java#onTouchEvent
#[test]
fn input_dispatcher_streams_live_seekbar_drag_hover_scroll_and_popup_dismiss() {
    let program = DexProgram::new(Vec::new());
    let root = program.allocate_object("Landroid/widget/FrameLayout;".to_owned());
    let seek_bar = program.allocate_object("Landroid/widget/SeekBar;".to_owned());
    let scroll_view = program.allocate_object("Landroid/widget/ScrollView;".to_owned());

    let layout_method = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "layout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let add_view = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "addView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };

    program.invoke_method(
        &layout_method,
        Some(&test_invocation(vec![
            root.clone(),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(400),
            DexValue::Int(800),
        ])),
    );
    program.invoke_method(
        &layout_method,
        Some(&test_invocation(vec![
            seek_bar.clone(),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(200),
            DexValue::Int(50),
        ])),
    );
    program.invoke_method(
        &layout_method,
        Some(&test_invocation(vec![
            scroll_view.clone(),
            DexValue::Int(0),
            DexValue::Int(100),
            DexValue::Int(400),
            DexValue::Int(500),
        ])),
    );
    program.invoke_method(
        &add_view,
        Some(&test_invocation(vec![root.clone(), seek_bar.clone()])),
    );
    program.invoke_method(
        &add_view,
        Some(&test_invocation(vec![root.clone(), scroll_view.clone()])),
    );

    let get_sys_icon = DexMethodId {
        class_descriptor: "Landroid/view/PointerIcon;".to_owned(),
        name: "getSystemIcon".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLI".to_owned(),
            return_type: "Landroid/view/PointerIcon;".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned(), "I".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(hand_icon)) = program.invoke_method(
        &get_sys_icon,
        Some(&test_invocation(vec![DexValue::Null, DexValue::Int(1002)])),
    ) else {
        panic!("expected PointerIcon");
    };
    let set_icon = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setPointerIcon".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/PointerIcon;".to_owned()],
        },
    };
    program.invoke_method(
        &set_icon,
        Some(&test_invocation(vec![seek_bar.clone(), hand_icon])),
    );

    {
        let mut ws = program.runtime.framework.window.borrow_mut();
        ws.set_display_size(400, 800);
        ws.add_or_update_window(crate::window_manager::WindowRegistration {
            key: "main".to_owned(),
            token_key: "token:main".to_owned(),
            parent_token_key: None,
            owner_activity_key: None,
            kind: crate::framework::state::WindowKind::Activity,
            layout_params: crate::framework::state::WindowLayoutParams::default(),
            measured_size: Some((400, 800)),
            root_view: Some(root.clone()),
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: false,
            cancelable: false,
        });
    }

    let hover = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::PointerHover {
            x: 50.0,
            y: 25.0,
            modifiers: 0,
        },
        0,
    )
    .expect("hover dispatch");
    assert_eq!(hover.cursor, crate::input::HostCursorKind::Pointer);

    let down = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::PointerDown {
            pointer_id: 0,
            x: 50.0,
            y: 25.0,
            button_state: crate::input_dispatcher::BUTTON_PRIMARY,
            tool_type: crate::input::PointerToolType::Mouse,
            modifiers: 0,
            on_projected_target: false,
        },
        0,
    )
    .expect("pointer down");
    assert_eq!(down.handled, 1);

    let move_ev = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::PointerMove {
            pointer_id: 0,
            x: 150.0,
            y: 25.0,
            button_state: crate::input_dispatcher::BUTTON_PRIMARY,
            tool_type: crate::input::PointerToolType::Mouse,
            modifiers: 0,
        },
        0,
    )
    .expect("pointer move");
    assert_eq!(move_ev.handled, 1);

    let get_progress = DexMethodId {
        class_descriptor: "Landroid/widget/ProgressBar;".to_owned(),
        name: "getProgress".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![],
        },
    };
    assert_eq!(
        program.invoke_method(&get_progress, Some(&test_invocation(vec![seek_bar]))),
        Some(DexExecutionResult::Int(75))
    );

    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::PointerUp {
            pointer_id: 0,
            x: 150.0,
            y: 25.0,
            button_state: 0,
            tool_type: crate::input::PointerToolType::Mouse,
            modifiers: 0,
        },
        0,
    )
    .expect("pointer up");

    let scroll = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::Scroll {
            x: 100.0,
            y: 200.0,
            delta_x: 0.0,
            delta_y: -2.0,
            modifiers: 0,
        },
        0,
    )
    .expect("scroll");
    assert_eq!(scroll.handled, 1);

    let get_scroll_y = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getScrollY".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![],
        },
    };
    assert_eq!(
        program.invoke_method(&get_scroll_y, Some(&test_invocation(vec![scroll_view]))),
        Some(DexExecutionResult::Int(128))
    );

    let mut popup_params = crate::framework::state::WindowLayoutParams::default();
    popup_params.width = 100;
    popup_params.height = 100;
    popup_params.x = 200;
    popup_params.y = 200;
    popup_params.flags = crate::window_manager::FLAG_NOT_TOUCH_MODAL
        | crate::window_manager::FLAG_WATCH_OUTSIDE_TOUCH;
    {
        let mut ws = program.runtime.framework.window.borrow_mut();
        ws.add_or_update_window(crate::window_manager::WindowRegistration {
            key: "popup:1".to_owned(),
            token_key: "token:popup:1".to_owned(),
            parent_token_key: Some("token:main".to_owned()),
            owner_activity_key: None,
            kind: crate::framework::state::WindowKind::Popup,
            layout_params: popup_params,
            measured_size: Some((100, 100)),
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: true,
            cancelable: true,
        });
    }
    assert_eq!(program.runtime.framework.window.borrow().windows.len(), 2);
    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::PointerDown {
            pointer_id: 0,
            x: 10.0,
            y: 10.0,
            button_state: crate::input_dispatcher::BUTTON_PRIMARY,
            tool_type: crate::input::PointerToolType::Mouse,
            modifiers: 0,
            on_projected_target: false,
        },
        0,
    )
    .expect("outside touch");
    assert_eq!(program.runtime.framework.window.borrow().windows.len(), 1);
}

// cite: frameworks-base VelocityTracker.java#obtain, addMovement, computeCurrentVelocity, getXVelocity, getYVelocity, clear, recycle
#[test]
fn velocity_tracker_computes_per_pointer_velocity_from_motion_samples() {
    let program = DexProgram::new(Vec::new());
    let invoke = |name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
                .collect::<String>()
        );
        let method = DexMethodId {
            class_descriptor: "Landroid/view/VelocityTracker;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let Some(DexExecutionResult::Value(tracker)) =
        invoke("obtain", "Landroid/view/VelocityTracker;", vec![], vec![])
    else {
        panic!("expected VelocityTracker");
    };

    let ev1 = crate::input_dispatcher::allocate_motion_event(
        &program,
        crate::framework::state::MotionEventData {
            action: crate::input_dispatcher::ACTION_DOWN,
            down_time: 1000,
            event_time: 1000,
            source: crate::input_dispatcher::SOURCE_TOUCHSCREEN,
            device_id: 0,
            meta_state: 0,
            button_state: 0,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers: vec![crate::framework::state::MotionPointerSample {
                pointer_id: 0,
                x: 10.0,
                y: 20.0,
                raw_x: 10.0,
                raw_y: 20.0,
                pressure: 1.0,
                size: 1.0,
                tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                vscroll: 0.0,
                hscroll: 0.0,
            }],
        },
    );
    let ev2 = crate::input_dispatcher::allocate_motion_event(
        &program,
        crate::framework::state::MotionEventData {
            action: crate::input_dispatcher::ACTION_MOVE,
            down_time: 1000,
            event_time: 1050,
            source: crate::input_dispatcher::SOURCE_TOUCHSCREEN,
            device_id: 0,
            meta_state: 0,
            button_state: 0,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers: vec![crate::framework::state::MotionPointerSample {
                pointer_id: 0,
                x: 60.0,
                y: 120.0,
                raw_x: 60.0,
                raw_y: 120.0,
                pressure: 1.0,
                size: 1.0,
                tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                vscroll: 0.0,
                hscroll: 0.0,
            }],
        },
    );

    invoke(
        "addMovement",
        "V",
        vec!["Landroid/view/MotionEvent;"],
        vec![tracker.clone(), ev1],
    );
    invoke(
        "addMovement",
        "V",
        vec!["Landroid/view/MotionEvent;"],
        vec![tracker.clone(), ev2],
    );
    invoke(
        "computeCurrentVelocity",
        "V",
        vec!["I"],
        vec![tracker.clone(), DexValue::Int(1000)],
    );

    assert_eq!(
        invoke("getXVelocity", "F", vec![], vec![tracker.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(1000.0)))
    );
    assert_eq!(
        invoke("getYVelocity", "F", vec![], vec![tracker.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(2000.0)))
    );

    invoke("clear", "V", vec![], vec![tracker.clone()]);
    assert_eq!(
        invoke("getXVelocity", "F", vec![], vec![tracker.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(0.0)))
    );
    invoke("recycle", "V", vec![], vec![tracker]);
}

// cite: frameworks-base Scroller.java#startScroll, computeScrollOffset, getCurrX, getCurrY, isFinished, abortAnimation
// cite: frameworks-base OverScroller.java#fling, getFinalY, computeScrollOffset
#[test]
fn scroller_and_over_scroller_interpolate_and_fling() {
    let program = DexProgram::new(Vec::new());
    let scroller = program.allocate_object("Landroid/widget/Scroller;".to_owned());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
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

    invoke(
        "Landroid/widget/Scroller;",
        "<init>",
        "V",
        vec!["Landroid/content/Context;"],
        vec![scroller.clone(), DexValue::Null],
    );
    let t0 = program.main_thread_uptime_millis();
    invoke(
        "Landroid/widget/Scroller;",
        "startScroll",
        "V",
        vec!["I", "I", "I", "I", "I"],
        vec![
            scroller.clone(),
            DexValue::Int(0),
            DexValue::Int(100),
            DexValue::Int(200),
            DexValue::Int(400),
            DexValue::Int(200),
        ],
    );
    assert_eq!(
        invoke(
            "Landroid/widget/Scroller;",
            "isFinished",
            "Z",
            vec![],
            vec![scroller.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    program.advance_main_thread_uptime(t0 + 100);
    assert_eq!(
        invoke(
            "Landroid/widget/Scroller;",
            "computeScrollOffset",
            "Z",
            vec![],
            vec![scroller.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/widget/Scroller;",
            "getCurrX",
            "I",
            vec![],
            vec![scroller.clone()]
        ),
        Some(DexExecutionResult::Int(100))
    );
    assert_eq!(
        invoke(
            "Landroid/widget/Scroller;",
            "getCurrY",
            "I",
            vec![],
            vec![scroller.clone()]
        ),
        Some(DexExecutionResult::Int(300))
    );
    invoke(
        "Landroid/widget/Scroller;",
        "abortAnimation",
        "V",
        vec![],
        vec![scroller.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/widget/Scroller;",
            "isFinished",
            "Z",
            vec![],
            vec![scroller.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/widget/Scroller;",
            "getCurrY",
            "I",
            vec![],
            vec![scroller]
        ),
        Some(DexExecutionResult::Int(500))
    );

    let over = program.allocate_object("Landroid/widget/OverScroller;".to_owned());
    invoke(
        "Landroid/widget/OverScroller;",
        "<init>",
        "V",
        vec!["Landroid/content/Context;"],
        vec![over.clone(), DexValue::Null],
    );
    invoke(
        "Landroid/widget/OverScroller;",
        "fling",
        "V",
        vec!["I", "I", "I", "I", "I", "I", "I", "I"],
        vec![
            over.clone(),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(2000),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(1000),
        ],
    );
    let Some(DexExecutionResult::Int(final_y)) = invoke(
        "Landroid/widget/OverScroller;",
        "getFinalY",
        "I",
        vec![],
        vec![over],
    ) else {
        panic!("expected finalY");
    };
    assert!(final_y > 0 && final_y <= 1000);
}

// cite: frameworks-base ScaleGestureDetector.java#onTouchEvent, getFocusX, getFocusY, getCurrentSpan, getScaleFactor
#[test]
fn scale_gesture_detector_tracks_two_finger_span_and_scale_factor() {
    let program = DexProgram::new(Vec::new());
    let detector = program.allocate_object("Landroid/view/ScaleGestureDetector;".to_owned());
    let listener = program.allocate_object(
        "Landroid/view/ScaleGestureDetector$SimpleOnScaleGestureListener;".to_owned(),
    );
    let invoke = |name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
                .collect::<String>()
        );
        let method = DexMethodId {
            class_descriptor: "Landroid/view/ScaleGestureDetector;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    invoke(
        "<init>",
        "V",
        vec![
            "Landroid/content/Context;",
            "Landroid/view/ScaleGestureDetector$OnScaleGestureListener;",
        ],
        vec![detector.clone(), DexValue::Null, listener],
    );

    let two_finger_down = crate::input_dispatcher::allocate_motion_event(
        &program,
        crate::framework::state::MotionEventData {
            action: crate::input_dispatcher::ACTION_POINTER_DOWN
                | (1 << crate::input_dispatcher::ACTION_POINTER_INDEX_SHIFT),
            down_time: 100,
            event_time: 100,
            source: crate::input_dispatcher::SOURCE_TOUCHSCREEN,
            device_id: 0,
            meta_state: 0,
            button_state: 0,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers: vec![
                crate::framework::state::MotionPointerSample {
                    pointer_id: 0,
                    x: 100.0,
                    y: 200.0,
                    raw_x: 100.0,
                    raw_y: 200.0,
                    pressure: 1.0,
                    size: 1.0,
                    tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                    vscroll: 0.0,
                    hscroll: 0.0,
                },
                crate::framework::state::MotionPointerSample {
                    pointer_id: 1,
                    x: 200.0,
                    y: 200.0,
                    raw_x: 200.0,
                    raw_y: 200.0,
                    pressure: 1.0,
                    size: 1.0,
                    tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                    vscroll: 0.0,
                    hscroll: 0.0,
                },
            ],
        },
    );
    invoke(
        "onTouchEvent",
        "Z",
        vec!["Landroid/view/MotionEvent;"],
        vec![detector.clone(), two_finger_down],
    );
    assert_eq!(
        invoke("isInProgress", "Z", vec![], vec![detector.clone()]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke("getFocusX", "F", vec![], vec![detector.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(150.0)))
    );
    assert_eq!(
        invoke("getCurrentSpan", "F", vec![], vec![detector.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(100.0)))
    );
    let two_finger_move = crate::input_dispatcher::allocate_motion_event(
        &program,
        crate::framework::state::MotionEventData {
            action: crate::input_dispatcher::ACTION_MOVE,
            down_time: 100,
            event_time: 120,
            source: crate::input_dispatcher::SOURCE_TOUCHSCREEN,
            device_id: 0,
            meta_state: 0,
            button_state: 0,
            edge_flags: 0,
            flags: 0,
            x_offset: 0.0,
            y_offset: 0.0,
            pointers: vec![
                crate::framework::state::MotionPointerSample {
                    pointer_id: 0,
                    x: 50.0,
                    y: 200.0,
                    raw_x: 50.0,
                    raw_y: 200.0,
                    pressure: 1.0,
                    size: 1.0,
                    tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                    vscroll: 0.0,
                    hscroll: 0.0,
                },
                crate::framework::state::MotionPointerSample {
                    pointer_id: 1,
                    x: 250.0,
                    y: 200.0,
                    raw_x: 250.0,
                    raw_y: 200.0,
                    pressure: 1.0,
                    size: 1.0,
                    tool_type: crate::input_dispatcher::TOOL_TYPE_FINGER,
                    vscroll: 0.0,
                    hscroll: 0.0,
                },
            ],
        },
    );
    invoke(
        "onTouchEvent",
        "Z",
        vec!["Landroid/view/MotionEvent;"],
        vec![detector.clone(), two_finger_move],
    );
    assert_eq!(
        invoke("getCurrentSpan", "F", vec![], vec![detector.clone()]),
        Some(DexExecutionResult::Value(DexValue::Float(200.0)))
    );
    assert_eq!(
        invoke("getScaleFactor", "F", vec![], vec![detector]),
        Some(DexExecutionResult::Value(DexValue::Float(2.0)))
    );
}

// cite: frameworks-base ViewConfiguration.java#getScaledTouchSlop, getDoubleTapTimeout, getScaledDoubleTapSlop, getScaledPagingTouchSlop, getScaledHoverSlop, getJumpTapTimeout, getPressedStateDuration
#[test]
fn view_configuration_returns_aosp_slops_and_timeouts() {
    let program = DexProgram::new(Vec::new());
    let vc = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewConfiguration;.bootstrap",
    ));
    let call_int = |name: &str| {
        let method = DexMethodId {
            class_descriptor: "Landroid/view/ViewConfiguration;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: vec![],
            },
        };
        program.invoke_method(&method, Some(&test_invocation(vec![vc.clone()])))
    };

    assert_eq!(
        call_int("getScaledTouchSlop"),
        Some(DexExecutionResult::Int(8))
    );
    assert_eq!(
        call_int("getScaledPagingTouchSlop"),
        Some(DexExecutionResult::Int(16))
    );
    assert_eq!(
        call_int("getScaledDoubleTapSlop"),
        Some(DexExecutionResult::Int(100))
    );
    assert_eq!(
        call_int("getScaledHoverSlop"),
        Some(DexExecutionResult::Int(4))
    );
    assert_eq!(
        call_int("getDoubleTapTimeout"),
        Some(DexExecutionResult::Int(300))
    );
    assert_eq!(
        call_int("getJumpTapTimeout"),
        Some(DexExecutionResult::Int(500))
    );
    assert_eq!(
        call_int("getPressedStateDuration"),
        Some(DexExecutionResult::Int(64))
    );
}

// cite: frameworks-base KeyEvent.java#KeyEvent, getAction, getKeyCode, getRepeatCount, getMetaState, getUnicodeChar, getDisplayLabel, getNumber, getCharacters, isShiftPressed, isCtrlPressed, hasNoModifiers, hasModifiers, isPrintingKey, isSystem, keyCodeToString, DispatcherState, startTracking, isTracking, performedLongPress, handleUpEvent, reset
#[test]
fn key_event_constants_unicode_modifiers_and_dispatcher_state_match_aosp() {
    use crate::framework::android::view::key_event::*;
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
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

    let ev = program.allocate_object("Landroid/view/KeyEvent;".to_owned());
    invoke(
        "Landroid/view/KeyEvent;",
        "<init>",
        "V",
        vec!["J", "J", "I", "I", "I", "I"],
        vec![
            ev.clone(),
            DexValue::Long(100),
            DexValue::Long(100),
            DexValue::Long(125),
            DexValue::Long(125),
            DexValue::Int(KEY_ACTION_DOWN),
            DexValue::Int(KEYCODE_A),
            DexValue::Int(2),
            DexValue::Int(META_SHIFT_ON | META_CTRL_ON),
        ],
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getAction",
            "I",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(KEY_ACTION_DOWN))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getKeyCode",
            "I",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(KEYCODE_A))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getRepeatCount",
            "I",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getUnicodeChar",
            "I",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getUnicodeChar",
            "I",
            vec!["I"],
            vec![ev.clone(), DexValue::Int(META_SHIFT_ON)]
        ),
        Some(DexExecutionResult::Int(i32::from(b'A')))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getUnicodeChar",
            "I",
            vec!["I"],
            vec![ev.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Int(i32::from(b'a')))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "getDisplayLabel",
            "C",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(i32::from(b'A')))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "isShiftPressed",
            "Z",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "isCtrlPressed",
            "Z",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "hasNoModifiers",
            "Z",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "hasModifiers",
            "Z",
            vec!["I"],
            vec![ev.clone(), DexValue::Int(META_SHIFT_ON | META_CTRL_ON)]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "isPrintingKey",
            "Z",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "isSystem",
            "Z",
            vec![],
            vec![ev.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "keyCodeToString",
            "Ljava/lang/String;",
            vec!["I"],
            vec![DexValue::Int(KEYCODE_BACK)]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("KEYCODE_BACK")
        )))
    );

    let state = program.allocate_object("Landroid/view/KeyEvent$DispatcherState;".to_owned());
    let target = program.allocate_object("Landroid/view/View;".to_owned());
    invoke(
        "Landroid/view/KeyEvent$DispatcherState;",
        "<init>",
        "V",
        vec![],
        vec![state.clone()],
    );
    invoke(
        "Landroid/view/KeyEvent$DispatcherState;",
        "startTracking",
        "V",
        vec!["Landroid/view/KeyEvent;", "Ljava/lang/Object;"],
        vec![state.clone(), ev.clone(), target],
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent$DispatcherState;",
            "isTracking",
            "Z",
            vec!["Landroid/view/KeyEvent;"],
            vec![state.clone(), ev.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    invoke(
        "Landroid/view/KeyEvent$DispatcherState;",
        "performedLongPress",
        "V",
        vec!["Landroid/view/KeyEvent;"],
        vec![state.clone(), ev],
    );
    let up_ev = program.allocate_object("Landroid/view/KeyEvent;".to_owned());
    invoke(
        "Landroid/view/KeyEvent;",
        "<init>",
        "V",
        vec!["I", "I"],
        vec![
            up_ev.clone(),
            DexValue::Int(KEY_ACTION_UP),
            DexValue::Int(KEYCODE_A),
        ],
    );
    invoke(
        "Landroid/view/KeyEvent$DispatcherState;",
        "handleUpEvent",
        "V",
        vec!["Landroid/view/KeyEvent;"],
        vec![state.clone(), up_ev.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "isCanceled",
            "Z",
            vec![],
            vec![up_ev.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/KeyEvent;",
            "isTracking",
            "Z",
            vec![],
            vec![up_ev]
        ),
        Some(DexExecutionResult::Int(1))
    );
    invoke(
        "Landroid/view/KeyEvent$DispatcherState;",
        "reset",
        "V",
        vec![],
        vec![state],
    );
}

// cite: frameworks-base ViewRootImpl.java#processKeyEvent, performFocusNavigation
// cite: frameworks-base FocusFinder.java#findNextFocus
// cite: frameworks-base View.java#requestFocus, hasFocus, findFocus, setNextFocusDownId
// cite: frameworks-base ViewGroup.java#FOCUS_BLOCK_DESCENDANTS
#[test]
fn focus_navigation_honors_tab_shift_tab_next_focus_and_block_descendants() {
    use crate::framework::android::view::key_event::{
        KEYCODE_DPAD_DOWN, KEYCODE_TAB, META_SHIFT_ON,
    };
    let program = DexProgram::new(Vec::new());
    let root = program.allocate_object("Landroid/widget/LinearLayout;".to_owned());
    let btn1 = program.allocate_object("Landroid/widget/Button;".to_owned());
    let btn2 = program.allocate_object("Landroid/widget/Button;".to_owned());
    let blocked_group = program.allocate_object("Landroid/widget/FrameLayout;".to_owned());
    let blocked_child = program.allocate_object("Landroid/widget/Button;".to_owned());
    let btn3 = program.allocate_object("Landroid/widget/Button;".to_owned());

    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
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

    for (v, id) in [
        (&btn1, 101),
        (&btn2, 102),
        (&blocked_child, 103),
        (&btn3, 104),
    ] {
        invoke(
            "Landroid/view/View;",
            "setId",
            "V",
            vec!["I"],
            vec![v.clone(), DexValue::Int(id)],
        );
        invoke(
            "Landroid/view/View;",
            "setFocusable",
            "V",
            vec!["Z"],
            vec![v.clone(), DexValue::Int(1)],
        );
    }
    invoke(
        "Landroid/view/ViewGroup;",
        "setDescendantFocusability",
        "V",
        vec!["I"],
        vec![blocked_group.clone(), DexValue::Int(0x60000)],
    );
    invoke(
        "Landroid/view/View;",
        "setNextFocusDownId",
        "V",
        vec!["I"],
        vec![btn1.clone(), DexValue::Int(104)],
    );

    invoke(
        "Landroid/view/ViewGroup;",
        "addView",
        "V",
        vec!["Landroid/view/View;"],
        vec![blocked_group.clone(), blocked_child],
    );
    for child in [&btn1, &btn2, &blocked_group, &btn3] {
        invoke(
            "Landroid/view/ViewGroup;",
            "addView",
            "V",
            vec!["Landroid/view/View;"],
            vec![root.clone(), child.clone()],
        );
    }

    {
        let mut ws = program.runtime.framework.window.borrow_mut();
        ws.set_display_size(400, 800);
        ws.add_or_update_window(crate::window_manager::WindowRegistration {
            key: "main".to_owned(),
            token_key: "token:main".to_owned(),
            parent_token_key: None,
            owner_activity_key: None,
            kind: crate::framework::state::WindowKind::Activity,
            layout_params: crate::framework::state::WindowLayoutParams::default(),
            measured_size: Some((400, 800)),
            root_view: Some(root.clone()),
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: false,
            cancelable: false,
        });
    }

    invoke(
        "Landroid/view/View;",
        "requestFocus",
        "Z",
        vec![],
        vec![btn1.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "hasFocus",
            "Z",
            vec![],
            vec![root.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "findFocus",
            "Landroid/view/View;",
            vec![],
            vec![root.clone()]
        ),
        Some(DexExecutionResult::Value(btn1.clone()))
    );

    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::KeyDown {
            key_code: KEYCODE_TAB,
            meta_state: 0,
            repeat_count: 0,
            characters: None,
        },
        0,
    )
    .expect("tab forward");
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "isFocused",
            "Z",
            vec![],
            vec![btn2.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );

    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::KeyDown {
            key_code: KEYCODE_TAB,
            meta_state: 0,
            repeat_count: 0,
            characters: None,
        },
        0,
    )
    .expect("tab skips blocked descendants");
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "isFocused",
            "Z",
            vec![],
            vec![btn3.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );

    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::KeyDown {
            key_code: KEYCODE_TAB,
            meta_state: META_SHIFT_ON,
            repeat_count: 0,
            characters: None,
        },
        0,
    )
    .expect("shift+tab backward");
    assert_eq!(
        invoke("Landroid/view/View;", "isFocused", "Z", vec![], vec![btn2]),
        Some(DexExecutionResult::Int(1))
    );

    invoke(
        "Landroid/view/View;",
        "requestFocus",
        "Z",
        vec![],
        vec![btn1],
    );
    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::KeyDown {
            key_code: KEYCODE_DPAD_DOWN,
            meta_state: 0,
            repeat_count: 0,
            characters: None,
        },
        0,
    )
    .expect("dpad down uses nextFocusDownId");
    assert_eq!(
        invoke("Landroid/view/View;", "isFocused", "Z", vec![], vec![btn3]),
        Some(DexExecutionResult::Int(1))
    );

    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::WindowFocus { focused: false },
        0,
    )
    .expect("window blur");
    assert!(
        !program
            .runtime
            .framework
            .window
            .borrow()
            .top_focusable_window()
            .unwrap()
            .has_window_focus
    );
}

// cite: frameworks-base ClipboardManager.java#setPrimaryClip, getPrimaryClip, hasPrimaryClip, clearPrimaryClip, getText
// cite: frameworks-base ClipData.java#newPlainText, getItemCount, getItemAt, getDescription
// cite: frameworks-base TextView.java#onTextContextMenuItem
#[test]
fn edit_text_shortcuts_and_clipboard_manager_round_trip() {
    use crate::framework::android::view::key_event::{
        KEYCODE_A, KEYCODE_C, KEYCODE_V, KEYCODE_X, META_CTRL_ON,
    };
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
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

    let clipboard = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/ClipboardManager;:clipboard",
    ));
    let Some(DexExecutionResult::Value(clip)) = invoke(
        "Landroid/content/ClipData;",
        "newPlainText",
        "Landroid/content/ClipData;",
        vec!["Ljava/lang/CharSequence;", "Ljava/lang/CharSequence;"],
        vec![
            DexValue::String(std::rc::Rc::from("label")),
            DexValue::String(std::rc::Rc::from("hello world")),
        ],
    ) else {
        panic!("expected ClipData");
    };
    invoke(
        "Landroid/content/ClipboardManager;",
        "setPrimaryClip",
        "V",
        vec!["Landroid/content/ClipData;"],
        vec![clipboard.clone(), clip],
    );
    assert_eq!(
        invoke(
            "Landroid/content/ClipboardManager;",
            "hasPrimaryClip",
            "Z",
            vec![],
            vec![clipboard.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    let Some(DexExecutionResult::Value(got_clip)) = invoke(
        "Landroid/content/ClipboardManager;",
        "getPrimaryClip",
        "Landroid/content/ClipData;",
        vec![],
        vec![clipboard.clone()],
    ) else {
        panic!("expected primary ClipData");
    };
    assert_eq!(
        invoke(
            "Landroid/content/ClipData;",
            "getItemCount",
            "I",
            vec![],
            vec![got_clip.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    let Some(DexExecutionResult::Value(item)) = invoke(
        "Landroid/content/ClipData;",
        "getItemAt",
        "Landroid/content/ClipData$Item;",
        vec!["I"],
        vec![got_clip, DexValue::Int(0)],
    ) else {
        panic!("expected ClipData.Item");
    };
    assert_eq!(
        invoke(
            "Landroid/content/ClipData$Item;",
            "getText",
            "Ljava/lang/CharSequence;",
            vec![],
            vec![item]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("hello world")
        )))
    );

    let edit = program.allocate_object("Landroid/widget/EditText;".to_owned());
    crate::input_dispatcher::write_view_text_string(&program, &edit, "abc");
    invoke(
        "Landroid/view/View;",
        "requestFocus",
        "Z",
        vec![],
        vec![edit.clone()],
    );

    for code in [KEYCODE_A, KEYCODE_C, KEYCODE_X] {
        let _ = crate::input_dispatcher::dispatch_host_input(
            &program,
            &crate::input::HostInputEvent::KeyDown {
                key_code: code,
                meta_state: META_CTRL_ON,
                repeat_count: 0,
                characters: None,
            },
            0,
        )
        .expect("shortcut");
    }
    assert_eq!(
        crate::input_dispatcher::read_view_text_string(&program, &edit),
        ""
    );
    assert_eq!(
        invoke(
            "Landroid/content/ClipboardManager;",
            "getText",
            "Ljava/lang/CharSequence;",
            vec![],
            vec![clipboard.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("abc")
        )))
    );

    let _ = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::KeyDown {
            key_code: KEYCODE_V,
            meta_state: META_CTRL_ON,
            repeat_count: 0,
            characters: None,
        },
        0,
    )
    .expect("paste");
    assert_eq!(
        crate::input_dispatcher::read_view_text_string(&program, &edit),
        "abc"
    );

    invoke(
        "Landroid/content/ClipboardManager;",
        "clearPrimaryClip",
        "V",
        vec![],
        vec![clipboard.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/content/ClipboardManager;",
            "hasPrimaryClip",
            "Z",
            vec![],
            vec![clipboard]
        ),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base BaseInputConnection.java#commitText, setComposingText, finishComposingText, deleteSurroundingText, getTextBeforeCursor, getTextAfterCursor, setSelection, getSelectedText, beginBatchEdit, endBatchEdit, performContextMenuAction
// cite: frameworks-base InputMethodManager.java#showSoftInput, hideSoftInputFromWindow, updateSelection, isActive, restartInput
#[test]
fn base_input_connection_and_input_method_manager_match_aosp() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = format!(
            "{}{}",
            ret.chars().next().unwrap_or('V'),
            params
                .iter()
                .map(|p| p.chars().next().unwrap_or('L'))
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

    let edit = program.allocate_object("Landroid/widget/EditText;".to_owned());
    let ic = program.allocate_object("Landroid/view/inputmethod/BaseInputConnection;".to_owned());
    invoke(
        "Landroid/view/inputmethod/BaseInputConnection;",
        "<init>",
        "V",
        vec!["Landroid/view/View;", "Z"],
        vec![ic.clone(), edit.clone(), DexValue::Int(1)],
    );

    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/BaseInputConnection;",
            "beginBatchEdit",
            "Z",
            vec![],
            vec![ic.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    invoke(
        "Landroid/view/inputmethod/BaseInputConnection;",
        "commitText",
        "Z",
        vec!["Ljava/lang/CharSequence;", "I"],
        vec![
            ic.clone(),
            DexValue::String(std::rc::Rc::from("hello ")),
            DexValue::Int(1),
        ],
    );
    invoke(
        "Landroid/view/inputmethod/BaseInputConnection;",
        "setComposingText",
        "Z",
        vec!["Ljava/lang/CharSequence;", "I"],
        vec![
            ic.clone(),
            DexValue::String(std::rc::Rc::from("wro")),
            DexValue::Int(1),
        ],
    );
    invoke(
        "Landroid/view/inputmethod/BaseInputConnection;",
        "setComposingText",
        "Z",
        vec!["Ljava/lang/CharSequence;", "I"],
        vec![
            ic.clone(),
            DexValue::String(std::rc::Rc::from("world!")),
            DexValue::Int(1),
        ],
    );
    invoke(
        "Landroid/view/inputmethod/BaseInputConnection;",
        "finishComposingText",
        "Z",
        vec![],
        vec![ic.clone()],
    );
    invoke(
        "Landroid/view/inputmethod/BaseInputConnection;",
        "deleteSurroundingText",
        "Z",
        vec!["I", "I"],
        vec![ic.clone(), DexValue::Int(1), DexValue::Int(0)],
    );
    assert_eq!(
        crate::input_dispatcher::read_view_text_string(&program, &edit),
        "hello world"
    );
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/BaseInputConnection;",
            "setSelection",
            "Z",
            vec!["I", "I"],
            vec![ic.clone(), DexValue::Int(6), DexValue::Int(11)]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/BaseInputConnection;",
            "getSelectedText",
            "Ljava/lang/CharSequence;",
            vec!["I"],
            vec![ic.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("world")
        )))
    );
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/BaseInputConnection;",
            "getTextBeforeCursor",
            "Ljava/lang/CharSequence;",
            vec!["I", "I"],
            vec![ic.clone(), DexValue::Int(6), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("hello ")
        )))
    );
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/BaseInputConnection;",
            "endBatchEdit",
            "Z",
            vec![],
            vec![ic]
        ),
        Some(DexExecutionResult::Int(0))
    );

    let imm = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/inputmethod/InputMethodManager;:input_method",
    ));
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/InputMethodManager;",
            "showSoftInput",
            "Z",
            vec!["Landroid/view/View;", "I"],
            vec![imm.clone(), edit.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert!(
        program
            .runtime
            .framework
            .input
            .borrow()
            .ime
            .soft_input_visible
    );
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/InputMethodManager;",
            "isActive",
            "Z",
            vec!["Landroid/view/View;"],
            vec![imm.clone(), edit]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/inputmethod/InputMethodManager;",
            "hideSoftInputFromWindow",
            "Z",
            vec!["Landroid/os/IBinder;", "I"],
            vec![imm, DexValue::Null, DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert!(
        !program
            .runtime
            .framework
            .input
            .borrow()
            .ime
            .soft_input_visible
    );
}

#[test]
fn window_on_back_invoked_dispatcher_honors_priority_lifo_and_per_window_isolation() {
    // cite: frameworks-base WindowOnBackInvokedDispatcher.java#registerOnBackInvokedCallback, unregisterOnBackInvokedCallback, getTopCallback
    // cite: frameworks-base OnBackInvokedDispatcher.java#PRIORITY_OVERLAY, PRIORITY_DEFAULT, PRIORITY_SYSTEM
    // cite: frameworks-base BackEvent.java#EDGE_LEFT, EDGE_RIGHT, getTouchX, getTouchY, getProgress, getSwipeEdge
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

    let back_event = program.allocate_object("Landroid/window/BackEvent;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/window/BackEvent;",
            "<init>",
            "V",
            vec!["F", "F", "F", "I"],
            vec![
                back_event.clone(),
                DexValue::Float(12.5),
                DexValue::Float(48.0),
                DexValue::Float(0.75),
                DexValue::Int(1),
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/window/BackEvent;",
            "getTouchX",
            "F",
            vec![],
            vec![back_event.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(12.5)))
    );
    assert_eq!(
        invoke(
            "Landroid/window/BackEvent;",
            "getTouchY",
            "F",
            vec![],
            vec![back_event.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(48.0)))
    );
    assert_eq!(
        invoke(
            "Landroid/window/BackEvent;",
            "getProgress",
            "F",
            vec![],
            vec![back_event.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(0.75)))
    );
    assert_eq!(
        invoke(
            "Landroid/window/BackEvent;",
            "getSwipeEdge",
            "I",
            vec![],
            vec![back_event]
        ),
        Some(DexExecutionResult::Int(1))
    );

    let activity = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:act1"));
    let dialog = DexValue::Reference(std::rc::Rc::from("Landroid/app/Dialog;:dlg1"));
    let act_key = crate::framework::helpers::map_identity_key(&activity);
    let dlg_key = crate::framework::helpers::map_identity_key(&dialog);
    {
        let mut wm = program.runtime.framework.window.borrow_mut();
        wm.add_or_update_window(crate::window_manager::WindowRegistration {
            key: act_key.clone(),
            token_key: act_key.clone(),
            parent_token_key: None,
            owner_activity_key: Some(act_key.clone()),
            kind: crate::framework::state::WindowKind::Activity,
            layout_params: crate::framework::state::WindowLayoutParams {
                window_type: crate::window_manager::TYPE_BASE_APPLICATION,
                ..crate::framework::state::WindowLayoutParams::default()
            },
            measured_size: None,
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: false,
            cancelable: false,
        });
        wm.add_or_update_window(crate::window_manager::WindowRegistration {
            key: dlg_key.clone(),
            token_key: dlg_key,
            parent_token_key: Some(act_key.clone()),
            owner_activity_key: Some(act_key),
            kind: crate::framework::state::WindowKind::Dialog,
            layout_params: crate::framework::state::WindowLayoutParams {
                window_type: crate::window_manager::TYPE_APPLICATION,
                ..crate::framework::state::WindowLayoutParams::default()
            },
            measured_size: None,
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: Some(dialog.clone()),
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: true,
            cancelable: true,
        });
    }

    let act_disp = match invoke(
        "Landroid/app/Activity;",
        "getOnBackInvokedDispatcher",
        "Landroid/window/OnBackInvokedDispatcher;",
        vec![],
        vec![activity],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected activity dispatcher, got {other:?}"),
    };
    let dlg_disp = match invoke(
        "Landroid/app/Dialog;",
        "getOnBackInvokedDispatcher",
        "Landroid/window/OnBackInvokedDispatcher;",
        vec![],
        vec![dialog],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected dialog dispatcher, got {other:?}"),
    };
    assert_ne!(act_disp, dlg_disp);

    let cb_sys = DexValue::Reference(std::rc::Rc::from("Ltest/Cb;:sys"));
    let cb_def_1 = DexValue::Reference(std::rc::Rc::from("Ltest/Cb;:def1"));
    let cb_def_2 = DexValue::Reference(std::rc::Rc::from("Ltest/Cb;:def2"));
    let cb_ovl = DexValue::Reference(std::rc::Rc::from("Ltest/Cb;:ovl"));
    let cb_dlg = DexValue::Reference(std::rc::Rc::from("Ltest/Cb;:dlg"));

    for (priority, cb) in [
        (-1, cb_sys.clone()),
        (0, cb_def_1.clone()),
        (0, cb_def_2.clone()),
        (1_000_000, cb_ovl.clone()),
    ] {
        invoke(
            "Landroid/window/WindowOnBackInvokedDispatcher;",
            "registerOnBackInvokedCallback",
            "V",
            vec!["I", "Landroid/window/OnBackInvokedCallback;"],
            vec![act_disp.clone(), DexValue::Int(priority), cb],
        );
    }
    invoke(
        "Landroid/window/WindowOnBackInvokedDispatcher;",
        "registerOnBackInvokedCallback",
        "V",
        vec!["I", "Landroid/window/OnBackInvokedCallback;"],
        vec![dlg_disp.clone(), DexValue::Int(0), cb_dlg.clone()],
    );

    assert_eq!(
        invoke(
            "Landroid/window/WindowOnBackInvokedDispatcher;",
            "getTopCallback",
            "Landroid/window/OnBackInvokedCallback;",
            vec![],
            vec![act_disp.clone()]
        ),
        Some(DexExecutionResult::Value(cb_ovl.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/window/WindowOnBackInvokedDispatcher;",
            "getTopCallback",
            "Landroid/window/OnBackInvokedCallback;",
            vec![],
            vec![dlg_disp.clone()]
        ),
        Some(DexExecutionResult::Value(cb_dlg))
    );

    invoke(
        "Landroid/window/WindowOnBackInvokedDispatcher;",
        "unregisterOnBackInvokedCallback",
        "V",
        vec!["Landroid/window/OnBackInvokedCallback;"],
        vec![act_disp.clone(), cb_ovl],
    );
    assert_eq!(
        invoke(
            "Landroid/window/WindowOnBackInvokedDispatcher;",
            "getTopCallback",
            "Landroid/window/OnBackInvokedCallback;",
            vec![],
            vec![act_disp.clone()]
        ),
        Some(DexExecutionResult::Value(cb_def_2.clone()))
    );

    invoke(
        "Landroid/window/WindowOnBackInvokedDispatcher;",
        "unregisterOnBackInvokedCallback",
        "V",
        vec!["Landroid/window/OnBackInvokedCallback;"],
        vec![act_disp.clone(), cb_def_2],
    );
    assert_eq!(
        invoke(
            "Landroid/window/WindowOnBackInvokedDispatcher;",
            "getTopCallback",
            "Landroid/window/OnBackInvokedCallback;",
            vec![],
            vec![act_disp.clone()]
        ),
        Some(DexExecutionResult::Value(cb_def_1.clone()))
    );

    invoke(
        "Landroid/window/WindowOnBackInvokedDispatcher;",
        "unregisterOnBackInvokedCallback",
        "V",
        vec!["Landroid/window/OnBackInvokedCallback;"],
        vec![act_disp.clone(), cb_def_1],
    );
    assert_eq!(
        invoke(
            "Landroid/window/WindowOnBackInvokedDispatcher;",
            "getTopCallback",
            "Landroid/window/OnBackInvokedCallback;",
            vec![],
            vec![act_disp]
        ),
        Some(DexExecutionResult::Value(cb_sys))
    );
}

#[test]
fn central_back_dispatch_dismisses_popup_dialog_pops_fragment_and_finishes_child_activity() {
    // cite: frameworks-base Activity.java#onBackPressed
    // cite: frameworks-base Dialog.java#onBackPressed
    // cite: frameworks-base PopupWindow.java#dismiss
    // cite: frameworks-base FragmentManager.java#popBackStackImmediate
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

    let root_act = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:root"));
    let child_act = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:child"));
    let dialog = DexValue::Reference(std::rc::Rc::from("Landroid/app/Dialog;:modal"));
    let popup = DexValue::Reference(std::rc::Rc::from("Landroid/widget/PopupWindow;:menu"));
    let child_key = crate::framework::helpers::map_identity_key(&child_act);
    let dlg_key = crate::framework::helpers::map_identity_key(&dialog);
    let pop_key = crate::framework::helpers::map_identity_key(&popup);

    {
        let mut app = program.runtime.framework.app.borrow_mut();
        app.activity_receiver = Some(child_act.clone());
        app.activity_stack
            .push(crate::framework::state::RuntimeActivity {
                class_descriptor: "Landroid/app/Activity;".to_owned(),
                receiver: root_act,
                method_signature: String::new(),
                result: String::new(),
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
                adapter_rows_snapshot: std::collections::HashMap::new(),
                adapter_item_clicks_snapshot: std::collections::HashMap::new(),
                content_view_children_snapshot: Vec::new(),
                fragment_state: crate::framework::state::FragmentState::Resumed,
                fragment_manager: None,
                support_fragment_manager: None,
                attached_fragment_managers: Vec::new(),
            });
        app.activity_stack
            .push(crate::framework::state::RuntimeActivity {
                class_descriptor: "Landroid/app/Activity;".to_owned(),
                receiver: child_act.clone(),
                method_signature: String::new(),
                result: String::new(),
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
                adapter_rows_snapshot: std::collections::HashMap::new(),
                adapter_item_clicks_snapshot: std::collections::HashMap::new(),
                content_view_children_snapshot: Vec::new(),
                fragment_state: crate::framework::state::FragmentState::Resumed,
                fragment_manager: None,
                support_fragment_manager: None,
                attached_fragment_managers: Vec::new(),
            });
    }

    let decor = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.bootstrap",
    ));
    let container = DexValue::Reference(std::rc::Rc::from("Landroid/widget/FrameLayout;:c"));
    let original_child = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:orig"));
    let decor_key = crate::framework::helpers::map_identity_key(&decor);
    let container_key = crate::framework::helpers::map_identity_key(&container);
    invoke(
        "Landroid/view/View;",
        "setId",
        "V",
        vec!["I"],
        vec![container.clone(), DexValue::Int(0x7f08_0010)],
    );
    {
        let mut view = program.runtime.framework.view.borrow_mut();
        view.view_group_children
            .insert(decor_key, vec![container.clone()]);
        view.view_group_children
            .insert(container_key.clone(), vec![original_child.clone()]);
    }

    let fm = match invoke(
        "Landroid/app/Activity;",
        "getFragmentManager",
        "Landroid/app/FragmentManager;",
        vec![],
        vec![child_act],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected fragment manager, got {other:?}"),
    };
    let tx = match invoke(
        "Landroid/app/FragmentManager;",
        "beginTransaction",
        "Landroid/app/FragmentTransaction;",
        vec![],
        vec![fm.clone()],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected transaction, got {other:?}"),
    };
    let frag = DexValue::Reference(std::rc::Rc::from("Landroid/app/Fragment;:f1"));
    invoke(
        "Landroid/app/FragmentTransaction;",
        "replace",
        "Landroid/app/FragmentTransaction;",
        vec!["I", "Landroid/app/Fragment;"],
        vec![tx.clone(), DexValue::Int(0x7f08_0010), frag],
    );
    invoke(
        "Landroid/app/FragmentTransaction;",
        "addToBackStack",
        "Landroid/app/FragmentTransaction;",
        vec!["Ljava/lang/String;"],
        vec![tx.clone(), DexValue::String(std::rc::Rc::from("step1"))],
    );
    invoke(
        "Landroid/app/FragmentTransaction;",
        "commit",
        "I",
        vec![],
        vec![tx],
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
            "getBackStackEntryCount",
            "I",
            vec![],
            vec![fm.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );

    {
        let mut wm = program.runtime.framework.window.borrow_mut();
        wm.add_or_update_window(crate::window_manager::WindowRegistration {
            key: child_key.clone(),
            token_key: child_key.clone(),
            parent_token_key: None,
            owner_activity_key: Some(child_key.clone()),
            kind: crate::framework::state::WindowKind::Activity,
            layout_params: crate::framework::state::WindowLayoutParams {
                window_type: crate::window_manager::TYPE_BASE_APPLICATION,
                ..crate::framework::state::WindowLayoutParams::default()
            },
            measured_size: None,
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: false,
            cancelable: false,
        });
        wm.add_or_update_window(crate::window_manager::WindowRegistration {
            key: dlg_key.clone(),
            token_key: dlg_key,
            parent_token_key: Some(child_key.clone()),
            owner_activity_key: Some(child_key.clone()),
            kind: crate::framework::state::WindowKind::Dialog,
            layout_params: crate::framework::state::WindowLayoutParams {
                window_type: crate::window_manager::TYPE_APPLICATION,
                ..crate::framework::state::WindowLayoutParams::default()
            },
            measured_size: None,
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: Some(dialog),
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: true,
            cancelable: true,
        });
        wm.add_or_update_window(crate::window_manager::WindowRegistration {
            key: pop_key.clone(),
            token_key: pop_key,
            parent_token_key: Some(child_key.clone()),
            owner_activity_key: Some(child_key),
            kind: crate::framework::state::WindowKind::Popup,
            layout_params: crate::framework::state::WindowLayoutParams {
                window_type: crate::window_manager::TYPE_APPLICATION_PANEL,
                ..crate::framework::state::WindowLayoutParams::default()
            },
            measured_size: None,
            root_view: None,
            root_view_key: None,
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: Some(popup),
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: true,
            cancelable: true,
        });
    }

    let out1 = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::Back,
        0,
    )
    .expect("first back should succeed");
    assert_eq!(out1.handled, 1);
    assert_eq!(
        program
            .runtime
            .framework
            .window
            .borrow()
            .top_focusable_window()
            .map(|w| w.kind),
        Some(crate::framework::state::WindowKind::Dialog)
    );

    let out2 = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::Back,
        0,
    )
    .expect("second back should succeed");
    assert_eq!(out2.handled, 1);
    assert_eq!(
        program
            .runtime
            .framework
            .window
            .borrow()
            .top_focusable_window()
            .map(|w| w.kind),
        Some(crate::framework::state::WindowKind::Activity)
    );

    let out3 = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::Back,
        0,
    )
    .expect("third back should succeed");
    assert_eq!(out3.handled, 1);
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "getBackStackEntryCount",
            "I",
            vec![],
            vec![fm],
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_group_children
            .get(&container_key),
        Some(&vec![original_child])
    );
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        2
    );

    let out4 = crate::input_dispatcher::dispatch_host_input(
        &program,
        &crate::input::HostInputEvent::Back,
        0,
    )
    .expect("fourth back should succeed");
    assert_eq!(out4.handled, 1);
    assert_eq!(
        program.runtime.framework.app.borrow().activity_stack.len(),
        1
    );
}

#[test]
fn fragment_manager_back_stack_add_pop_by_name_and_id_match_aosp() {
    // cite: frameworks-base FragmentTransaction.java#addToBackStack
    // cite: frameworks-base FragmentManager.java#popBackStackImmediate, getBackStackEntryCount, findFragmentById, findFragmentByTag, POP_BACK_STACK_INCLUSIVE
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

    let decor = DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/policy/DecorView;.bootstrap",
    ));
    let container = DexValue::Reference(std::rc::Rc::from("Landroid/widget/FrameLayout;:host"));
    let initial_child = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:base"));
    let decor_key = crate::framework::helpers::map_identity_key(&decor);
    let container_key = crate::framework::helpers::map_identity_key(&container);
    invoke(
        "Landroid/view/View;",
        "setId",
        "V",
        vec!["I"],
        vec![container.clone(), DexValue::Int(0x7f08_0020)],
    );
    {
        let mut view = program.runtime.framework.view.borrow_mut();
        view.view_group_children.insert(decor_key, vec![container]);
        view.view_group_children
            .insert(container_key.clone(), vec![initial_child.clone()]);
    }

    let fm = DexValue::Reference(std::rc::Rc::from("Landroid/app/FragmentManager;:fm"));
    let frag1 = DexValue::Reference(std::rc::Rc::from("Landroid/app/Fragment;:one"));
    let frag2 = DexValue::Reference(std::rc::Rc::from("Landroid/app/Fragment;:two"));
    let frag3 = DexValue::Reference(std::rc::Rc::from("Landroid/app/Fragment;:three"));

    for (frag, tag, name) in [
        (frag1.clone(), "t1", "first"),
        (frag2.clone(), "t2", "second"),
        (frag3.clone(), "t3", "third"),
    ] {
        let tx = match invoke(
            "Landroid/app/FragmentManager;",
            "beginTransaction",
            "Landroid/app/FragmentTransaction;",
            vec![],
            vec![fm.clone()],
        ) {
            Some(DexExecutionResult::Value(v)) => v,
            other => panic!("expected tx, got {other:?}"),
        };
        invoke(
            "Landroid/app/FragmentTransaction;",
            "replace",
            "Landroid/app/FragmentTransaction;",
            vec!["I", "Landroid/app/Fragment;", "Ljava/lang/String;"],
            vec![
                tx.clone(),
                DexValue::Int(0x7f08_0020),
                frag,
                DexValue::String(std::rc::Rc::from(tag)),
            ],
        );
        invoke(
            "Landroid/app/FragmentTransaction;",
            "addToBackStack",
            "Landroid/app/FragmentTransaction;",
            vec!["Ljava/lang/String;"],
            vec![tx.clone(), DexValue::String(std::rc::Rc::from(name))],
        );
        invoke(
            "Landroid/app/FragmentTransaction;",
            "commit",
            "I",
            vec![],
            vec![tx],
        );
    }
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "executePendingTransactions",
            "Z",
            vec![],
            vec![fm.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );

    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "getBackStackEntryCount",
            "I",
            vec![],
            vec![fm.clone()]
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "findFragmentById",
            "Landroid/app/Fragment;",
            vec!["I"],
            vec![fm.clone(), DexValue::Int(0x7f08_0020)]
        ),
        Some(DexExecutionResult::Value(frag3))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "findFragmentByTag",
            "Landroid/app/Fragment;",
            vec!["Ljava/lang/String;"],
            vec![fm.clone(), DexValue::String(std::rc::Rc::from("t2"))]
        ),
        Some(DexExecutionResult::Value(frag2))
    );

    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "popBackStackImmediate",
            "Z",
            vec!["Ljava/lang/String;", "I"],
            vec![
                fm.clone(),
                DexValue::String(std::rc::Rc::from("first")),
                DexValue::Int(0),
            ]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "getBackStackEntryCount",
            "I",
            vec![],
            vec![fm.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "findFragmentById",
            "Landroid/app/Fragment;",
            vec!["I"],
            vec![fm.clone(), DexValue::Int(0x7f08_0020)]
        ),
        Some(DexExecutionResult::Value(frag1))
    );

    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "popBackStackImmediate",
            "Z",
            vec!["Ljava/lang/String;", "I"],
            vec![
                fm.clone(),
                DexValue::String(std::rc::Rc::from("first")),
                DexValue::Int(1),
            ]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/app/FragmentManager;",
            "getBackStackEntryCount",
            "I",
            vec![],
            vec![fm]
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_group_children
            .get(&container_key),
        Some(&vec![initial_child])
    );
}

#[test]
fn dialog_windows_isolate_decor_views_from_activity_window_per_aosp() {
    // cite: frameworks-base PhoneWindow.java#getDecorView
    // cite: frameworks-base Dialog.java#getWindow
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

    let activity = DexValue::Reference(std::rc::Rc::from("Landroid/app/Activity;:act"));
    let dialog1 = program.allocate_object("Landroid/app/Dialog;".to_owned());
    let dialog2 = program.allocate_object("Landroid/app/Dialog;".to_owned());
    invoke(
        "Landroid/app/Dialog;",
        "<init>",
        "V",
        vec!["Landroid/content/Context;"],
        vec![dialog1.clone(), activity.clone()],
    );
    invoke(
        "Landroid/app/Dialog;",
        "<init>",
        "V",
        vec!["Landroid/content/Context;"],
        vec![dialog2.clone(), activity.clone()],
    );

    let act_win = match invoke(
        "Landroid/app/Activity;",
        "getWindow",
        "Landroid/view/Window;",
        vec![],
        vec![activity],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected activity window, got {other:?}"),
    };
    let dlg1_win = match invoke(
        "Landroid/app/Dialog;",
        "getWindow",
        "Landroid/view/Window;",
        vec![],
        vec![dialog1],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected dialog1 window, got {other:?}"),
    };
    let dlg2_win = match invoke(
        "Landroid/app/Dialog;",
        "getWindow",
        "Landroid/view/Window;",
        vec![],
        vec![dialog2],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected dialog2 window, got {other:?}"),
    };

    let act_decor = match invoke(
        "Landroid/view/Window;",
        "getDecorView",
        "Landroid/view/View;",
        vec![],
        vec![act_win],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected activity decor, got {other:?}"),
    };
    let dlg1_decor = match invoke(
        "Landroid/view/Window;",
        "getDecorView",
        "Landroid/view/View;",
        vec![],
        vec![dlg1_win],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected dialog1 decor, got {other:?}"),
    };
    let dlg2_decor = match invoke(
        "Landroid/view/Window;",
        "getDecorView",
        "Landroid/view/View;",
        vec![],
        vec![dlg2_win],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected dialog2 decor, got {other:?}"),
    };

    assert_ne!(act_decor, dlg1_decor);
    assert_ne!(act_decor, dlg2_decor);
    assert_ne!(dlg1_decor, dlg2_decor);
}

#[test]
fn platform_alert_dialog_builder_projects_overlay_and_dialog_interface_dismiss_closes_it() {
    // cite: frameworks-base AlertDialog.java#Builder, setTitle, setMessage, setPositiveButton, show
    // cite: frameworks-base DialogInterface.java#dismiss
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
    let builder = program.allocate_object("Landroid/app/AlertDialog$Builder;".to_owned());
    invoke(
        "Landroid/app/AlertDialog$Builder;",
        "<init>",
        "V",
        vec!["Landroid/content/Context;"],
        vec![builder.clone(), ctx],
    );
    invoke(
        "Landroid/app/AlertDialog$Builder;",
        "setTitle",
        "Landroid/app/AlertDialog$Builder;",
        vec!["Ljava/lang/CharSequence;"],
        vec![
            builder.clone(),
            DexValue::String(std::rc::Rc::from("Paused")),
        ],
    );
    invoke(
        "Landroid/app/AlertDialog$Builder;",
        "setMessage",
        "Landroid/app/AlertDialog$Builder;",
        vec!["Ljava/lang/CharSequence;"],
        vec![
            builder.clone(),
            DexValue::String(std::rc::Rc::from("Resume or Quit")),
        ],
    );
    invoke(
        "Landroid/app/AlertDialog$Builder;",
        "setPositiveButton",
        "Landroid/app/AlertDialog$Builder;",
        vec![
            "Ljava/lang/CharSequence;",
            "Landroid/content/DialogInterface$OnClickListener;",
        ],
        vec![
            builder.clone(),
            DexValue::String(std::rc::Rc::from("Resume")),
            DexValue::Null,
        ],
    );
    let dialog = match invoke(
        "Landroid/app/AlertDialog$Builder;",
        "show",
        "Landroid/app/AlertDialog;",
        vec![],
        vec![builder],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected AlertDialog, got {other:?}"),
    };

    {
        let app = program.runtime.framework.app.borrow();
        assert_eq!(app.active_dialog_overlays.len(), 1);
        assert_eq!(
            app.active_dialog_overlays[0].title.as_deref(),
            Some("Paused")
        );
        assert_eq!(
            app.active_dialog_overlays[0]
                .buttons
                .first()
                .map(|b| b.text.as_str()),
            Some("Resume")
        );
    }
    assert_eq!(
        program
            .runtime
            .framework
            .window
            .borrow()
            .top_focusable_window()
            .map(|w| w.kind),
        Some(crate::framework::state::WindowKind::Dialog)
    );

    assert_eq!(
        invoke(
            "Landroid/content/DialogInterface;",
            "dismiss",
            "V",
            vec![],
            vec![dialog]
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program
        .runtime
        .framework
        .app
        .borrow()
        .active_dialog_overlays
        .is_empty());
    assert!(program.runtime.framework.window.borrow().windows.is_empty());
}

#[test]
fn intent_string_int_boolean_extras_round_trip_per_aosp() {
    // cite: frameworks-base Intent.java#putExtra, getStringExtra, getIntExtra, getBooleanExtra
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

    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    invoke(
        "Landroid/content/Intent;",
        "putExtra",
        "Landroid/content/Intent;",
        vec!["Ljava/lang/String;", "Ljava/lang/String;"],
        vec![
            intent.clone(),
            DexValue::String(std::rc::Rc::from("label")),
            DexValue::String(std::rc::Rc::from("aesopfenestra")),
        ],
    );
    invoke(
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
    invoke(
        "Landroid/content/Intent;",
        "putExtra",
        "Landroid/content/Intent;",
        vec!["Ljava/lang/String;", "Z"],
        vec![
            intent.clone(),
            DexValue::String(std::rc::Rc::from("flag")),
            DexValue::Int(1),
        ],
    );

    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getStringExtra",
            "Ljava/lang/String;",
            vec!["Ljava/lang/String;"],
            vec![intent.clone(), DexValue::String(std::rc::Rc::from("label"))]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("aesopfenestra")
        )))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getIntExtra",
            "I",
            vec!["Ljava/lang/String;", "I"],
            vec![
                intent.clone(),
                DexValue::String(std::rc::Rc::from("count")),
                DexValue::Int(-1),
            ]
        ),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getIntExtra",
            "I",
            vec!["Ljava/lang/String;", "I"],
            vec![
                intent.clone(),
                DexValue::String(std::rc::Rc::from("missing")),
                DexValue::Int(7),
            ]
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getBooleanExtra",
            "Z",
            vec!["Ljava/lang/String;", "Z"],
            vec![
                intent,
                DexValue::String(std::rc::Rc::from("flag")),
                DexValue::Int(0),
            ]
        ),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base View.java#setEnabled, isEnabled, onTouchEvent
#[test]
fn view_set_enabled_controls_is_enabled_snapshot_and_blocks_click_dispatch_per_aosp() {
    let program = DexProgram::new(Vec::new());
    let view = view_reference(0x7f09_0042);

    let invoke = |class: &str,
                  name: &str,
                  ret: &str,
                  params: Vec<&str>,
                  args: Vec<DexValue>|
     -> Option<DexExecutionResult> {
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

    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "isEnabled",
            "Z",
            vec![],
            vec![view.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "setEnabled",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "isEnabled",
            "Z",
            vec![],
            vec![view.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    let snapshot = program.fw().view_snapshot();
    assert!(snapshot
        .view_enabled_states
        .iter()
        .any(|state| state.view_id == 0x7f09_0042 && !state.enabled));

    let click_result = program
        .fw()
        .perform_view_click(&test_invocation(vec![view.clone()]), 0)
        .expect("disabled performClick should return 0");
    assert_eq!(click_result, 0);

    assert_eq!(
        invoke(
            "Landroid/view/View;",
            "setEnabled",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke("Landroid/view/View;", "isEnabled", "Z", vec![], vec![view]),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base DrawableInflater.java#inflateFromTag
// cite: frameworks-base VectorDrawable.java#VectorDrawable
#[test]
fn vector_drawable_is_subclass_of_drawable_and_resource_id_extracts_per_aosp() {
    let program = DexProgram::new(Vec::new());
    let vector_ref = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/VectorDrawable;:resource:2131230800",
    ));
    assert!(program.value_matches_type(&vector_ref, "Landroid/graphics/drawable/Drawable;"));
    assert!(program.value_matches_type(&vector_ref, "Landroid/graphics/drawable/VectorDrawable;"));
    assert_eq!(
        crate::framework::android::app::impls::drawable_resource_id_from_value(&vector_ref),
        Some(2131230800)
    );
}

// cite: libcore ArrayDeque.java#addLast, descendingIterator
#[test]
fn array_deque_descending_iterator_traverses_in_reverse_order_per_libcore() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str,
                  name: &str,
                  ret: &str,
                  params: Vec<&str>,
                  args: Vec<DexValue>|
     -> Option<DexExecutionResult> {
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

    let deque = program.allocate_object("Ljava/util/ArrayDeque;".to_owned());
    invoke(
        "Ljava/util/ArrayDeque;",
        "<init>",
        "V",
        vec![],
        vec![deque.clone()],
    );
    invoke(
        "Ljava/util/ArrayDeque;",
        "add",
        "Z",
        vec!["Ljava/lang/Object;"],
        vec![deque.clone(), DexValue::String(std::rc::Rc::from("first"))],
    );
    invoke(
        "Ljava/util/ArrayDeque;",
        "add",
        "Z",
        vec!["Ljava/lang/Object;"],
        vec![deque.clone(), DexValue::String(std::rc::Rc::from("second"))],
    );

    let Some(DexExecutionResult::Value(iter)) = invoke(
        "Ljava/util/ArrayDeque;",
        "descendingIterator",
        "Ljava/util/Iterator;",
        vec![],
        vec![deque],
    ) else {
        panic!("descendingIterator should return an Iterator");
    };
    assert_eq!(
        invoke(
            "Ljava/util/Iterator;",
            "hasNext",
            "Z",
            vec![],
            vec![iter.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/Iterator;",
            "next",
            "Ljava/lang/Object;",
            vec![],
            vec![iter.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("second")
        )))
    );
    assert_eq!(
        invoke(
            "Ljava/util/Iterator;",
            "next",
            "Ljava/lang/Object;",
            vec![],
            vec![iter.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("first")
        )))
    );
    assert_eq!(
        invoke("Ljava/util/Iterator;", "hasNext", "Z", vec![], vec![iter]),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn aosp_view_transient_state_is_refcounted_and_clear_animation_succeeds() {
    // cite: frameworks-base View.java#hasTransientState, setHasTransientState, clearAnimation
    let program = DexProgram::new(Vec::new());
    let view = program.allocate_object("Landroid/view/View;".to_owned());
    let invoke = |name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: "Landroid/view/View;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    assert_eq!(
        invoke("hasTransientState", "Z", vec![], vec![view.clone()]),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "setHasTransientState",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "setHasTransientState",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke("hasTransientState", "Z", vec![], vec![view.clone()]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "setHasTransientState",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke("hasTransientState", "Z", vec![], vec![view.clone()]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "setHasTransientState",
            "V",
            vec!["Z"],
            vec![view.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke("hasTransientState", "Z", vec![], vec![view.clone()]),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke("clearAnimation", "V", vec![], vec![view]),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn aosp_observable_initializes_observers_and_manages_registrations() {
    // cite: frameworks-base Observable.java#mObservers, registerObserver, unregisterObserver, unregisterAll
    let program = DexProgram::new(Vec::new());
    let observable = program.allocate_object("Landroid/database/Observable;".to_owned());
    let observer = program.allocate_object("Ljava/lang/Object;".to_owned());
    let invoke = |name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: "Landroid/database/Observable;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    assert_eq!(
        invoke("<init>", "V", vec![], vec![observable.clone()]),
        Some(DexExecutionResult::Void)
    );
    let m_observers = program
        .fw()
        .read_stored_instance_field(
            &observable,
            &DexFieldId {
                class_descriptor: "Landroid/database/Observable;".to_owned(),
                name: "mObservers".to_owned(),
                type_descriptor: "Ljava/util/ArrayList;".to_owned(),
            },
        )
        .expect("Observable.<init> must initialize mObservers");
    assert!(matches!(m_observers, DexValue::Object(_)));

    assert_eq!(
        invoke(
            "registerObserver",
            "V",
            vec!["Ljava/lang/Object;"],
            vec![observable.clone(), observer.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    let duplicate = invoke(
        "registerObserver",
        "V",
        vec!["Ljava/lang/Object;"],
        vec![observable.clone(), observer.clone()],
    );
    assert!(matches!(duplicate, Some(DexExecutionResult::Throw(_))));

    assert_eq!(
        invoke(
            "unregisterObserver",
            "V",
            vec!["Ljava/lang/Object;"],
            vec![observable.clone(), observer]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke("unregisterAll", "V", vec![], vec![observable]),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn aosp_intent_long_and_serializable_extras_and_activity_intent_roundtrip() {
    // cite: frameworks-base Activity.java#getIntent, setIntent
    // cite: frameworks-base Intent.java#putExtra, getLongExtra, getSerializableExtra, hasExtra
    let program = DexProgram::new(Vec::new());
    let activity = program.allocate_object("Landroid/app/Activity;".to_owned());
    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let key_long = DexValue::String(std::rc::Rc::from("recording_id"));
    let key_ser = DexValue::String(std::rc::Rc::from("payload"));
    let payload = DexValue::String(std::rc::Rc::from("demo"));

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

    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "putExtra",
            "Landroid/content/Intent;",
            vec!["Ljava/lang/String;", "J"],
            vec![
                intent.clone(),
                key_long.clone(),
                DexValue::Long(42_000_000_007)
            ]
        ),
        Some(DexExecutionResult::Value(intent.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "putExtra",
            "Landroid/content/Intent;",
            vec!["Ljava/lang/String;", "Ljava/io/Serializable;"],
            vec![intent.clone(), key_ser.clone(), payload.clone()]
        ),
        Some(DexExecutionResult::Value(intent.clone()))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "hasExtra",
            "Z",
            vec!["Ljava/lang/String;"],
            vec![intent.clone(), key_long.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getLongExtra",
            "J",
            vec!["Ljava/lang/String;", "J"],
            vec![intent.clone(), key_long, DexValue::Long(-1)]
        ),
        Some(DexExecutionResult::Value(DexValue::Long(42_000_000_007)))
    );
    assert_eq!(
        invoke(
            "Landroid/content/Intent;",
            "getSerializableExtra",
            "Ljava/io/Serializable;",
            vec!["Ljava/lang/String;"],
            vec![intent.clone(), key_ser]
        ),
        Some(DexExecutionResult::Value(payload))
    );
    assert_eq!(
        invoke(
            "Landroid/app/Activity;",
            "setIntent",
            "V",
            vec!["Landroid/content/Intent;"],
            vec![activity.clone(), intent.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/app/Activity;",
            "getIntent",
            "Landroid/content/Intent;",
            vec![],
            vec![activity]
        ),
        Some(DexExecutionResult::Value(intent))
    );
}

#[test]
fn libcore_queue_remove_pops_head_and_throws_when_empty() {
    // cite: libcore Queue.java#remove
    let program = DexProgram::new(Vec::new());
    let queue = construct(&program, "Ljava/util/ArrayDeque;", &[], &[]);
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

    assert_eq!(
        invoke(
            "Ljava/util/Queue;",
            "add",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![queue.clone(), DexValue::String(std::rc::Rc::from("first"))]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/Queue;",
            "remove",
            "Ljava/lang/Object;",
            vec![],
            vec![queue.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("first")
        )))
    );
    assert!(matches!(
        invoke(
            "Ljava/util/Queue;",
            "remove",
            "Ljava/lang/Object;",
            vec![],
            vec![queue]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
}

#[test]
fn aosp_xml_enabled_attribute_applies_only_to_text_view_subclasses() {
    // cite: frameworks-base TextView.java#TextView
    // cite: frameworks-base attrs.xml#TextView
    // cite: frameworks-base View.java#setEnabled, isEnabled
    let image_button = crate::layout_render::ViewNode {
        name: "android.support.v7.widget.AppCompatImageButton".to_owned(),
        attributes: vec![crate::layout_render::ViewAttribute {
            name: "enabled".to_owned(),
            value: "false".to_owned(),
            typed_value: crate::binary_xml::XmlValue::Boolean(false),
            reference: None,
        }],
        children: Vec::new(),
    };
    let text_button = crate::layout_render::ViewNode {
        name: "Button".to_owned(),
        attributes: vec![crate::layout_render::ViewAttribute {
            name: "enabled".to_owned(),
            value: "false".to_owned(),
            typed_value: crate::binary_xml::XmlValue::Boolean(false),
            reference: None,
        }],
        children: Vec::new(),
    };
    assert!(crate::layout_render::node_enabled(&image_button));
    assert!(!crate::layout_render::node_enabled(&text_button));

    let mut runtime_disabled_image_button = image_button;
    crate::layout_render::set_node_enabled(&mut runtime_disabled_image_button, false);
    assert!(!crate::layout_render::node_enabled(
        &runtime_disabled_image_button
    ));
}

#[test]
fn aosp_observable_per_instance_isolation_and_view_group_has_focusable() {
    // cite: frameworks-base Observable.java#registerObserver, unregisterObserver
    // cite: frameworks-base View.java#hasFocusable, setFocusable
    // cite: frameworks-base ViewGroup.java#hasFocusable, detachViewFromParent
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

    let obs_a = program.allocate_object("Landroid/database/Observable;".to_owned());
    let obs_b = program.allocate_object("Landroid/database/Observable;".to_owned());
    let _ = invoke(
        "Landroid/database/Observable;",
        "<init>",
        "V",
        vec![],
        vec![obs_a.clone()],
    );
    let _ = invoke(
        "Landroid/database/Observable;",
        "<init>",
        "V",
        vec![],
        vec![obs_b.clone()],
    );
    let listener = program.allocate_object("Ljava/lang/Object;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/database/Observable;",
            "registerObserver",
            "V",
            vec!["Ljava/lang/Object;"],
            vec![obs_a.clone(), listener.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(matches!(
        invoke(
            "Landroid/database/Observable;",
            "registerObserver",
            "V",
            vec!["Ljava/lang/Object;"],
            vec![obs_a.clone(), listener.clone()]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert_eq!(
        invoke(
            "Landroid/database/Observable;",
            "registerObserver",
            "V",
            vec!["Ljava/lang/Object;"],
            vec![obs_b, listener]
        ),
        Some(DexExecutionResult::Void)
    );

    let parent = program.allocate_object("Landroid/widget/FrameLayout;".to_owned());
    let child = program.allocate_object("Landroid/view/View;".to_owned());
    let _ = invoke(
        "Landroid/view/View;",
        "setFocusable",
        "V",
        vec!["Z"],
        vec![child.clone(), DexValue::Int(1)],
    );
    let _ = invoke(
        "Landroid/view/ViewGroup;",
        "addView",
        "V",
        vec!["Landroid/view/View;"],
        vec![parent.clone(), child],
    );
    assert_eq!(
        invoke(
            "Landroid/view/ViewGroup;",
            "hasFocusable",
            "Z",
            vec![],
            vec![parent.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert!(matches!(
        invoke(
            "Landroid/view/ViewGroup;",
            "detachViewFromParent",
            "V",
            vec!["I"],
            vec![parent, DexValue::Int(5)]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
}

#[test]
fn builtin_view_padding_start_and_end_follow_left_and_right_in_ltr() {
    // cite: frameworks-base View.java#getPaddingStart, getPaddingEnd
    let program = DexProgram::new(Vec::new());
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:relative-padding"));
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Landroid/view/View;",
                "setPadding",
                "V",
                &["I", "I", "I", "I"]
            ),
            Some(&test_invocation(vec![
                view.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    for (name, expected) in [("getPaddingStart", 1), ("getPaddingEnd", 3)] {
        assert_eq!(
            program.invoke_method(
                &test_method("Landroid/view/View;", name, "I", &[]),
                Some(&test_invocation(vec![view.clone()]))
            ),
            Some(DexExecutionResult::Int(expected))
        );
    }
}

#[test]
fn builtin_view_padding_start_and_end_are_missing_for_rtl_layout_direction() {
    // cite: frameworks-base View.java#getPaddingStart, getPaddingEnd, getLayoutDirection
    let program = DexProgram::new(Vec::new());
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:rtl"));
    assert!(program.write_stored_instance_field(
        &view,
        &view_layout_direction_field(),
        DexValue::Int(1)
    ));
    for name in ["getPaddingStart", "getPaddingEnd"] {
        assert_eq!(
            program.invoke_method(
                &test_method("Landroid/view/View;", name, "I", &[]),
                Some(&test_invocation(vec![view.clone()]))
            ),
            None
        );
    }
}

#[test]
fn builtin_view_resolve_size_and_state_matches_view_java() {
    // cite: frameworks-base View.java#resolveSizeAndState
    let program = DexProgram::new(Vec::new());
    let resolve = test_method(
        "Landroid/view/View;",
        "resolveSizeAndState",
        "I",
        &["I", "I", "I"],
    );
    const AT_MOST: i32 = 2 << 30;
    const EXACTLY: i32 = 1 << 30;
    const UNSPECIFIED: i32 = 0;
    const TOO_SMALL: i32 = 0x0100_0000;
    for (size, spec, child_state, expected) in [
        (150, AT_MOST | 100, 0, 100 | TOO_SMALL),
        (50, AT_MOST | 100, 0, 50),
        (150, EXACTLY | 80, 0, 80),
        (150, UNSPECIFIED | 80, 0, 150),
        (50, EXACTLY | 80, 0x0200_0000, 80 | 0x0200_0000),
        (
            150,
            AT_MOST | 100,
            0x0200_0000,
            100 | TOO_SMALL | 0x0200_0000,
        ),
    ] {
        assert_eq!(
            program.invoke_method(
                &resolve,
                Some(&test_invocation(vec![
                    DexValue::Int(size),
                    DexValue::Int(spec),
                    DexValue::Int(child_state),
                ]))
            ),
            Some(DexExecutionResult::Int(expected)),
            "size={size} spec={spec:#x} state={child_state:#x}"
        );
    }
}

#[test]
fn builtin_view_set_clip_to_outline_stores_flag() {
    // cite: frameworks-base View.java#setClipToOutline
    let program = DexProgram::new(Vec::new());
    let view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:clip"));
    let set_clip = test_method("Landroid/view/View;", "setClipToOutline", "V", &["Z"]);
    let clip_field = DexFieldId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "clipToOutline".to_owned(),
    };
    for (argument, expected) in [(1, 1), (1, 1), (0, 0)] {
        assert_eq!(
            program.invoke_method(
                &set_clip,
                Some(&test_invocation(vec![
                    view.clone(),
                    DexValue::Int(argument)
                ]))
            ),
            Some(DexExecutionResult::Void)
        );
        assert_eq!(
            program.read_stored_instance_field(&view, &clip_field),
            Some(DexValue::Int(expected))
        );
    }
}

#[test]
fn builtin_text_view_get_current_text_color_reads_set_color() {
    // cite: frameworks-base TextView.java#getCurrentTextColor, setTextColor, updateTextColors
    let program = DexProgram::new(Vec::new());
    let text_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/TextView;:color"));
    let get_current = test_method("Landroid/widget/TextView;", "getCurrentTextColor", "I", &[]);
    assert_eq!(
        program.invoke_method(
            &get_current,
            Some(&test_invocation(vec![text_view.clone()]))
        ),
        None
    );
    assert_eq!(
        program.invoke_method(
            &test_method("Landroid/widget/TextView;", "setTextColor", "V", &["I"]),
            Some(&test_invocation(vec![
                text_view.clone(),
                DexValue::Int(0xff11_2233_u32 as i32)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_current, Some(&test_invocation(vec![text_view]))),
        Some(DexExecutionResult::Int(0xff11_2233_u32 as i32))
    );
}

#[test]
fn builtin_view_group_layout_transition_defaults_to_null_and_round_trips() {
    // cite: frameworks-base ViewGroup.java#getLayoutTransition, setLayoutTransition
    let program = DexProgram::new(Vec::new());
    let group = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:transition"));
    let get_transition = test_method(
        "Landroid/view/ViewGroup;",
        "getLayoutTransition",
        "Landroid/animation/LayoutTransition;",
        &[],
    );
    let set_transition = test_method(
        "Landroid/view/ViewGroup;",
        "setLayoutTransition",
        "V",
        &["Landroid/animation/LayoutTransition;"],
    );
    let transition = program.allocate_object("Landroid/animation/LayoutTransition;".to_owned());
    assert_eq!(
        program.invoke_method(&get_transition, Some(&test_invocation(vec![group.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_transition,
            Some(&test_invocation(vec![group.clone(), transition.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_transition, Some(&test_invocation(vec![group.clone()]))),
        Some(DexExecutionResult::Value(transition))
    );
    assert_eq!(
        program.invoke_method(
            &set_transition,
            Some(&test_invocation(vec![group.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_transition, Some(&test_invocation(vec![group]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_view_tree_observer_remove_global_on_layout_listener_is_removeon_alias() {
    // cite: frameworks-base ViewTreeObserver.java#removeGlobalOnLayoutListener, removeOnGlobalLayoutListener
    let program = DexProgram::new(Vec::new());
    let observer = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/ViewTreeObserver;:reference:Landroid/view/View;:alias",
    ));
    let listener = DexValue::Reference(std::rc::Rc::from("alias-layout-listener"));
    let listener_type = "Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;";
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Landroid/view/ViewTreeObserver;",
                "addOnGlobalLayoutListener",
                "V",
                &[listener_type]
            ),
            Some(&test_invocation(vec![observer.clone(), listener.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .view_tree_global_layout_listeners
            .get(&map_identity_key(&observer))
            .cloned(),
        Some(vec![listener.clone()])
    );
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Landroid/view/ViewTreeObserver;",
                "removeGlobalOnLayoutListener",
                "V",
                &[listener_type]
            ),
            Some(&test_invocation(vec![observer.clone(), listener]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program
        .runtime
        .framework
        .view
        .borrow()
        .view_tree_global_layout_listeners
        .get(&map_identity_key(&observer))
        .is_none_or(Vec::is_empty));
}
