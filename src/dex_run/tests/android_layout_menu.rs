use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

#[test]
fn builtin_view_group_remove_all_views_returns_void() {
    let program = DexProgram::new(Vec::new());
    let remove_all_views = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "removeAllViews".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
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
    let request_layout = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "requestLayout".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_layout_transition = DexMethodId {
        class_descriptor: "Landroid/view/ViewGroup;".to_owned(),
        name: "setLayoutTransition".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/animation/LayoutTransition;".to_owned()],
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

    assert_eq!(
        program.invoke_method(&remove_all_views, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&add_view, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&request_layout, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_layout_transition,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:transition")),
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_child_count, None),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_layout_transition_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/animation/LayoutTransition;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let disable_transition_type = DexMethodId {
        class_descriptor: "Landroid/animation/LayoutTransition;".to_owned(),
        name: "disableTransitionType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let animator_listener = DexMethodId {
        class_descriptor: "Landroid/animation/AnimatorListenerAdapter;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from(
            "Landroid/animation/LayoutTransition;:main",
        )),
        DexValue::Int(4),
    ]);

    assert_eq!(
        program.invoke_method(&constructor, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&disable_transition_type, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&animator_listener, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_over_scroller_abort_animation_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/widget/OverScroller;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let interpolator_constructor = DexMethodId {
        class_descriptor: "Landroid/widget/OverScroller;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/view/animation/Interpolator;".to_owned(),
            ],
        },
    };
    let method = DexMethodId {
        class_descriptor: "Landroid/widget/OverScroller;".to_owned(),
        name: "abortAnimation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let constructor_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/widget/OverScroller;:main")),
        DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
    ]);
    let interpolator_constructor_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/widget/OverScroller;:main")),
        DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
        DexValue::Null,
    ]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &interpolator_constructor,
            Some(&interpolator_constructor_invocation)
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_edge_effect_constructors_return_void() {
    let program = DexProgram::new(Vec::new());
    let context_constructor = DexMethodId {
        class_descriptor: "Landroid/widget/EdgeEffect;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let attrs_constructor = DexMethodId {
        class_descriptor: "Landroid/widget/EdgeEffect;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Landroid/util/AttributeSet;".to_owned(),
            ],
        },
    };

    assert_eq!(
        program.invoke_method(
            &context_constructor,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Landroid/widget/EdgeEffect;:main")),
                DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &attrs_constructor,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Landroid/widget/EdgeEffect;:main")),
                DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_layout_inflater_from_returns_bootstrap_reference() {
    let program = DexProgram::new(Vec::new());
    let from = DexMethodId {
        class_descriptor: "Landroid/view/LayoutInflater;".to_owned(),
        name: "from".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/view/LayoutInflater;".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let inflate = DexMethodId {
        class_descriptor: "Landroid/view/LayoutInflater;".to_owned(),
        name: "inflate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LILZ".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Landroid/view/ViewGroup;".to_owned(),
                "Z".to_owned(),
            ],
        },
    };
    let inflate_without_attach = DexMethodId {
        class_descriptor: "Landroid/view/LayoutInflater;".to_owned(),
        name: "inflate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIL".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/view/ViewGroup;".to_owned()],
        },
    };
    let get_factory = DexMethodId {
        class_descriptor: "Landroid/view/LayoutInflater;".to_owned(),
        name: "getFactory".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/view/LayoutInflater$Factory;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let clone_in_context = DexMethodId {
        class_descriptor: "Landroid/view/LayoutInflater;".to_owned(),
        name: "cloneInContext".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/view/LayoutInflater;".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let set_factory2 = DexMethodId {
        class_descriptor: "Landroid/view/LayoutInflater;".to_owned(),
        name: "setFactory2".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/LayoutInflater$Factory2;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")),
        DexValue::Int(2131624225),
        DexValue::Null,
        DexValue::Int(0),
    ]);
    let no_attach_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")),
        DexValue::Int(2131624226),
        DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;.parent")),
    ]);
    let content_parent = view_reference(ANDROID_CONTENT_VIEW_ID);
    let attached_content_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")),
        DexValue::Int(2131624227),
        content_parent.clone(),
    ]);
    let factory_invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")),
        DexValue::Reference(std::rc::Rc::from(
            "Landroid/view/LayoutInflater$Factory2;.bootstrap",
        )),
    ]);

    assert_eq!(
        program.invoke_method(&from, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")
        )))
    );
    assert_eq!(
        program.invoke_method(&get_factory, None),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &clone_in_context,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")),
                DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/LayoutInflater;.bootstrap")
        )))
    );
    assert_eq!(
        program.invoke_method(&set_factory2, Some(&factory_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&inflate, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/View;:layout/2131624225")
        )))
    );
    // cite: frameworks-base LayoutInflater.java#inflate
    assert_eq!(
        program.invoke_method(&inflate_without_attach, Some(&no_attach_invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/ViewGroup;.parent")
        )))
    );
    assert_eq!(
        program.invoke_method(&inflate_without_attach, Some(&attached_content_invocation)),
        Some(DexExecutionResult::Value(content_parent))
    );
    // cite: frameworks-base ViewGroup.java#addView
    assert_eq!(
        program.fw().view_snapshot().inflated_layouts,
        vec![2131624227]
    );
    assert_eq!(
        program.fw().view_snapshot().content_layouts,
        vec![2131624227]
    );
}

