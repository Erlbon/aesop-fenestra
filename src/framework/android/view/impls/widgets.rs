use crate::framework::prelude::*;
use crate::window_manager;

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base WindowManager.java#LayoutParams
    pub(crate) fn init_window_manager_layout_params(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        let receiver = invocation.arguments.first()?;
        if !dex_value_is_object_like(receiver) {
            return None;
        }

        let mut params = WindowLayoutParams::default();
        let arg_int = |idx: usize| -> Option<i32> {
            match invocation.arguments.get(idx) {
                Some(DexValue::Int(v)) => Some(*v),
                _ => None,
            }
        };
        match invocation.arguments.len() {
            1 => {}
            2 => {
                params.window_type = arg_int(1)?;
            }
            3 => {
                params.window_type = arg_int(1)?;
                params.flags = arg_int(2)?;
            }
            4 => {
                params.window_type = arg_int(1)?;
                params.flags = arg_int(2)?;
                params.format = arg_int(3)?;
            }
            6 => {
                params.width = arg_int(1)?;
                params.height = arg_int(2)?;
                params.window_type = arg_int(3)?;
                params.flags = arg_int(4)?;
                params.format = arg_int(5)?;
            }
            8 => {
                params.width = arg_int(1)?;
                params.height = arg_int(2)?;
                params.x = arg_int(3)?;
                params.y = arg_int(4)?;
                params.window_type = arg_int(5)?;
                params.flags = arg_int(6)?;
                params.format = arg_int(7)?;
            }
            _ => return None,
        }

        window_manager::write_layout_params_to_vm(self, receiver, &params).then_some(())
    }

    pub(crate) fn window_manager_layout_params_set_title(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let title = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::String(std::rc::Rc::from(String::new())),
            DexValue::String(_) | DexValue::Object(_) | DexValue::Reference(_) => {
                invocation.arguments[1].clone()
            }
            DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => {
                return None
            }
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &window_manager_layout_params_title_field(),
            title,
        )
        .then_some(())
    }

    pub(crate) fn window_manager_layout_params_title(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &window_manager_layout_params_title_field(),
            )
            .unwrap_or(DexValue::String(std::rc::Rc::from(String::new()))),
        )
    }

    pub(crate) fn read_window_color(
        &self,
        invocation: &DexInvocation,
        field: &DexFieldId,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = self
            .read_stored_instance_field(&invocation.arguments[0], field)
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(color) = value else {
            return None;
        };

        Some(color)
    }

    pub(crate) fn write_window_color(
        &self,
        invocation: &DexInvocation,
        field: &DexFieldId,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(color) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(&invocation.arguments[0], field, DexValue::Int(color))
            .then_some(())
    }

    pub(crate) fn read_window_callback(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &window_callback_field())
                .unwrap_or(DexValue::Reference(std::rc::Rc::from(
                    "Landroid/view/Window$Callback;.bootstrap",
                ))),
        )
    }

    pub(crate) fn write_window_callback(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(&invocation.arguments[0], &window_callback_field(), value)
            .then_some(())
    }

    pub(crate) fn read_window_boolean(
        &self,
        invocation: &DexInvocation,
        field: &DexFieldId,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = self
            .read_stored_instance_field(&invocation.arguments[0], field)
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(boolean_value) = value else {
            return None;
        };

        Some(i32::from(boolean_value != 0))
    }

    pub(crate) fn write_window_boolean(
        &self,
        invocation: &DexInvocation,
        field: &DexFieldId,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            field,
            DexValue::Int(i32::from(value != 0)),
        )
        .then_some(())
    }

    pub(crate) fn window_insets_controller(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/view/WindowInsetsController;:window:{}",
            map_identity_key(&invocation.arguments[0])
        ))))
    }

    pub(crate) fn read_window_insets_controller_system_bars_appearance(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &window_insets_controller_system_bars_appearance_field(),
            )
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(appearance) = value else {
            return None;
        };

        Some(appearance)
    }

    pub(crate) fn write_window_insets_controller_system_bars_appearance(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(appearance) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(mask) = invocation.arguments[2] else {
            return None;
        };

        let current = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &window_insets_controller_system_bars_appearance_field(),
            )
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(current) = current else {
            return None;
        };
        let next = (current & !mask) | (appearance & mask);

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &window_insets_controller_system_bars_appearance_field(),
            DexValue::Int(next),
        )
        .then_some(())
    }

    pub(crate) fn read_popup_window_background(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &popup_window_background_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_popup_window_background(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_background_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn write_popup_window_overlap_anchor(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        // cite: frameworks-base PopupWindow.java#setOverlapAnchor
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_overlap_anchor_field(),
            DexValue::Int(i32::from(value != 0)),
        )
        .then_some(())
    }

    pub(crate) fn popup_window_max_available_height(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if !(2..=4).contains(&invocation.arguments.len())
            || !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }
        let y_offset = match invocation.arguments.get(2) {
            Some(DexValue::Int(value)) => *value,
            Some(_) => return None,
            None => 0,
        };
        let ignore_bottom_decorations = match invocation.arguments.get(3) {
            Some(DexValue::Int(value)) => *value != 0,
            Some(_) => return None,
            None => false,
        };
        let background = self
            .read_stored_instance_field(&invocation.arguments[0], &popup_window_background_field())
            .unwrap_or(DexValue::Null);
        let background_vertical_padding =
            if background == DexValue::Null || background == DexValue::Int(0) {
                0
            } else {
                // cite: frameworks-base PopupWindow.java#getMaxAvailableHeight
                // cite: frameworks-base Drawable.java#getPadding
                let padding = self.drawable_padding(&background)?;
                padding.top.wrapping_add(padding.bottom)
            };

        // cite: frameworks-base PopupWindow.java#getMaxAvailableHeight
        let display_size = self.display_size();
        let visible_height = self
            .framework()
            .view
            .borrow()
            .window_visible_frame
            .map(|(_, height)| height.max(0))
            .unwrap_or(display_size.height_i32());
        let bottom_edge = if ignore_bottom_decorations {
            display_size.height_i32()
        } else {
            visible_height
        };
        let (_, anchor_y) = self.view_location_on_screen(&invocation.arguments[1])?;
        let anchor_height = self
            .read_view_bound(&invocation.arguments[1], "bottom")
            .wrapping_sub(self.read_view_bound(&invocation.arguments[1], "top"));
        let overlap_anchor = matches!(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &popup_window_overlap_anchor_field(),
            ),
            Some(DexValue::Int(value)) if value != 0
        );
        let distance_to_bottom = if overlap_anchor {
            bottom_edge.wrapping_sub(anchor_y).wrapping_sub(y_offset)
        } else {
            bottom_edge
                .wrapping_sub(anchor_y.wrapping_add(anchor_height))
                .wrapping_sub(y_offset)
        };
        let distance_to_top = anchor_y.wrapping_add(y_offset);

        Some(
            distance_to_bottom
                .max(distance_to_top)
                .wrapping_sub(background_vertical_padding),
        )
    }

    pub(crate) fn read_popup_window_input_method_mode(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &popup_window_input_method_mode_field(),
            )
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(value) = value else {
            return None;
        };

        Some(value)
    }

    pub(crate) fn write_popup_window_input_method_mode(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_input_method_mode_field(),
            DexValue::Int(value),
        )
        .then_some(())
    }

    pub(crate) fn read_popup_window_window_layout_type(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &popup_window_window_layout_type_field(),
            )
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(value) = value else {
            return None;
        };

        Some(value)
    }

    pub(crate) fn write_popup_window_window_layout_type(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_window_layout_type_field(),
            DexValue::Int(value),
        )
        .then_some(())
    }

    pub(crate) fn write_popup_window_is_clipped_to_screen(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_is_clipped_to_screen_field(),
            DexValue::Int(if value == 0 { 0 } else { 1 }),
        )
        .then_some(())
    }

    pub(crate) fn read_popup_window_epicenter_bounds(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &popup_window_epicenter_bounds_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_popup_window_epicenter_bounds(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let bounds = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_epicenter_bounds_field(),
            bounds,
        )
        .then_some(())
    }

    pub(crate) fn read_popup_window_content_view(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &popup_window_content_view_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_popup_window_content_view(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let content_view = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_content_view_field(),
            content_view,
        )
        .then_some(())
    }

    pub(crate) fn inflate_popup_menu(&self, invocation: &DexInvocation) -> Option<()> {
        let popup = invocation.arguments.first()?;
        let DexValue::Int(resource_id) = invocation.arguments.get(1)? else {
            return None;
        };
        let runtime_menu = self.parse_menu_resource(*resource_id).ok()?;
        let menu_ref = popup_menu_menu_reference(&map_identity_key(popup));
        self.framework()
            .app
            .borrow_mut()
            .menus
            .insert(map_identity_key(&menu_ref), runtime_menu);
        Some(())
    }

    pub(crate) fn show_popup_menu(&self, invocation: &DexInvocation) -> Option<()> {
        let popup = invocation.arguments.first()?;
        let popup_key = map_identity_key(popup);
        let menu_ref = popup_menu_menu_reference(&popup_key);
        let menu = self
            .framework()
            .app
            .borrow()
            .menus
            .get(&map_identity_key(&menu_ref))?
            .clone();
        let items = menu
            .items
            .iter()
            .filter(|item| item.visible)
            .enumerate()
            .map(|(position, item)| RuntimeMenuOverlayItem {
                item_id: item.item_id,
                title: item.title.clone(),
                enabled: item.enabled,
                position: position as i32,
                on_click: item.on_click.clone(),
            })
            .collect();
        let anchor_view_id = self
            .read_stored_instance_field(popup, &popup_menu_anchor_field())
            .and_then(|anchor| self.view_id_from_value(&anchor));
        let menu_item_click_listener =
            self.read_stored_instance_field(popup, &popup_menu_click_listener_field());

        let overlay = RuntimeMenuOverlay {
            popup_key: popup_key.clone(),
            anchor_view_id,
            list_view: popup.clone(),
            items,
            menu_item_click_listener,
        };
        let mut params = WindowLayoutParams::default();
        params.window_type = window_manager::TYPE_APPLICATION_PANEL;
        params.flags = window_manager::FLAG_WATCH_OUTSIDE_TOUCH;
        params.width = window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
        params.height = window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
        let owner_activity_key = self
            .active_activity_receiver()
            .map(|receiver| map_identity_key(&receiver));
        let display_size = self.display_size();
        {
            let mut window_state = self.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            window_state.add_or_update_window(window_manager::WindowRegistration {
                key: popup_key.clone(),
                token_key: popup_key.clone(),
                parent_token_key: owner_activity_key.clone(),
                owner_activity_key,
                kind: WindowKind::Popup,
                layout_params: params,
                measured_size: None,
                root_view: Some(popup.clone()),
                root_view_key: Some(popup_key.clone()),
                root_class_descriptor: value_class_descriptor(popup).map(str::to_owned),
                dialog_obj: None,
                popup_obj: Some(popup.clone()),
                popup_anchor: Some(WindowPopupAnchor {
                    anchor_view_id,
                    x_offset: 0,
                    y_offset: 0,
                    gravity: window_manager::GRAVITY_TOP | window_manager::GRAVITY_START,
                    is_dropdown: true,
                    overlap_anchor: false,
                }),
                toast_content: None,
                cancel_on_touch_outside: true,
                cancelable: true,
            });
        }
        let mut runtime = self.framework().app.borrow_mut();
        runtime
            .active_menu_overlays
            .retain(|active| active.popup_key != popup_key);
        runtime.active_menu_overlays.push(overlay);
        Some(())
    }

    pub(crate) fn dismiss_popup_menu(&self, invocation: &DexInvocation) -> Option<()> {
        let popup_key = map_identity_key(invocation.arguments.first()?);
        self.framework()
            .window
            .borrow_mut()
            .remove_window(&popup_key);
        self.framework()
            .app
            .borrow_mut()
            .active_menu_overlays
            .retain(|active| active.popup_key != popup_key);
        Some(())
    }

    // cite: frameworks-base PopupWindow.java#dismiss
    pub(crate) fn dismiss_top_menu_overlay(&self) -> bool {
        let overlay = self.framework().app.borrow_mut().active_menu_overlays.pop();
        let Some(overlay) = overlay else {
            return false;
        };
        self.framework()
            .window
            .borrow_mut()
            .remove_window(&overlay.popup_key);
        let signature = self.field_signature(&popup_window_showing_field());
        self.set_raw_field(&overlay.popup_key, &signature, DexValue::Int(0));
        true
    }

    pub(crate) fn menu_overlay_popup_key_containing_item(&self, item_id: i32) -> Option<String> {
        self.framework()
            .app
            .borrow()
            .active_menu_overlays
            .iter()
            .rev()
            .find(|overlay| overlay.items.iter().any(|item| item.item_id == item_id))
            .map(|overlay| overlay.popup_key.clone())
    }

    // cite: frameworks-base PopupWindow.java#dismiss
    pub(crate) fn dismiss_menu_overlay_with_popup_key(&self, popup_key: &str) {
        self.framework()
            .app
            .borrow_mut()
            .active_menu_overlays
            .retain(|overlay| overlay.popup_key != popup_key);
        self.framework()
            .window
            .borrow_mut()
            .remove_window(popup_key);
        let signature = self.field_signature(&popup_window_showing_field());
        self.set_raw_field(popup_key, &signature, DexValue::Int(0));
    }

    // cite: frameworks-base PopupWindow.java#dismiss
    pub(crate) fn dismiss_menu_overlay_containing_item(&self, item_id: i32) -> bool {
        let signature = self.field_signature(&popup_window_showing_field());
        let overlay = {
            let mut app = self.framework().app.borrow_mut();
            let Some(index) = app
                .active_menu_overlays
                .iter()
                .rposition(|overlay| overlay.items.iter().any(|item| item.item_id == item_id))
            else {
                return false;
            };
            app.active_menu_overlays.remove(index)
        };
        self.framework()
            .window
            .borrow_mut()
            .remove_window(&overlay.popup_key);
        self.set_raw_field(&overlay.popup_key, &signature, DexValue::Int(0));
        true
    }

    // cite: frameworks-base PopupWindow.java#computeFlags, createPopupLayoutParams
    fn popup_window_layout_params(&self, popup: &DexValue) -> WindowLayoutParams {
        let read_bool = |name: &str, default: bool| -> bool {
            let field = DexFieldId {
                class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
                type_descriptor: "Z".to_owned(),
                name: name.to_owned(),
            };
            match self.read_stored_instance_field(popup, &field) {
                Some(DexValue::Int(v)) => v != 0,
                _ => default,
            }
        };
        let read_int = |name: &str, default: i32| -> i32 {
            let field = DexFieldId {
                class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
                type_descriptor: "I".to_owned(),
                name: name.to_owned(),
            };
            match self.read_stored_instance_field(popup, &field) {
                Some(DexValue::Int(v)) => v,
                _ => default,
            }
        };

        let focusable = read_bool("mFocusable", false);
        let touchable = read_bool("mTouchable", true);
        let outside_touchable = read_bool("mOutsideTouchable", false);
        let clipping_enabled = read_bool("mClippingEnabled", true);
        let clip_to_screen = read_bool("mClipToScreen", false);
        let touch_modal = read_bool("mTouchModal", true);
        let input_method_mode =
            match self.read_stored_instance_field(popup, &popup_window_input_method_mode_field()) {
                Some(DexValue::Int(v)) => v,
                _ => 0,
            };
        let window_type = match self
            .read_stored_instance_field(popup, &popup_window_window_layout_type_field())
        {
            Some(DexValue::Int(v)) if v != 0 => v,
            _ => window_manager::TYPE_APPLICATION_PANEL,
        };

        let mut flags = 0i32;
        if !focusable {
            flags |= window_manager::FLAG_NOT_FOCUSABLE;
            if input_method_mode == 1 {
                flags |= window_manager::FLAG_ALT_FOCUSABLE_IM;
            }
        } else if input_method_mode == 2 {
            flags |= window_manager::FLAG_ALT_FOCUSABLE_IM;
        }
        if !touchable {
            flags |= window_manager::FLAG_NOT_TOUCHABLE;
        }
        if outside_touchable {
            flags |= window_manager::FLAG_WATCH_OUTSIDE_TOUCH;
        }
        if !clipping_enabled || clip_to_screen {
            flags |= window_manager::FLAG_LAYOUT_NO_LIMITS;
        }
        if !touch_modal {
            flags |= window_manager::FLAG_NOT_TOUCH_MODAL;
        }

        let mut params = WindowLayoutParams::default();
        params.window_type = window_type;
        params.flags = flags;
        params.width = read_int("mWidth", window_manager::LAYOUT_PARAMS_WRAP_CONTENT);
        params.height = read_int("mHeight", window_manager::LAYOUT_PARAMS_WRAP_CONTENT);
        params.soft_input_mode = read_int("mSoftInputMode", 0);
        params.window_animations = read_int("mAnimationStyle", -1);
        params
    }

    // cite: frameworks-base PopupWindow.java#showAsDropDown, showAtLocation
    #[cfg(test)]
    pub(crate) fn show_popup_window(&self, invocation: &DexInvocation) -> Option<()> {
        self.show_popup_window_with_mode(invocation, true)
    }

    // cite: frameworks-base PopupWindow.java#showAsDropDown, showAtLocation
    pub(crate) fn show_popup_window_with_mode(
        &self,
        invocation: &DexInvocation,
        is_dropdown: bool,
    ) -> Option<()> {
        if invocation.arguments.len() < 2 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        if matches!(
            self.read_stored_instance_field(&invocation.arguments[0], &popup_window_showing_field()),
            Some(DexValue::Int(value)) if value != 0
        ) {
            return Some(());
        }

        let content_view = match self.read_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_content_view_field(),
        ) {
            Some(DexValue::Null) | None => return Some(()),
            Some(view) => view,
        };

        let popup = &invocation.arguments[0];
        let popup_key = map_identity_key(popup);
        let anchor_view_id = self.view_id_from_value(&invocation.arguments[1]);
        let (gravity, x_offset, y_offset) = if is_dropdown {
            let x_off = match invocation.arguments.get(2) {
                Some(DexValue::Int(v)) => *v,
                _ => 0,
            };
            let y_off = match invocation.arguments.get(3) {
                Some(DexValue::Int(v)) => *v,
                _ => 0,
            };
            let grav = match invocation.arguments.get(4) {
                Some(DexValue::Int(v)) => *v,
                _ => window_manager::GRAVITY_TOP | window_manager::GRAVITY_START,
            };
            (grav, x_off, y_off)
        } else {
            let grav = match invocation.arguments.get(2) {
                Some(DexValue::Int(v)) => *v,
                _ => window_manager::GRAVITY_NO_GRAVITY,
            };
            let x_off = match invocation.arguments.get(3) {
                Some(DexValue::Int(v)) => *v,
                _ => 0,
            };
            let y_off = match invocation.arguments.get(4) {
                Some(DexValue::Int(v)) => *v,
                _ => 0,
            };
            (grav, x_off, y_off)
        };
        let overlap_anchor = matches!(
            self.read_stored_instance_field(popup, &popup_window_overlap_anchor_field()),
            Some(DexValue::Int(v)) if v != 0
        );
        let mut params = self.popup_window_layout_params(popup);
        params.gravity = gravity;
        params.x = x_offset;
        params.y = y_offset;

        let owner_activity_key = self
            .active_activity_receiver()
            .map(|receiver| map_identity_key(&receiver));
        let display_size = self.display_size();
        let cancel_on_touch_outside = (params.flags & window_manager::FLAG_WATCH_OUTSIDE_TOUCH)
            != 0
            || (params.flags & window_manager::FLAG_NOT_FOCUSABLE) == 0;
        let cancelable = (params.flags & window_manager::FLAG_NOT_FOCUSABLE) == 0;
        let content_key = map_identity_key(&content_view);
        {
            let mut window_state = self.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            window_state.add_or_update_window(window_manager::WindowRegistration {
                key: popup_key.clone(),
                token_key: popup_key.clone(),
                parent_token_key: owner_activity_key.clone(),
                owner_activity_key,
                kind: WindowKind::Popup,
                layout_params: params,
                measured_size: None,
                root_view: Some(content_view.clone()),
                root_view_key: Some(content_key),
                root_class_descriptor: value_class_descriptor(&content_view).map(str::to_owned),
                dialog_obj: None,
                popup_obj: Some(popup.clone()),
                popup_anchor: Some(WindowPopupAnchor {
                    anchor_view_id,
                    x_offset,
                    y_offset,
                    gravity,
                    is_dropdown,
                    overlap_anchor,
                }),
                toast_content: None,
                cancel_on_touch_outside,
                cancelable,
            });
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_showing_field(),
            DexValue::Int(1),
        );
        if let Some(overlay) =
            self.popup_window_overlay_for_content(&content_view, &popup_key, anchor_view_id)
        {
            let mut runtime = self.framework().app.borrow_mut();
            runtime
                .active_menu_overlays
                .retain(|active| active.popup_key != popup_key);
            runtime.active_menu_overlays.push(overlay);
        }
        self.framework()
            .view
            .borrow_mut()
            .request_layout_traversal();

        Some(())
    }

    // cite: frameworks-base PopupWindow.java#update
    pub(crate) fn update_popup_window(&self, invocation: &DexInvocation) -> Option<()> {
        let popup = invocation.arguments.first()?;
        match popup {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        if !matches!(
            self.read_stored_instance_field(popup, &popup_window_showing_field()),
            Some(DexValue::Int(value)) if value != 0
        ) {
            return Some(());
        }

        let popup_key = map_identity_key(popup);
        let content_view =
            match self.read_stored_instance_field(popup, &popup_window_content_view_field()) {
                Some(DexValue::Null) | None => return Some(()),
                Some(view) => view,
            };
        let anchor_view_id = invocation
            .arguments
            .get(1)
            .and_then(|value| self.view_id_from_value(value));
        let mut params = self.popup_window_layout_params(popup);
        match invocation.arguments.len() {
            3 => {
                if let (Some(DexValue::Int(w)), Some(DexValue::Int(h))) =
                    (invocation.arguments.get(1), invocation.arguments.get(2))
                {
                    if *w >= -2 {
                        params.width = *w;
                    }
                    if *h >= -2 {
                        params.height = *h;
                    }
                }
            }
            5 | 6 if anchor_view_id.is_none() => {
                if let (
                    Some(DexValue::Int(x)),
                    Some(DexValue::Int(y)),
                    Some(DexValue::Int(w)),
                    Some(DexValue::Int(h)),
                ) = (
                    invocation.arguments.get(1),
                    invocation.arguments.get(2),
                    invocation.arguments.get(3),
                    invocation.arguments.get(4),
                ) {
                    params.x = *x;
                    params.y = *y;
                    if *w >= -2 {
                        params.width = *w;
                    }
                    if *h >= -2 {
                        params.height = *h;
                    }
                }
            }
            _ => {}
        }
        let display_size = self.display_size();
        {
            let mut window_state = self.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            if let Some(existing) = window_state.window_by_key_mut(&popup_key) {
                if let (Some(anchor), Some(popup_anchor)) =
                    (anchor_view_id, existing.popup_anchor.as_mut())
                {
                    popup_anchor.anchor_view_id = Some(anchor);
                }
            }
            window_state.update_window_layout(&popup_key, params, None);
        }

        let existing_anchor = self
            .framework()
            .app
            .borrow()
            .active_menu_overlays
            .iter()
            .find(|active| active.popup_key == popup_key)
            .and_then(|active| active.anchor_view_id);
        if let Some(overlay) = self.popup_window_overlay_for_content(
            &content_view,
            &popup_key,
            anchor_view_id.or(existing_anchor),
        ) {
            let mut runtime = self.framework().app.borrow_mut();
            runtime
                .active_menu_overlays
                .retain(|active| active.popup_key != popup_key);
            runtime.active_menu_overlays.push(overlay);
        }
        self.framework()
            .view
            .borrow_mut()
            .request_layout_traversal();
        Some(())
    }

    pub(crate) fn dismiss_popup_window(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &popup_window_showing_field(),
            DexValue::Int(0),
        );
        let popup_key = map_identity_key(&invocation.arguments[0]);
        self.framework()
            .window
            .borrow_mut()
            .remove_window(&popup_key);
        self.framework()
            .app
            .borrow_mut()
            .active_menu_overlays
            .retain(|active| active.popup_key != popup_key);
        self.framework()
            .view
            .borrow_mut()
            .request_layout_traversal();

        Some(())
    }

    // cite: frameworks-base PopupWindow.java#dismiss
    pub(crate) fn dismiss_popup_window_with_callback(
        &self,
        popup: &DexValue,
        depth: usize,
    ) -> Result<bool> {
        let invocation = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![popup.clone()],
        };
        let was_showing = self.popup_window_is_showing(&invocation) == Some(1);
        if self.dismiss_popup_window(&invocation).is_none() {
            return Ok(false);
        }
        if was_showing {
            let listener_field = DexFieldId {
                class_descriptor: "Landroid/widget/PopupWindow;".to_owned(),
                type_descriptor: "Landroid/widget/PopupWindow$OnDismissListener;".to_owned(),
                name: "mOnDismissListener".to_owned(),
            };
            if let Some(listener) = self.read_stored_instance_field(popup, &listener_field) {
                if let Some(class_descriptor) = value_class_descriptor(&listener) {
                    let method = DexMethodId {
                        class_descriptor: class_descriptor.to_owned(),
                        name: "onDismiss".to_owned(),
                        proto: crate::dex::DexProto {
                            shorty: "V".to_owned(),
                            return_type: "V".to_owned(),
                            parameters: Vec::new(),
                        },
                    };
                    if let Some(resolved) =
                        self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
                    {
                        let _ =
                            self.execute_method(None, &resolved, Some(&[listener]), depth + 1)?;
                    }
                }
            }
        }
        Ok(true)
    }

    pub(crate) fn popup_window_is_showing(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        match self
            .read_stored_instance_field(&invocation.arguments[0], &popup_window_showing_field())
        {
            Some(DexValue::Int(value)) => Some(i32::from(value != 0)),
            Some(_) | None => Some(0),
        }
    }

    // cite: frameworks-base PopupWindow.java#showAsDropDown, showAtLocation
    pub(crate) fn popup_window_overlay_for_content(
        &self,
        content_view: &DexValue,
        popup_key: &str,
        anchor_view_id: Option<i32>,
    ) -> Option<RuntimeMenuOverlay> {
        let class_descriptor = value_class_descriptor(content_view)?;
        if self.descriptor_matches_type(class_descriptor, "Landroid/widget/AdapterView;") {
            let items = match self
                .read_stored_instance_field(content_view, &adapter_view_adapter_field())
            {
                None | Some(DexValue::Null) => Vec::new(),
                Some(adapter) => self.menu_overlay_items_for_adapter(&adapter)?,
            };

            return Some(RuntimeMenuOverlay {
                popup_key: popup_key.to_owned(),
                anchor_view_id,
                list_view: content_view.clone(),
                items,
                menu_item_click_listener: None,
            });
        }

        let mut items = Vec::new();
        let mut queue = std::collections::VecDeque::new();
        let mut visited = std::collections::HashSet::new();
        queue.push_back(content_view.clone());
        visited.insert(map_identity_key(content_view));
        while let Some(node) = queue.pop_front() {
            let text = self
                .text_view_text_string(&node)
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            if let Some(title) = text {
                let item_id = self.view_id_from_value(&node).unwrap_or(0);
                let position = items.len() as i32;
                items.push(RuntimeMenuOverlayItem {
                    item_id,
                    title,
                    enabled: true,
                    position,
                    on_click: None,
                });
            }
            let children = self
                .framework()
                .view
                .borrow()
                .view_group_children
                .get(&map_identity_key(&node))
                .cloned()
                .unwrap_or_default();
            for child in children {
                let child_key = map_identity_key(&child);
                if visited.insert(child_key) {
                    queue.push_back(child);
                }
            }
        }
        if items.is_empty() {
            return None;
        }
        Some(RuntimeMenuOverlay {
            popup_key: popup_key.to_owned(),
            anchor_view_id,
            list_view: content_view.clone(),
            items,
            menu_item_click_listener: None,
        })
    }

    fn menu_overlay_items_for_adapter(
        &self,
        adapter: &DexValue,
    ) -> Option<Vec<RuntimeMenuOverlayItem>> {
        let menu_key = self.menu_key_for_adapter(adapter)?;
        let menu = self.framework().app.borrow().menus.get(&menu_key)?.clone();
        Some(
            menu.items
                .iter()
                .filter(|item| item.visible)
                .enumerate()
                .map(|(position, item)| RuntimeMenuOverlayItem {
                    item_id: item.item_id,
                    title: item.title.clone(),
                    enabled: item.enabled,
                    position: position as i32,
                    on_click: item.on_click.clone(),
                })
                .collect(),
        )
    }

    pub(crate) fn menu_key_for_adapter(&self, adapter: &DexValue) -> Option<String> {
        let adapter_key = instance_field_owner_key(adapter)?;
        let fields = self.raw_fields_of_owner(&adapter_key)?;
        let app = self.framework().app.borrow();

        for (_field, value) in fields {
            let value_key = map_identity_key(&value);
            if app.menus.contains_key(&value_key) {
                return Some(value_key);
            }
        }

        None
    }

    pub(crate) fn read_abs_list_view_cache_color_hint(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &abs_list_view_cache_color_hint_field(),
            )
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(value) = value else {
            return None;
        };

        Some(value)
    }

    pub(crate) fn write_abs_list_view_cache_color_hint(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &abs_list_view_cache_color_hint_field(),
            DexValue::Int(value),
        )
        .then_some(())
    }

    pub(crate) fn write_abs_list_view_scroll_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let listener = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &abs_list_view_scroll_listener_field(),
            listener,
        )
        .then_some(())
    }

    pub(crate) fn horizontal_scroll_view_full_scroll(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let DexValue::Int(direction) = invocation.arguments[1] else {
            return None;
        };
        let scroll_x = match direction {
            17 => 0,
            66 => i32::MAX,
            _ => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &horizontal_scroll_view_scroll_x_field(),
            DexValue::Int(scroll_x),
        )
        .then_some(1)
    }

    pub(crate) fn read_list_view_divider_height(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let value = self
            .read_stored_instance_field(&invocation.arguments[0], &list_view_divider_height_field())
            .unwrap_or(DexValue::Int(0));
        let DexValue::Int(value) = value else {
            return None;
        };

        Some(value)
    }

    pub(crate) fn write_list_view_divider_height(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &list_view_divider_height_field(),
            DexValue::Int(value),
        )
        .then_some(())
    }

    pub(crate) fn read_list_view_divider(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &list_view_divider_field())
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_list_view_divider(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let divider = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &list_view_divider_field(),
            divider,
        )
        .then_some(())
    }

    pub(crate) fn write_adapter_data_set_observer(
        &self,
        invocation: &DexInvocation,
        method_name: &str,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }
        let observer = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        if method_name == "registerDataSetObserver" {
            return self
                .write_stored_instance_field(
                    &invocation.arguments[0],
                    &adapter_data_set_observer_field(),
                    observer,
                )
                .then_some(());
        }

        let registered = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &adapter_data_set_observer_field(),
            )
            .unwrap_or(DexValue::Null);
        if registered == observer {
            return self
                .write_stored_instance_field(
                    &invocation.arguments[0],
                    &adapter_data_set_observer_field(),
                    DexValue::Null,
                )
                .then_some(());
        }

        Some(())
    }

    pub(crate) fn read_adapter_view_adapter(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &adapter_view_adapter_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_adapter_view_adapter(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let adapter = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &adapter_view_adapter_field(),
            adapter.clone(),
        )
        .then_some(())?;

        let list_key = map_identity_key(&invocation.arguments[0]);
        let updated_items = if matches!(adapter, DexValue::Null) {
            Some(Vec::new())
        } else {
            self.menu_overlay_items_for_adapter(&adapter)
        };
        if let Some(items) = updated_items {
            let mut app = self.framework().app.borrow_mut();
            for overlay in &mut app.active_menu_overlays {
                if map_identity_key(&overlay.list_view) == list_key {
                    overlay.items = items.clone();
                }
            }
        }

        Some(())
    }

    pub(crate) fn read_adapter_view_item_click_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &adapter_view_item_click_listener_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    // cite: frameworks-base ListActivity.java#onContentChanged, mOnClickListener
    pub(crate) fn set_list_activity_item_click_listener(
        &self,
        list_view: &DexValue,
        listener: DexValue,
        activity: &DexValue,
    ) -> bool {
        let field = adapter_view_item_click_listener_field();
        if matches!(
            self.read_stored_instance_field(list_view, &field),
            Some(value) if !matches!(value, DexValue::Null)
        ) {
            return true;
        }
        self.write_stored_instance_field(&listener, &list_activity_field(), activity.clone())
            && self.write_stored_instance_field(list_view, &field, listener)
    }

    pub(crate) fn write_adapter_view_item_click_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let listener = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        if let (Some(view_id), Some(activity)) = (
            self.view_id_from_value(&invocation.arguments[0]),
            self.active_activity_receiver(),
        ) {
            self.framework()
                .view
                .borrow_mut()
                .adapter_item_click_listeners
                .insert((map_identity_key(&activity), view_id), listener.clone());
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &adapter_view_item_click_listener_field(),
            listener,
        )
        .then_some(())
    }

    // cite: frameworks-base AdapterView.java#setOnItemLongClickListener
    pub(crate) fn write_adapter_view_item_long_click_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let listener = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        if let (Some(view_id), Some(activity)) = (
            self.view_id_from_value(&invocation.arguments[0]),
            self.active_activity_receiver(),
        ) {
            self.framework()
                .view
                .borrow_mut()
                .adapter_item_long_click_listeners
                .insert((map_identity_key(&activity), view_id), listener.clone());
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &adapter_view_item_long_click_listener_field(),
            listener,
        )
        .then_some(())
    }

    pub(crate) fn read_adapter_view_item_selected_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &adapter_view_item_selected_listener_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_adapter_view_item_selected_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let listener = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &adapter_view_item_selected_listener_field(),
            listener,
        )
        .then_some(())
    }

    pub(crate) fn read_adapter_view_selected_position(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &adapter_view_selected_position_field(),
            )
            .unwrap_or(DexValue::Int(-1));
        let DexValue::Int(value) = value else {
            return None;
        };

        Some(value)
    }

    pub(crate) fn write_adapter_view_selected_position(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &adapter_view_selected_position_field(),
            DexValue::Int(value),
        )
        .then_some(())
    }

    pub(crate) fn write_image_view_drawable(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &image_view_drawable_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn write_image_view_resource(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(resource_id) = invocation.arguments[1] else {
            return None;
        };
        let value = if resource_id == 0 {
            DexValue::Null
        } else {
            self.drawable_resource_value(resource_id as u32)
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &image_view_drawable_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn write_toolbar_navigation_icon(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Int(resource_id) => DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/graphics/drawable/Drawable;:resource:{resource_id}"
            ))),
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => {
                return None;
            }
        };

        if let DexValue::Int(resource_id) = &invocation.arguments[1] {
            self.framework().app.borrow_mut().action_bar_nav_icon = match *resource_id {
                0 => None,
                resource_id => Some(resource_id),
            };
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &toolbar_navigation_icon_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn read_image_view_drawable(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &image_view_drawable_field())
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn read_image_view_tint_list(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &image_view_tint_list_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_image_view_tint_list(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &image_view_tint_list_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn read_image_view_tint_mode(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &image_view_tint_mode_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_image_view_tint_mode(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &image_view_tint_mode_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn read_view_content_description(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        Some(
            self.read_stored_instance_field(
                &invocation.arguments[0],
                &view_content_description_field(),
            )
            .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_view_content_description(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = match &invocation.arguments[1] {
            DexValue::Int(0) => text_view_text_value(&DexValue::Null)?,
            value => text_view_text_value(value)?,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &view_content_description_field(),
            value,
        )
        .then_some(())
    }

    pub(crate) fn read_view_tooltip_text(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &view_tooltip_text_field())
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn write_view_tooltip_text(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = text_view_text_value(&invocation.arguments[1])?;

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &view_tooltip_text_field(),
            value,
        )
        .then_some(())
    }

    /// The value stored by `set` (or by `get` after `initialValue`), or `None` when the
    /// ThreadLocal has no value yet.
    // cite: libcore ThreadLocal.java#get, setInitialValue
    pub(crate) fn read_stored_thread_local_value(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            _ => return None,
        }
        self.read_stored_instance_field(&invocation.arguments[0], &thread_local_value_field())
    }

    pub(crate) fn write_thread_local_value(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &thread_local_value_field(),
            invocation.arguments[1].clone(),
        )
        .then_some(())
    }

    pub(crate) fn remove_thread_local_value(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        self.remove_stored_instance_field(&invocation.arguments[0], &thread_local_value_field())
            .then_some(())
    }
}
