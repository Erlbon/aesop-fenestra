use super::super::*;
use super::helpers::*;

#[test]
fn builtin_base_adapter_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/widget/BaseAdapter;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let item_view_type = DexMethodId {
        class_descriptor: "Landroid/widget/Adapter;".to_owned(),
        name: "getItemViewType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let view_type_count = DexMethodId {
        class_descriptor: "Landroid/widget/BaseAdapter;".to_owned(),
        name: "getViewTypeCount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &item_view_type,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("adapter")),
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &view_type_count,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("adapter")
            )]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_data_set_observer_constructor_and_callbacks_return_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/database/DataSetObserver;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_changed = DexMethodId {
        class_descriptor: "Landroid/database/DataSetObserver;".to_owned(),
        name: "onChanged".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let on_invalidated = DexMethodId {
        class_descriptor: "Landroid/database/DataSetObserver;".to_owned(),
        name: "onInvalidated".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let register_observer = DexMethodId {
        class_descriptor: "Landroid/widget/Adapter;".to_owned(),
        name: "registerDataSetObserver".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/database/DataSetObserver;".to_owned()],
        },
    };
    let unregister_observer = DexMethodId {
        class_descriptor: "Landroid/widget/Adapter;".to_owned(),
        name: "unregisterDataSetObserver".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/database/DataSetObserver;".to_owned()],
        },
    };
    let adapter = DexValue::Reference(std::rc::Rc::from("Landroid/widget/Adapter;:popup"));
    let observer = DexValue::Reference(std::rc::Rc::from(
        "Landroid/database/DataSetObserver;:popup",
    ));

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&on_changed, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&on_invalidated, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &register_observer,
            Some(&test_invocation(vec![adapter.clone(), observer.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&adapter, &adapter_data_set_observer_field()),
        Some(observer.clone())
    );
    assert_eq!(
        program.invoke_method(
            &unregister_observer,
            Some(&test_invocation(vec![adapter.clone(), observer]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&adapter, &adapter_data_set_observer_field()),
        Some(DexValue::Null)
    );
}

#[test]
fn builtin_abs_list_view_cache_color_hint_round_trips() {
    let program = DexProgram::new(Vec::new());
    let set_cache_color_hint = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "setCacheColorHint".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_cache_color_hint = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "getCacheColorHint".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_scroll_listener = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "setOnScrollListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/widget/AbsListView$OnScrollListener;".to_owned()],
        },
    };
    let get_list_padding_top = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "getListPaddingTop".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_divider_height = DexMethodId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        name: "setDividerHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_divider_height = DexMethodId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        name: "getDividerHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_divider = DexMethodId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        name: "setDivider".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/drawable/Drawable;".to_owned()],
        },
    };
    let get_divider = DexMethodId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        name: "getDivider".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/drawable/Drawable;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_in_touch_mode = DexMethodId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        name: "isInTouchMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:popup"));
    let scroll_listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/AbsListView$OnScrollListener;:popup",
    ));

    assert_eq!(
        program.invoke_method(
            &get_cache_color_hint,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_cache_color_hint,
            Some(&test_invocation(vec![list_view.clone(), DexValue::Int(16)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_cache_color_hint,
            Some(&test_invocation(vec![list_view]))
        ),
        Some(DexExecutionResult::Int(16))
    );
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:popup"));
    assert_eq!(
        program.invoke_method(
            &set_scroll_listener,
            Some(&test_invocation(vec![
                list_view.clone(),
                scroll_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&list_view, &abs_list_view_scroll_listener_field()),
        Some(scroll_listener)
    );
    assert_eq!(
        program.invoke_method(
            &get_list_padding_top,
            Some(&test_invocation(vec![list_view]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:popup"));
    assert_eq!(
        program.invoke_method(
            &get_divider_height,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_divider_height,
            Some(&test_invocation(vec![list_view.clone(), DexValue::Int(3)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_divider_height, Some(&test_invocation(vec![list_view]))),
        Some(DexExecutionResult::Int(3))
    );
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:popup"));
    let divider = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/Drawable;:divider",
    ));
    assert_eq!(
        program.invoke_method(
            &get_divider,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_divider,
            Some(&test_invocation(vec![list_view.clone(), divider.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_divider,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(divider))
    );
    assert_eq!(
        program.invoke_method(&is_in_touch_mode, Some(&test_invocation(vec![list_view]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_horizontal_scroll_view_full_scroll_records_requested_edge() {
    let program = DexProgram::new(Vec::new());
    let full_scroll = DexMethodId {
        class_descriptor: "Landroid/widget/HorizontalScrollView;".to_owned(),
        name: "fullScroll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let scroll_view = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/HorizontalScrollView;:calculator-input",
    ));

    assert_eq!(
        program.invoke_method(
            &full_scroll,
            Some(&test_invocation(vec![
                scroll_view.clone(),
                DexValue::Int(66)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&scroll_view, &horizontal_scroll_view_scroll_x_field()),
        Some(DexValue::Int(i32::MAX))
    );
    assert_eq!(
        program.invoke_method(
            &full_scroll,
            Some(&test_invocation(vec![
                scroll_view.clone(),
                DexValue::Int(17)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&scroll_view, &horizontal_scroll_view_scroll_x_field()),
        Some(DexValue::Int(0))
    );
}

#[test]
fn builtin_adapter_view_adapter_round_trips() {
    let program = DexProgram::new(Vec::new());
    let set_adapter = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "setAdapter".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/widget/ListAdapter;".to_owned()],
        },
    };
    let get_adapter = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "getAdapter".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/widget/ListAdapter;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:popup"));
    let adapter = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListAdapter;:popup"));

    assert_eq!(
        program.invoke_method(
            &get_adapter,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_adapter,
            Some(&test_invocation(vec![list_view.clone(), adapter.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_adapter, Some(&test_invocation(vec![list_view]))),
        Some(DexExecutionResult::Value(adapter))
    );
}

#[test]
fn builtin_adapter_view_item_listeners_round_trip() {
    let program = DexProgram::new(Vec::new());
    let set_click_listener = DexMethodId {
        class_descriptor: "Landroid/widget/AdapterView;".to_owned(),
        name: "setOnItemClickListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/widget/AdapterView$OnItemClickListener;".to_owned()],
        },
    };
    let get_click_listener = DexMethodId {
        class_descriptor: "Landroid/widget/AdapterView;".to_owned(),
        name: "getOnItemClickListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/widget/AdapterView$OnItemClickListener;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_selected_listener = DexMethodId {
        class_descriptor: "Landroid/widget/AdapterView;".to_owned(),
        name: "setOnItemSelectedListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/widget/AdapterView$OnItemSelectedListener;".to_owned()],
        },
    };
    let get_selected_listener = DexMethodId {
        class_descriptor: "Landroid/widget/AdapterView;".to_owned(),
        name: "getOnItemSelectedListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/widget/AdapterView$OnItemSelectedListener;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_selection = DexMethodId {
        class_descriptor: "Landroid/widget/AdapterView;".to_owned(),
        name: "setSelection".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_selected_item_position = DexMethodId {
        class_descriptor: "Landroid/widget/AdapterView;".to_owned(),
        name: "getSelectedItemPosition".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let list_view = DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:popup"));
    let click_listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/AdapterView$OnItemClickListener;:popup",
    ));
    let selected_listener = DexValue::Reference(std::rc::Rc::from(
        "Landroid/widget/AdapterView$OnItemSelectedListener;:popup",
    ));

    assert_eq!(
        program.invoke_method(
            &get_click_listener,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_click_listener,
            Some(&test_invocation(vec![
                list_view.clone(),
                click_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_click_listener,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(click_listener))
    );
    assert_eq!(
        program.invoke_method(
            &get_selected_listener,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_selected_listener,
            Some(&test_invocation(vec![
                list_view.clone(),
                selected_listener.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_selected_listener,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Value(selected_listener))
    );
    assert_eq!(
        program.invoke_method(
            &get_selected_item_position,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &set_selection,
            Some(&test_invocation(vec![list_view.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_selected_item_position,
            Some(&test_invocation(vec![list_view]))
        ),
        Some(DexExecutionResult::Int(2))
    );
}

#[test]
fn builtin_view_widget_context_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/widget/FrameLayout;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("frame")),
                DexValue::Reference(std::rc::Rc::from("context")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_popup_window_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/util/AttributeSet;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let set_overlap_anchor = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setOverlapAnchor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_background = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setBackgroundDrawable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/drawable/Drawable;".to_owned()],
        },
    };
    let get_background = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "getBackground".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/drawable/Drawable;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_input_method_mode = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setInputMethodMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_input_method_mode = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "getInputMethodMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_max_available_height = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "getMaxAvailableHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILIZ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "I".to_owned(),
                "Z".to_owned(),
            ],
        },
    };
    let set_window_layout_type = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setWindowLayoutType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_window_layout_type = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "getWindowLayoutType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_is_clipped_to_screen = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setIsClippedToScreen".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_epicenter_bounds = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setEpicenterBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned()],
        },
    };
    let get_epicenter_bounds = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "getEpicenterBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/Rect;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_content_view = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "setContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let get_content_view = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "getContentView".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_showing = DexMethodId {
        class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
        name: "isShowing".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let popup = DexValue::Reference(std::rc::Rc::from("popup"));
    let drawable = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/Drawable;:popup",
    ));

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_background, Some(&test_invocation(vec![popup.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set_overlap_anchor,
            Some(&test_invocation(vec![popup.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&popup, &popup_window_overlap_anchor_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_background,
            Some(&test_invocation(vec![popup.clone(), drawable.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_background, Some(&test_invocation(vec![popup.clone()]))),
        Some(DexExecutionResult::Value(drawable))
    );
    assert_eq!(
        program.invoke_method(
            &get_input_method_mode,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_input_method_mode,
            Some(&test_invocation(vec![popup.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_input_method_mode,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    // cite: frameworks-base PopupWindow.java#getMaxAvailableHeight
    assert_eq!(
        program.invoke_method(
            &get_max_available_height,
            Some(&test_invocation(vec![
                popup.clone(),
                DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:anchor")),
                DexValue::Int(12),
                DexValue::Int(1)
            ]))
        ),
        None
    );
    assert_eq!(
        program.invoke_method(
            &set_background,
            Some(&test_invocation(vec![popup.clone(), DexValue::Null]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_max_available_height,
            Some(&test_invocation(vec![
                popup.clone(),
                DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:anchor")),
                DexValue::Int(12),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(748))
    );
    assert_eq!(
        program.invoke_method(
            &get_window_layout_type,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_window_layout_type,
            Some(&test_invocation(vec![popup.clone(), DexValue::Int(1002)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_window_layout_type,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Int(1002))
    );
    assert_eq!(
        program.invoke_method(
            &set_is_clipped_to_screen,
            Some(&test_invocation(vec![popup.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&popup, &popup_window_is_clipped_to_screen_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_epicenter_bounds,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let epicenter = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Rect;:popup"));
    assert_eq!(
        program.invoke_method(
            &set_epicenter_bounds,
            Some(&test_invocation(vec![popup.clone(), epicenter.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_epicenter_bounds,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Value(epicenter))
    );
    assert_eq!(
        program.invoke_method(
            &get_content_view,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    let content_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:popup-content"));
    assert_eq!(
        program.invoke_method(
            &set_content_view,
            Some(&test_invocation(vec![popup.clone(), content_view.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_content_view,
            Some(&test_invocation(vec![popup.clone()]))
        ),
        Some(DexExecutionResult::Value(content_view))
    );
    assert_eq!(
        program.invoke_method(&is_showing, Some(&test_invocation(vec![popup]))),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base PopupWindow.java#getMaxAvailableHeight, setOverlapAnchor
// cite: frameworks-base View.java#getLocationOnScreen, getLocationInWindow, transformFromViewToWindowSpace
#[test]
fn popup_window_available_height_uses_custom_display_visible_frame_and_anchor_geometry() {
    let program = DexProgram::with_config(Vec::new(), FenestraConfig::with_display_size(360, 800));
    let popup = DexValue::Reference(std::rc::Rc::from("Landroid/widget/PopupWindow;:geometry"));
    let parent = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:geometry"));
    let anchor = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:geometry"));

    for (view, bounds) in [
        (
            &parent,
            [("left", 0), ("top", 50), ("right", 360), ("bottom", 750)],
        ),
        (
            &anchor,
            [("left", 20), ("top", 100), ("right", 60), ("bottom", 140)],
        ),
    ] {
        for (name, value) in bounds {
            assert!(program.write_stored_instance_field(
                view,
                &view_bounds_int_field(name),
                DexValue::Int(value),
            ));
        }
    }
    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .view_parents
        .insert(map_identity_key(&anchor), parent.clone());
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime.runtime_view_roots.push(DexRuntimeViewRoot {
            view_key: map_identity_key(&parent),
            class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        });
        runtime.window_visible_frame = Some((360, 700));
    }

    let invocation = |ignore_bottom_decorations| {
        test_invocation(vec![
            popup.clone(),
            anchor.clone(),
            DexValue::Int(10),
            DexValue::Int(ignore_bottom_decorations),
        ])
    };
    assert_eq!(
        program
            .fw()
            .popup_window_max_available_height(&invocation(0)),
        Some(500)
    );
    assert!(program.write_stored_instance_field(
        &popup,
        &popup_window_overlap_anchor_field(),
        DexValue::Int(1),
    ));
    assert_eq!(
        program
            .fw()
            .popup_window_max_available_height(&invocation(0)),
        Some(540)
    );
    assert_eq!(
        program
            .fw()
            .popup_window_max_available_height(&invocation(1)),
        Some(640)
    );
}

// cite: frameworks-base PopupWindow.java#getMaxAvailableHeight
// cite: frameworks-base Drawable.java#getPadding
// cite: frameworks-base InsetDrawable.java#getPadding
#[test]
fn popup_window_available_height_subtracts_background_padding() {
    let program = DexProgram::with_config(Vec::new(), FenestraConfig::with_display_size(360, 800));
    let popup = DexValue::Reference(std::rc::Rc::from("Landroid/widget/PopupWindow;:padded"));
    let parent = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:padded"));
    let anchor = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:padded"));
    for (view, bounds) in [
        (
            &parent,
            [("left", 0), ("top", 50), ("right", 360), ("bottom", 750)],
        ),
        (
            &anchor,
            [("left", 20), ("top", 100), ("right", 60), ("bottom", 140)],
        ),
    ] {
        for (name, value) in bounds {
            assert!(program.write_stored_instance_field(
                view,
                &view_bounds_int_field(name),
                DexValue::Int(value),
            ));
        }
    }
    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .view_parents
        .insert(map_identity_key(&anchor), parent.clone());
    {
        let mut runtime = program.runtime.framework.view.borrow_mut();
        runtime.runtime_view_roots.push(DexRuntimeViewRoot {
            view_key: map_identity_key(&parent),
            class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        });
        runtime.window_visible_frame = Some((360, 700));
    }
    let invocation = test_invocation(vec![
        popup.clone(),
        anchor,
        DexValue::Int(10),
        DexValue::Int(0),
    ]);

    let color = program.allocate_object("Landroid/graphics/drawable/ColorDrawable;".to_owned());
    assert!(program.write_stored_instance_field(
        &popup,
        &popup_window_background_field(),
        color.clone()
    ));
    assert_eq!(
        program.fw().popup_window_max_available_height(&invocation),
        Some(500)
    );

    let inset = program.allocate_object("Landroid/graphics/drawable/InsetDrawable;".to_owned());
    assert_eq!(
        program.invoke_method(
            &test_method(
                "Landroid/graphics/drawable/InsetDrawable;",
                "<init>",
                "V",
                &["Landroid/graphics/drawable/Drawable;", "I", "I", "I", "I"],
            ),
            Some(&test_invocation(vec![
                inset.clone(),
                color,
                DexValue::Int(4),
                DexValue::Int(8),
                DexValue::Int(4),
                DexValue::Int(6),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program.write_stored_instance_field(&popup, &popup_window_background_field(), inset));
    assert_eq!(
        program.fw().popup_window_max_available_height(&invocation),
        Some(486)
    );

    let layers = program.allocate_object("Landroid/graphics/drawable/LayerDrawable;".to_owned());
    assert!(program.write_stored_instance_field(&popup, &popup_window_background_field(), layers));
    assert_eq!(
        program.fw().popup_window_max_available_height(&invocation),
        None
    );
}

#[test]
// cite: frameworks-base PopupMenu.java#PopupMenu, getMenu
fn popup_menu_keeps_one_menu_for_its_lifetime() {
    let program = DexProgram::new(Vec::new());
    let popup = DexValue::Reference(std::rc::Rc::from("Landroid/widget/PopupMenu;:1"));
    let context = DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;:1"));
    let anchor = view_reference(2131034112);

    let constructor = DexMethodId {
        class_descriptor: "Landroid/widget/PopupMenu;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/view/View;".to_owned(),
            ],
        },
    };
    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                popup.clone(),
                context,
                anchor.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );

    let get_menu = DexMethodId {
        class_descriptor: "Landroid/widget/PopupMenu;".to_owned(),
        name: "getMenu".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/Menu;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = || program.invoke_method(&get_menu, Some(&test_invocation(vec![popup.clone()])));
    let Some(DexExecutionResult::Value(menu)) = get() else {
        panic!("getMenu should return a Menu");
    };
    assert_eq!(value_class_descriptor(&menu), Some("Landroid/view/Menu;"));
    assert_eq!(get(), Some(DexExecutionResult::Value(menu)));
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter, getCount, getItem, getPosition, add, clear
// cite: frameworks-base AbsListView.java#setChoiceMode, setItemChecked, isItemChecked, getCheckedItemPosition, getCheckedItemPositions, clearChoices
// cite: frameworks-base ListView.java#setItemsCanFocus, getItemsCanFocus
// cite: frameworks-base View.java#setScrollIndicators, getScrollIndicators
#[test]
fn array_adapter_and_abs_list_view_single_and_multiple_choice_modes() {
    let program = DexProgram::new(Vec::new());
    let context = DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;:1"));
    let adapter = program.allocate_object("Landroid/widget/ArrayAdapter;".to_owned());
    let items = program
        .allocate_array("[Ljava/lang/CharSequence;".to_owned(), 3)
        .expect("items array");
    program.array_set(&items, 0, DexValue::String(std::rc::Rc::from("Light")));
    program.array_set(&items, 1, DexValue::String(std::rc::Rc::from("Dark")));
    program.array_set(
        &items,
        2,
        DexValue::String(std::rc::Rc::from("System default")),
    );

    let ctor = DexMethodId {
        class_descriptor: "Landroid/widget/ArrayAdapter;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLIIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "[Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    assert_eq!(
        program.invoke_method(
            &ctor,
            Some(&test_invocation(vec![
                adapter.clone(),
                context,
                DexValue::Int(0x0109_0012),
                DexValue::Int(0x0102_0014),
                items,
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let get_count = DexMethodId {
        class_descriptor: "Landroid/widget/ArrayAdapter;".to_owned(),
        name: "getCount".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    assert_eq!(
        program.invoke_method(&get_count, Some(&test_invocation(vec![adapter.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Int(3)))
    );
    let get_item = DexMethodId {
        class_descriptor: "Landroid/widget/ArrayAdapter;".to_owned(),
        name: "getItem".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    assert_eq!(
        program.invoke_method(
            &get_item,
            Some(&test_invocation(vec![adapter.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("Dark")
        )))
    );
    let get_position = DexMethodId {
        class_descriptor: "Landroid/widget/ArrayAdapter;".to_owned(),
        name: "getPosition".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    assert_eq!(
        program.invoke_method(
            &get_position,
            Some(&test_invocation(vec![
                adapter.clone(),
                DexValue::String(std::rc::Rc::from("System default")),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Int(2)))
    );

    let list_view = program.allocate_object("Landroid/widget/ListView;".to_owned());
    let set_choice_mode = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "setChoiceMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set_item_checked = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "setItemChecked".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Z".to_owned()],
        },
    };
    let is_item_checked = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "isItemChecked".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_checked_pos = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "getCheckedItemPosition".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let clear_choices = DexMethodId {
        class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
        name: "clearChoices".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    program.invoke_method(
        &set_choice_mode,
        Some(&test_invocation(vec![list_view.clone(), DexValue::Int(1)])),
    );
    program.invoke_method(
        &set_item_checked,
        Some(&test_invocation(vec![
            list_view.clone(),
            DexValue::Int(0),
            DexValue::Int(1),
        ])),
    );
    program.invoke_method(
        &set_item_checked,
        Some(&test_invocation(vec![
            list_view.clone(),
            DexValue::Int(2),
            DexValue::Int(1),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &is_item_checked,
            Some(&test_invocation(vec![list_view.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &is_item_checked,
            Some(&test_invocation(vec![list_view.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_checked_pos,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    program.invoke_method(
        &clear_choices,
        Some(&test_invocation(vec![list_view.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &get_checked_pos,
            Some(&test_invocation(vec![list_view.clone()]))
        ),
        Some(DexExecutionResult::Int(-1))
    );

    let set_indicators = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "setScrollIndicators".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let get_indicators = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "getScrollIndicators".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    program.invoke_method(
        &set_indicators,
        Some(&test_invocation(vec![
            list_view.clone(),
            DexValue::Int(3),
            DexValue::Int(3),
        ])),
    );
    assert_eq!(
        program.invoke_method(&get_indicators, Some(&test_invocation(vec![list_view]))),
        Some(DexExecutionResult::Int(3))
    );
}

// cite: frameworks-base NumberPicker.java#setValue, changeValueByOne, setWrapSelectorWheel
#[test]
fn number_picker_clamps_set_values_and_wraps_when_its_arrow_is_clicked() {
    let program = DexProgram::new(Vec::new());
    let method = |name: &str, shorty: &str, return_type: &str, parameters: &[&str]| DexMethodId {
        class_descriptor: "Landroid/widget/NumberPicker;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: shorty.to_owned(),
            return_type: return_type.to_owned(),
            parameters: parameters.iter().map(|it| (*it).to_owned()).collect(),
        },
    };
    let picker = program
        .fw()
        .allocate_object("Landroid/widget/NumberPicker;".to_owned());
    let call = |id: DexMethodId, arguments: Vec<DexValue>| {
        program.invoke_method(&id, Some(&test_invocation(arguments)))
    };
    let init = method(
        "<init>",
        "VLL",
        "V",
        &["Landroid/content/Context;", "Landroid/util/AttributeSet;"],
    );
    call(init, vec![picker.clone(), DexValue::Null, DexValue::Null]);
    for (name, value) in [("setMinValue", 1), ("setMaxValue", 6), ("setValue", 50)] {
        call(
            method(name, "VI", "V", &["I"]),
            vec![picker.clone(), DexValue::Int(value)],
        );
    }
    let value = || call(method("getValue", "I", "I", &[]), vec![picker.clone()]);
    assert_eq!(value(), Some(DexExecutionResult::Int(6)));

    let (arrow, listener) = {
        let view = program.fw().framework().view.borrow();
        let key = crate::framework::helpers::map_identity_key(&picker);
        let arrow = view.view_group_children.get(&key).unwrap()[2].clone();
        let key = crate::framework::helpers::map_identity_key(&arrow);
        let listener = view.view_click_listeners.get(&key).unwrap().clone();
        (arrow, listener)
    };
    program
        .fw()
        .dispatch_view_click_listener(listener, arrow, 0)
        .unwrap();
    assert_eq!(value(), Some(DexExecutionResult::Int(1)));
}

// cite: frameworks-base ListView.java#setupChild
// cite: frameworks-base AbsListView.java#setItemChecked, updateOnScreenCheckedViews
// cite: frameworks-base ViewGroup.java#addView
#[test]
fn captured_rows_hold_added_views_and_follow_the_checked_item() {
    let program = DexProgram::new(Vec::new());
    let reference = |value: &str| DexValue::Reference(std::rc::Rc::from(value));
    let list = reference("Landroid/widget/ListView;:layout/2131492890/id/2131296736");
    let rows = [
        reference("Landroid/widget/CheckedTextView;:layout/2131492887/inst/1"),
        reference("Landroid/widget/CheckedTextView;:layout/2131492887/inst/2"),
    ];
    let settings_row = reference("Landroid/widget/LinearLayout;:layout/2131492982/inst/3");
    let frame = reference("Landroid/widget/LinearLayout;:layout/2131492982/inst/3/id/16908312");
    let switch = reference("Landroid/widget/Switch;:layout/2131230928/inst/4");
    {
        let mut view = program.runtime.framework.view.borrow_mut();
        view.view_group_children
            .insert(map_identity_key(&list), rows.to_vec());
        view.view_group_children
            .insert(map_identity_key(&settings_row), vec![frame.clone()]);
        view.view_group_children
            .insert(map_identity_key(&frame), vec![switch]);
    }

    let captured = program.fw().capture_adapter_row(&settings_row, 2131492982);
    assert_eq!(
        captured.views.container_layouts,
        vec![(16908312, 2131230928)]
    );

    program.write_stored_instance_field(&list, &view_id_field(), DexValue::Int(2131296736));
    for row in &rows {
        program.write_stored_instance_field(row, &view_id_field(), DexValue::Int(16908308));
    }
    program.fw().store_adapter_rows(DexAdapterRows {
        adapter_view_id: 2131296736,
        item_layout_id: 2131492887,
        rows: rows
            .iter()
            .map(|row| program.fw().capture_adapter_row(row, 2131492887))
            .collect(),
    });
    let call = |name: &str, shorty: &str, parameters: &[&str], arguments: Vec<DexValue>| {
        let method = DexMethodId {
            class_descriptor: "Landroid/widget/AbsListView;".to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: shorty.to_owned(),
                return_type: "V".to_owned(),
                parameters: parameters.iter().map(|p| (*p).to_owned()).collect(),
            },
        };
        assert_eq!(
            program.invoke_method(&method, Some(&test_invocation(arguments))),
            Some(DexExecutionResult::Void)
        );
    };
    let checked = || -> Vec<bool> {
        program.runtime.framework.view.borrow().adapter_rows[&2131296736]
            .rows
            .iter()
            .map(|row| row.views.checked_states[0].checked)
            .collect()
    };
    call(
        "setChoiceMode",
        "VI",
        &["I"],
        vec![list.clone(), DexValue::Int(1)],
    );
    for (position, expected) in [(0, vec![true, false]), (1, vec![false, true])] {
        call(
            "setItemChecked",
            "VIZ",
            &["I", "Z"],
            vec![list.clone(), DexValue::Int(position), DexValue::Int(1)],
        );
        assert_eq!(checked(), expected);
    }
}