#[test]
fn layout_element_class_descriptor_maps_android_and_custom_names() {
    assert_eq!(
        layout_element_class_descriptor("FrameLayout"),
        Some("Landroid/widget/FrameLayout;".to_owned())
    );
    assert_eq!(
        layout_element_class_descriptor("androidx.appcompat.view.menu.ListMenuItemView"),
        Some("Landroidx/appcompat/view/menu/ListMenuItemView;".to_owned())
    );
}

// cite: frameworks-base LayoutInflater.java#mConstructorSignature, createView
#[test]
fn frameworks_layout_inflater_uses_context_attribute_set_constructor() {
    let view = DexValue::Reference(std::rc::Rc::from("Lexample/View;:layout/42"));
    let context = DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap"));
    let attrs = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/res/XmlResourceParser;:layout/42",
    ));
    let candidates =
        inflated_view_constructor_candidates("Lexample/View;", &view, &context, &attrs);

    assert_eq!(candidates.len(), 1);
    assert_eq!(
        candidates[0].0.proto.descriptor(),
        "(Landroid/content/Context;Landroid/util/AttributeSet;)V"
    );
    assert_eq!(candidates[0].1, vec![view, context, attrs,]);
}

// cite: frameworks-base LayoutInflater.java#createViewFromTag, createView, mConstructorSignature, rInflate, rInflateChildren
#[test]
fn frameworks_layout_inflater_initializes_non_root_xml_children() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inflated_child_constructor_dex())
            .expect("inflated child constructor DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let layout_id = 42;
    let root = DexValue::Reference(std::rc::Rc::from("Landroid/widget/FrameLayout;:layout/42"));
    let root_key = map_identity_key(&root);
    let events = vec![
        XmlEvent::Start(crate::binary_xml::XmlStartElement {
            name: "FrameLayout".to_owned(),
            namespace: None,
            attributes: Vec::new(),
        }),
        XmlEvent::Start(crate::binary_xml::XmlStartElement {
            name: "example.InflatedChild".to_owned(),
            namespace: None,
            attributes: vec![crate::binary_xml::XmlAttribute {
                name: "tag".to_owned(),
                namespace: Some("http://schemas.android.com/apk/res/android".to_owned()),
                value: crate::binary_xml::XmlValue::String("layout/child_0".to_owned()),
            }],
        }),
        XmlEvent::End(crate::binary_xml::XmlEndElement {
            name: "example.InflatedChild".to_owned(),
            namespace: None,
        }),
        XmlEvent::End(crate::binary_xml::XmlEndElement {
            name: "FrameLayout".to_owned(),
            namespace: None,
        }),
    ];

    program
        .fw()
        .register_layout_events(
            layout_id,
            events,
            Some(&root),
            &root_key,
            None,
            None,
            0,
            Some(0),
        )
        .expect("layout event registration should initialize every inflated view");

    let child = layout_node_reference(layout_id, 1, "Lexample/InflatedChild;");
    // cite: frameworks-base View.java#View_tag, getTag
    assert_eq!(
        program.invoke_method(
            &DexMethodId {
                class_descriptor: "Landroid/view/View;".to_owned(),
                name: "getTag".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "L".to_owned(),
                    return_type: "Ljava/lang/Object;".to_owned(),
                    parameters: Vec::new(),
                },
            },
            Some(&test_invocation(vec![child.clone()])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            "layout/child_0".into()
        )))
    );
    let initialized = DexFieldId {
        class_descriptor: "Lexample/InflatedChild;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "initialized".to_owned(),
    };
    assert_eq!(
        program.read_stored_instance_field(&child, &initialized),
        Some(DexValue::Int(1))
    );
}

