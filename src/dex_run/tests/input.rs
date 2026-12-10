use super::super::*;

fn read_int(program: &DexProgram, view: &DexValue, field: DexFieldId) -> Option<i32> {
    match program.read_stored_instance_field(view, &field) {
        Some(DexValue::Int(value)) => Some(value),
        _ => None,
    }
}

#[test]
fn focus_is_single_and_clears_the_previous_views_caret() {
    let program = DexProgram::new(Vec::new());
    let first = view_reference(101);
    let second = view_reference(102);
    program.fw().write_view_text(101, "a").unwrap();
    program.fw().write_view_text(102, "b").unwrap();

    assert!(program.fw().set_focused_view(Some(first.clone())));
    assert_eq!(read_int(&program, &first, view_focused_field()), Some(1));
    assert_eq!(
        read_int(&program, &first, text_view_cursor_visible_field()),
        Some(1)
    );

    assert!(program.fw().set_focused_view(Some(second.clone())));
    assert_eq!(read_int(&program, &first, view_focused_field()), Some(0));
    assert_eq!(
        read_int(&program, &first, text_view_cursor_visible_field()),
        Some(0)
    );
    assert_eq!(read_int(&program, &second, view_focused_field()), Some(1));

    assert!(!program.fw().set_focused_view(Some(second)));
}

#[test]
fn typing_inserts_deletes_and_moves_the_caret() {
    let program = DexProgram::new(Vec::new());
    let view = view_reference(200);
    program.fw().write_view_text(200, "ab").unwrap();
    program.fw().set_focused_view(Some(view));

    assert_eq!(
        program
            .fw()
            .handle_key_input("X", InputKey::Text, 0)
            .unwrap(),
        1
    );
    assert_eq!(program.fw().view_text(200).unwrap(), Some("abX".to_owned()));

    assert_eq!(
        program
            .fw()
            .handle_key_input("", InputKey::DeleteBackward, 0)
            .unwrap(),
        1
    );
    assert_eq!(program.fw().view_text(200).unwrap(), Some("ab".to_owned()));

    assert_eq!(
        program
            .fw()
            .handle_key_input("", InputKey::Left, 0)
            .unwrap(),
        1
    );
    assert_eq!(
        program
            .fw()
            .handle_key_input("Z", InputKey::Text, 0)
            .unwrap(),
        1
    );
    assert_eq!(program.fw().view_text(200).unwrap(), Some("aZb".to_owned()));
}

#[test]
fn key_input_without_focus_is_ignored() {
    let program = DexProgram::new(Vec::new());
    assert_eq!(
        program
            .fw()
            .handle_key_input("X", InputKey::Text, 0)
            .unwrap(),
        0
    );
}

#[test]
fn enter_on_a_single_line_field_is_consumed_without_inserting_a_newline() {
    let program = DexProgram::new(Vec::new());
    let view = view_reference(400);
    program.fw().write_view_text(400, "12").unwrap();
    program.fw().set_focused_view(Some(view));

    assert_eq!(
        program
            .fw()
            .handle_key_input("\r", InputKey::Enter, 0)
            .unwrap(),
        1
    );
    assert_eq!(program.fw().view_text(400).unwrap(), Some("12".to_owned()));
}

#[test]
fn caret_renders_only_for_the_focused_view() {
    let program = DexProgram::new(Vec::new());
    program.fw().write_view_text(301, "ab").unwrap();
    program.fw().write_view_text(302, "cd").unwrap();
    program
        .fw()
        .write_text_view_selection(&view_reference(301), 1, 1);
    program.fw().set_focused_view(Some(view_reference(302)));

    let cursor_ids: Vec<i32> = program
        .fw()
        .view_snapshot()
        .view_text_cursors
        .iter()
        .map(|cursor| cursor.view_id)
        .collect();
    assert_eq!(cursor_ids, vec![302]);
}

fn register_test_window(program: &DexProgram, key: &str, kind: WindowKind, window_type: i32) {
    let mut params = crate::framework::state::WindowLayoutParams::default();
    params.window_type = window_type;
    program
        .fw()
        .framework()
        .window
        .borrow_mut()
        .add_or_update_window(crate::window_manager::WindowRegistration {
            key: key.to_owned(),
            token_key: key.to_owned(),
            parent_token_key: (key != "act").then(|| "act".to_owned()),
            owner_activity_key: Some("act".to_owned()),
            kind,
            layout_params: params,
            measured_size: None,
            root_view: None,
            root_view_key: Some(key.to_owned()),
            root_class_descriptor: None,
            dialog_obj: None,
            popup_obj: None,
            popup_anchor: None,
            toast_content: None,
            cancel_on_touch_outside: false,
            cancelable: true,
        });
}

// cite: androidx MenuBuilder.java#performItemAction, close
// cite: frameworks-base PopupWindow.java#dismiss
#[test]
fn chosen_menu_item_removes_its_popup_window_even_after_a_new_activity_aosp_menu_builder() {
    let program = DexProgram::new(Vec::new());
    register_test_window(
        &program,
        "act",
        WindowKind::Activity,
        crate::window_manager::TYPE_BASE_APPLICATION,
    );
    register_test_window(
        &program,
        "popup",
        WindowKind::Popup,
        crate::window_manager::TYPE_APPLICATION_PANEL,
    );
    program
        .fw()
        .framework()
        .app
        .borrow_mut()
        .active_menu_overlays
        .push(crate::framework::state::RuntimeMenuOverlay {
            popup_key: "popup".to_owned(),
            anchor_view_id: None,
            list_view: DexValue::Reference(std::rc::Rc::from("Landroid/widget/ListView;:menu")),
            items: vec![crate::framework::state::RuntimeMenuOverlayItem {
                item_id: 7,
                title: "Settings".to_owned(),
                enabled: true,
                position: 0,
                on_click: None,
            }],
            menu_item_click_listener: None,
        });
    let popup_key = program
        .fw()
        .menu_overlay_popup_key_containing_item(7)
        .expect("overlay popup key");
    program
        .fw()
        .framework()
        .app
        .borrow_mut()
        .active_menu_overlays
        .clear();

    program.fw().dismiss_menu_overlay_with_popup_key(&popup_key);

    let window = program.fw().framework().window.borrow();
    let top = window.top_focusable_window().expect("activity window");
    assert_eq!(top.kind, WindowKind::Activity);
}