// cite: frameworks-base LayoutInflater.java#createViewFromTag, createView, mConstructorSignature, rInflate, rInflateChildren
// cite: frameworks-base TypedArray.java#getInt
// cite: frameworks-base public-final.xml#gravity
#[test]
fn frameworks_layout_inflater_positions_attribute_set_for_each_child_constructor() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inflated_attribute_constructor_dex())
            .expect("inflated attribute constructor DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let layout_id = 43;
    let descriptor = "Lexample/InflatedAttributeChild;";
    let root = DexValue::Reference(std::rc::Rc::from("Landroid/widget/FrameLayout;:layout/43"));
    let root_key = map_identity_key(&root);
    let events = vec![
        XmlEvent::Start(crate::binary_xml::XmlStartElement {
            name: "FrameLayout".to_owned(),
            namespace: None,
            attributes: Vec::new(),
        }),
        XmlEvent::Start(crate::binary_xml::XmlStartElement {
            name: "example.InflatedAttributeChild".to_owned(),
            namespace: None,
            attributes: vec![crate::binary_xml::XmlAttribute {
                name: "gravity".to_owned(),
                namespace: Some("http://schemas.android.com/apk/res/android".to_owned()),
                value: crate::binary_xml::XmlValue::Hex(0x30),
            }],
        }),
        XmlEvent::End(crate::binary_xml::XmlEndElement {
            name: "example.InflatedAttributeChild".to_owned(),
            namespace: None,
        }),
        XmlEvent::Start(crate::binary_xml::XmlStartElement {
            name: "example.InflatedAttributeChild".to_owned(),
            namespace: None,
            attributes: vec![crate::binary_xml::XmlAttribute {
                name: "gravity".to_owned(),
                namespace: Some("http://schemas.android.com/apk/res/android".to_owned()),
                value: crate::binary_xml::XmlValue::Hex(0x50),
            }],
        }),
        XmlEvent::End(crate::binary_xml::XmlEndElement {
            name: "example.InflatedAttributeChild".to_owned(),
            namespace: None,
        }),
        XmlEvent::End(crate::binary_xml::XmlEndElement {
            name: "FrameLayout".to_owned(),
            namespace: None,
        }),
    ];

    program
        .fw()
        .register_layout_events(
            layout_id,
            events,
            Some(&root),
            &root_key,
            None,
            None,
            0,
            Some(0),
        )
        .expect("layout event registration should preserve each child AttributeSet position");

    let first_child = layout_node_reference(layout_id, 1, descriptor);
    let second_child = layout_node_reference(layout_id, 2, descriptor);
    let gravity_value = DexFieldId {
        class_descriptor: descriptor.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "gravityValue".to_owned(),
    };
    assert_eq!(
        program.read_stored_instance_field(&first_child, &gravity_value),
        Some(DexValue::Int(0x30))
    );
    assert_eq!(
        program.read_stored_instance_field(&second_child, &gravity_value),
        Some(DexValue::Int(0x50))
    );
}

// cite: frameworks-base LayoutInflater.java#createView, mConstructorSignature
#[test]
fn frameworks_layout_inflater_rejects_dex_view_without_required_constructor() {
    let dex_file = crate::dex::parse_dex_file(
        "classes.dex",
        minimal_class_stub_dex("Lexample/InflatedChild;"),
    )
    .expect("inflated child class DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let child = DexValue::Reference(std::rc::Rc::from(
        "Lexample/InflatedChild;:layout/42/node/1",
    ));
    let attrs = xml_resource_parser_reference(42);

    let error = program
        .fw()
        .initialize_inflated_layout_root(&child, &attrs, 0)
        .expect_err("DEX view without the XML constructor should fail inflation");

    assert!(error
        .to_string()
        .contains("inflated DEX view lacks required constructor"));
}

#[test]
fn builtin_menu_inflater_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/view/MenuInflater;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/content/Context;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("Landroid/view/MenuInflater;.bootstrap")),
        DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
    ]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_appcompat_decor_content_parent_set_window_callback_returns_void() {
    let program = DexProgram::new(Vec::new());
    let set_window_callback = DexMethodId {
        class_descriptor: "Ln/n0;".to_owned(),
        name: "setWindowCallback".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/Window$Callback;".to_owned()],
        },
    };
    let set_window_title = DexMethodId {
        class_descriptor: "Ln/n0;".to_owned(),
        name: "setWindowTitle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(&set_window_callback, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&set_window_title, None),
        Some(DexExecutionResult::Void)
    );
}

fn new_menu(program: &DexProgram) -> DexValue {
    program.allocate_object("Landroid/view/Menu;".to_owned())
}

fn add_item(program: &DexProgram, menu: &DexValue, place: [i32; 3], title: &str) -> DexValue {
    let [group, id, order] = place.map(DexValue::Int);
    returned(on(
        program,
        menu,
        "add(IIILjava/lang/CharSequence;)Landroid/view/MenuItem;",
        &[group, id, order, string_value(title)],
    ))
}

fn item_ids(program: &DexProgram, menu: &DexValue) -> Vec<i32> {
    program
        .fw()
        .menu_items(menu)
        .iter()
        .map(|item| program.fw().menu_item_int(item, "mId"))
        .collect()
}