// cite: frameworks-base ViewRootImpl.java#processPointerEvent
// cite: frameworks-base View.java#onTouchEvent, requestFocus
#[test]
fn tapped_dialog_field_takes_focus_as_the_dialogs_own_view_aosp_view_root_impl() {
    let program = DexProgram::new(Vec::new());
    let layout_id = 2130968577;
    let view_id = 2130903055;
    let root = layout_reference(layout_id);
    let field = layout_child_reference(layout_id, view_id, "Landroid/widget/EditText;");
    program
        .fw()
        .framework()
        .app
        .borrow_mut()
        .active_dialog_overlays
        .push(crate::framework::state::RuntimeDialogOverlay {
            dialog_key: "dialog".to_owned(),
            title: None,
            content_layouts: vec![layout_id],
            items: Vec::new(),
            buttons: Vec::new(),
            input_value: None,
        });
    program
        .fw()
        .framework()
        .view
        .borrow_mut()
        .inflated_view_children
        .insert((map_identity_key(&root), view_id), field.clone());

    assert_eq!(program.fw().focus_view_by_id(view_id).unwrap(), 1);

    let focused = program.fw().focused_view().expect("focused view");
    assert_eq!(map_identity_key(&focused), map_identity_key(&field));
}

// cite: frameworks-base ViewRootImpl.java#ViewPostImeInputStage, processKeyEvent
#[test]
fn typed_text_goes_to_the_dialog_window_not_the_activity_behind_it_aosp_view_root_impl() {
    let program = DexProgram::new(Vec::new());
    program.fw().write_view_text(501, "").unwrap();
    program.fw().write_view_text(502, "").unwrap();
    register_test_window(
        &program,
        "act",
        WindowKind::Activity,
        crate::window_manager::TYPE_BASE_APPLICATION,
    );
    program.fw().set_focused_view(Some(view_reference(501)));

    register_test_window(
        &program,
        "dlg",
        WindowKind::Dialog,
        crate::window_manager::TYPE_APPLICATION_ATTACHED_DIALOG,
    );
    assert_eq!(
        program
            .fw()
            .handle_key_input("x", InputKey::Text, 0)
            .unwrap(),
        0
    );
    assert_eq!(program.fw().view_text(501).unwrap(), Some(String::new()));

    program.fw().set_focused_view(Some(view_reference(502)));
    assert_eq!(
        program
            .fw()
            .handle_key_input("x", InputKey::Text, 0)
            .unwrap(),
        1
    );
    assert_eq!(program.fw().view_text(502).unwrap(), Some("x".to_owned()));
    assert_eq!(program.fw().view_text(501).unwrap(), Some(String::new()));

    program
        .fw()
        .framework()
        .window
        .borrow_mut()
        .remove_window("dlg");
    assert_eq!(
        program
            .fw()
            .handle_key_input("y", InputKey::Text, 0)
            .unwrap(),
        1
    );
    assert_eq!(program.fw().view_text(501).unwrap(), Some("y".to_owned()));
}

// cite: androidx PreferenceGroupAdapter.java#PreferenceGroupAdapter, mPreferenceGroup
#[test]
fn minified_adapter_holding_a_preference_group_is_a_preference_adapter_aosp_preference_group_adapter(
) {
    let program = DexProgram::new(Vec::new());
    let group = program.allocate_object("Landroidx/preference/PreferenceGroup;".to_owned());
    let preference_adapter = program.allocate_object("La/b/c;".to_owned());
    let other_adapter = program.allocate_object("La/b/d;".to_owned());
    program.fw().write_stored_instance_field(
        &preference_adapter,
        &DexFieldId {
            class_descriptor: "La/b/c;".to_owned(),
            type_descriptor: "Landroidx/preference/PreferenceGroup;".to_owned(),
            name: "e".to_owned(),
        },
        group,
    );
    program.fw().write_stored_instance_field(
        &other_adapter,
        &DexFieldId {
            class_descriptor: "La/b/d;".to_owned(),
            type_descriptor: "Ljava/util/List;".to_owned(),
            name: "e".to_owned(),
        },
        DexValue::Null,
    );

    assert!(program
        .fw()
        .adapter_adapts_preference_group(&preference_adapter));
    assert!(!program.fw().adapter_adapts_preference_group(&other_adapter));
}

// cite: frameworks-base View.java#onTouchEvent, requestFocus
#[test]
fn tapping_an_edit_text_gives_it_focus_aosp_view_on_touch_event() {
    let program = DexProgram::new(Vec::new());
    let edit_text = program.allocate_object("Landroid/widget/EditText;".to_owned());
    let up = program
        .fw()
        .allocate_motion_event_with_times(1, 4.0, 4.0, 0, 0)
        .unwrap();

    crate::input_dispatcher::builtin_view_on_touch_event(program.fw(), &edit_text, &up, 0).unwrap();

    let focused = program.fw().focused_view().expect("focused view");
    assert_eq!(map_identity_key(&focused), map_identity_key(&edit_text));
    assert_eq!(
        read_int(&program, &edit_text, view_focused_field()),
        Some(1)
    );
}