// cite: frameworks-base MenuBuilder.java#sCategoryToOrder, getOrdering, findInsertIndex, removeItem, getItem
// cite: frameworks-base Menu.java#CATEGORY_SYSTEM, CATEGORY_ALTERNATIVE
#[test]
fn menu_keeps_items_in_category_then_order_sequence() {
    let program = DexProgram::new(Vec::new());
    let menu = new_menu(&program);
    for (id, order) in [(1, 0x0002_0000), (2, 5), (3, 0x0004_0000), (4, 1), (5, 5)] {
        add_item(&program, &menu, [0, id, order], "item");
    }
    assert_eq!(item_ids(&program, &menu), [4, 2, 5, 3, 1]);

    on(&program, &menu, "removeItem(I)V", &[DexValue::Int(5)]);
    assert_eq!(item_ids(&program, &menu), [4, 2, 3, 1]);
    assert_eq!(
        on(&program, &menu, "size()I", &[]),
        Some(DexExecutionResult::Int(4))
    );

    let past_the_end = on(
        &program,
        &menu,
        "getItem(I)Landroid/view/MenuItem;",
        &[DexValue::Int(4)],
    );
    assert_eq!(
        thrown_class(past_the_end),
        "Ljava/lang/IndexOutOfBoundsException;"
    );
    let unknown_category = [0, 0, 0x0006_0000, 0].map(DexValue::Int);
    assert_eq!(
        thrown_class(on(
            &program,
            &menu,
            "add(IIILjava/lang/CharSequence;)Landroid/view/MenuItem;",
            &unknown_category,
        )),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: frameworks-base MenuBuilder.java#addSubMenu, findItem
// cite: frameworks-base SubMenuBuilder.java#getItem
#[test]
fn menu_finds_items_inside_sub_menus() {
    let program = DexProgram::new(Vec::new());
    let menu = new_menu(&program);
    let sub_menu = returned(on(
        &program,
        &menu,
        "addSubMenu(IIILjava/lang/CharSequence;)Landroid/view/SubMenu;",
        &[
            DexValue::Int(0),
            DexValue::Int(7),
            DexValue::Int(0),
            string_value("More"),
        ],
    ));
    let inner = add_item(&program, &sub_menu, [0, 8, 0], "Inner");
    let find = |id| {
        returned(on(
            &program,
            &menu,
            "findItem(I)Landroid/view/MenuItem;",
            &[DexValue::Int(id)],
        ))
    };
    let parent = find(7);

    assert_eq!(find(8), inner);
    assert_eq!(find(9), DexValue::Null);
    assert_eq!(
        returned(on(
            &program,
            &sub_menu,
            "getItem()Landroid/view/MenuItem;",
            &[]
        )),
        parent
    );
    assert_eq!(
        on(&program, &parent, "hasSubMenu()Z", &[]),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base MenuItemImpl.java#mFlags, mShortcutAlphabeticModifiers, getTitleCondensed, setAlphabeticShortcut, setShowAsAction, isActionViewExpanded
// cite: frameworks-base MenuBuilder.java#add
// cite: frameworks-base Resources.java#getText
#[test]
fn menu_item_reports_android_defaults_and_rejects_conflicting_action_flags() {
    let program = DexProgram::new(Vec::new());
    let menu = new_menu(&program);
    let item = returned(on(
        &program,
        &menu,
        "add(I)Landroid/view/MenuItem;",
        &[DexValue::Int(0x0104_000a)],
    ));
    for (signature, expected) in [
        ("getItemId()I", 0),
        ("getGroupId()I", 0),
        ("getOrder()I", 0),
        ("getAlphabeticShortcut()C", 0),
        ("isEnabled()Z", 1),
        ("isVisible()Z", 1),
        ("isCheckable()Z", 0),
        ("isChecked()Z", 0),
        ("isActionViewExpanded()Z", 0),
        ("expandActionView()Z", 0),
    ] {
        assert_eq!(
            on(&program, &item, signature, &[]),
            Some(DexExecutionResult::Int(expected)),
            "{signature}"
        );
    }
    assert_eq!(
        on(
            &program,
            &item,
            "getTitleCondensed()Ljava/lang/CharSequence;",
            &[]
        ),
        string_outcome("OK")
    );

    on(
        &program,
        &item,
        "setAlphabeticShortcut(C)Landroid/view/MenuItem;",
        &[DexValue::Int('S' as i32)],
    );
    assert_eq!(
        on(&program, &item, "getAlphabeticShortcut()C", &[]),
        Some(DexExecutionResult::Int('s' as i32))
    );
    let always_and_if_room = [DexValue::Int(3)];
    assert_eq!(
        thrown_class(on(
            &program,
            &item,
            "setShowAsAction(I)V",
            &always_and_if_room
        )),
        "Ljava/lang/IllegalArgumentException;"
    );
    let missing_title = [DexValue::Int(0x7f05_0001)];
    assert_eq!(
        thrown_class(on(
            &program,
            &menu,
            "add(I)Landroid/view/MenuItem;",
            &missing_title
        )),
        "Landroid/content/res/Resources$NotFoundException;"
    );
}

fn menu_start(name: &str, attributes: &[(&str, binary_xml::XmlValue)]) -> XmlEvent {
    XmlEvent::Start(binary_xml::XmlStartElement {
        name: name.to_owned(),
        namespace: None,
        attributes: attributes
            .iter()
            .map(|(name, value)| binary_xml::XmlAttribute {
                name: (*name).to_owned(),
                namespace: None,
                value: value.clone(),
            })
            .collect(),
    })
}

fn menu_end(name: &str) -> XmlEvent {
    XmlEvent::End(binary_xml::XmlEndElement {
        name: name.to_owned(),
        namespace: None,
    })
}

// cite: frameworks-base MenuInflater.java#parseMenu, readGroup, readItem, setItem, addSubMenuItem
// cite: frameworks-base MenuBuilder.java#setExclusiveItemChecked
#[test]
fn menu_inflater_applies_groups_and_nests_sub_menus() {
    use binary_xml::XmlValue::{Boolean, Integer, Reference, String as Text};

    let program = DexProgram::new(Vec::new());
    let menu = new_menu(&program);
    let item = |id, title: &str| {
        menu_start(
            "item",
            &[("id", Reference(id)), ("title", Text(title.to_owned()))],
        )
    };
    let events = vec![
        menu_start("menu", &[]),
        menu_start(
            "group",
            &[("id", Reference(20)), ("checkableBehavior", Integer(2))],
        ),
        menu_start("item", &[("id", Reference(1)), ("checked", Boolean(true))]),
        menu_end("item"),
        item(2, "Dark"),
        menu_end("item"),
        menu_end("group"),
        menu_start(
            "item",
            &[("id", Reference(3)), ("orderInCategory", Integer(1))],
        ),
        menu_start("menu", &[]),
        item(4, "Inner"),
        menu_end("item"),
        menu_end("menu"),
        menu_end("item"),
        menu_start("item", &[("id", Reference(5)), ("visible", Boolean(false))]),
        menu_end("item"),
        menu_end("menu"),
    ];
    program.fw().add_parsed_menu(events, &menu).unwrap();

    assert_eq!(item_ids(&program, &menu), [1, 2, 5, 3]);
    let items = program.fw().menu_items(&menu);
    let marks = || {
        program
            .fw()
            .options_menu_snapshot(&menu)
            .iter()
            .map(|item| (item.item_id, item.check_mark.map(|mark| mark.checked)))
            .collect::<Vec<_>>()
    };
    assert_eq!(marks(), [(1, Some(true)), (2, Some(false)), (3, None)]);

    on(
        &program,
        &items[1],
        "setChecked(Z)Landroid/view/MenuItem;",
        &[DexValue::Int(1)],
    );
    assert_eq!(marks(), [(1, Some(false)), (2, Some(true)), (3, None)]);
    let sub_menu = program.fw().menu_item_value(&items[3], "mSubMenu");
    assert_eq!(item_ids(&program, &sub_menu), [4]);
}

// cite: frameworks-base PhoneWindow.java#onKeyUpPanel, openPanel, closePanel
#[test]
fn menu_key_opens_the_options_panel_and_a_second_press_closes_it() {
    let program = DexProgram::new(Vec::new());
    let menu = program.allocate_object("Landroid/view/Menu;".to_owned());
    add_item(&program, &menu, [0, 1, 0], "End Game");
    let is_open = || {
        let app = program.runtime.framework.app.borrow();
        app.action_bar_overflow_open
    };

    assert!(!program.fw().toggle_options_panel(0).unwrap());
    assert!(!is_open());

    super::android_view_core::push_test_activity(&program);
    program.runtime.framework.app.borrow_mut().options_menu = Some(menu);
    assert!(program.fw().toggle_options_panel(0).unwrap());
    assert!(is_open());
    assert!(program.fw().toggle_options_panel(0).unwrap());
    assert!(!is_open());
}

// cite: frameworks-base Preference.java#performClick
// cite: frameworks-base TwoStatePreference.java#onClick
#[test]
fn clicked_check_box_preference_saves_its_new_state_and_tells_its_listener() {
    let listener = TestClass {
        descriptor: "Ltest/Listener;",
        superclass: "Ljava/lang/Object;",
        static_fields: &[("clicks", "I")],
        methods: vec![TestMethod {
            name: "onPreferenceClick",
            return_type: "Z",
            parameters: &["Landroid/preference/Preference;"],
            constructor: false,
            registers: 3,
            code: vec![
                Op::Sget(0, "clicks"),
                Op::AddLit8(0, 0, 1),
                Op::Sput(0, "clicks"),
                Op::Return(0),
            ],
        }],
    };
    let listener = crate::dex::parse_dex_file("listener.dex", build_dex(&listener)).unwrap();
    let mut program = DexProgram::new(vec![listener]);
    program.package_name = Some("com.example.settings".to_owned());
    program
        .runtime
        .framework
        .app
        .borrow_mut()
        .inflated_preferences
        .push(crate::framework::state::InflatedPreference {
            key: Some("showFPS".to_owned()),
            title: "Show FPS".to_owned(),
            summary: None,
            icon_resource_id: None,
            class_descriptor: "Landroid/preference/CheckBoxPreference;".to_owned(),
            kind: DexPreferenceKind::Switch { checked: false },
            depth: 0,
            object: None,
        });
    let preference = program
        .fw()
        .preference_find(&test_invocation(vec![
            DexValue::Null,
            DexValue::String("showFPS".into()),
        ]))
        .unwrap();
    on(
        &program,
        &preference,
        "setOnPreferenceClickListener(Landroid/preference/Preference$OnPreferenceClickListener;)V",
        &[program.allocate_object("Ltest/Listener;".to_owned())],
    );

    program
        .fw()
        .perform_preference_click("inflated-preference/0")
        .unwrap();

    let store = program.fw().default_shared_preferences_reference().unwrap();
    assert_eq!(
        on(
            &program,
            &store,
            "getBoolean(Ljava/lang/String;Z)Z",
            &[DexValue::String("showFPS".into()), DexValue::Int(0)],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .fw()
            .read_default_shared_preference_string("showFPS")
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        on(&program, &preference, "isChecked()Z", &[]),
        Some(DexExecutionResult::Int(1))
    );
    let clicks = DexFieldId {
        class_descriptor: "Ltest/Listener;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "clicks".to_owned(),
    };
    assert_eq!(
        program.fw().read_static_field(&clicks),
        Some(DexValue::Int(1))
    );
    let app = program.runtime.framework.app.borrow();
    assert_eq!(
        app.inflated_preferences[0].kind,
        DexPreferenceKind::Switch { checked: true }
    );
}

fn answering_listener(descriptor: &'static str, handled: i32) -> crate::dex::DexFile {
    let listener = TestClass {
        descriptor,
        superclass: "Ljava/lang/Object;",
        static_fields: &[],
        methods: vec![TestMethod {
            name: "onMenuItemClick",
            return_type: "Z",
            parameters: &["Landroid/view/MenuItem;"],
            constructor: false,
            registers: 3,
            code: vec![Op::Const4(0, handled as i8), Op::Return(0)],
        }],
    };
    crate::dex::parse_dex_file(descriptor, build_dex(&listener)).expect("listener dex")
}

// cite: frameworks-base MenuBuilder.java#performItemAction
// cite: frameworks-base MenuItemImpl.java#invoke
// cite: frameworks-base PopupMenu.java#onMenuItemSelected
#[test]
fn menu_click_asks_the_item_listener_then_the_popup_then_opens_the_sub_menu() {
    let program = DexProgram::new(vec![
        answering_listener("Ltest/Handles;", 1),
        answering_listener("Ltest/Declines;", 0),
    ]);
    let handles = program.allocate_object("Ltest/Handles;".to_owned());
    let declines = program.allocate_object("Ltest/Declines;".to_owned());
    let popup = construct(
        &program,
        "Landroid/widget/PopupMenu;",
        &["Landroid/content/Context;", "Landroid/view/View;"],
        &[DexValue::Null, view_reference(2131034112)],
    );
    let menu = returned(on(&program, &popup, "getMenu()Landroid/view/Menu;", &[]));
    let item = add_item(&program, &menu, [0, 1, 0], "Item");
    let click = |item: &DexValue| program.fw().perform_menu_item(item, None, 0).unwrap();
    let listen = |item: &DexValue, listener: &DexValue| {
        on(
            &program,
            item,
            "setOnMenuItemClickListener(Landroid/view/MenuItem$OnMenuItemClickListener;)Landroid/view/MenuItem;",
            std::slice::from_ref(listener),
        );
    };

    listen(&item, &declines);
    assert_eq!(click(&item), 0);
    listen(&item, &handles);
    assert_eq!(click(&item), 1);
    listen(&item, &declines);
    on(
        &program,
        &popup,
        "setOnMenuItemClickListener(Landroid/widget/PopupMenu$OnMenuItemClickListener;)V",
        std::slice::from_ref(&handles),
    );
    assert_eq!(click(&item), 1);
    on(
        &program,
        &item,
        "setEnabled(Z)Landroid/view/MenuItem;",
        &[DexValue::Int(0)],
    );
    assert_eq!(click(&item), 0);

    let sub_menu = returned(on(
        &program,
        &menu,
        "addSubMenu(IIILjava/lang/CharSequence;)Landroid/view/SubMenu;",
        &[
            DexValue::Int(0),
            DexValue::Int(2),
            DexValue::Int(0),
            string_value("More"),
        ],
    ));
    add_item(&program, &sub_menu, [0, 3, 0], "Inner");
    let parent = program.fw().menu_items(&menu)[1].clone();
    assert_eq!(click(&parent), 1);
    let shown = program.fw().activity_overlays();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].items[0].text, "Inner");
}
