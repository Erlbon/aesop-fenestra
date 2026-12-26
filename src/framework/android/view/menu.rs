use crate::framework::android::app::impls::drawable_resource_id_from_snapshot_field;
use crate::framework::android::view::menu_item::{
    menu_item_field, CHECKABLE, CHECKED, ENABLED, EXCLUSIVE, HIDDEN,
};
use crate::framework::prelude::*;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const MENU: &str = "Landroid/view/Menu;";
const SUB_MENU: &str = "Landroid/view/SubMenu;";

// cite: frameworks-base Menu.java#Menu
// cite: frameworks-base SubMenu.java#SubMenu
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: MENU,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Menu.java#add, addSubMenu
            MethodSpec {
                name: "add",
                proto: "(I)Landroid/view/MenuItem;",
                handler: add,
            },
            MethodSpec {
                name: "add",
                proto: "(IIII)Landroid/view/MenuItem;",
                handler: add,
            },
            MethodSpec {
                name: "add",
                proto: "(IIILjava/lang/CharSequence;)Landroid/view/MenuItem;",
                handler: add,
            },
            MethodSpec {
                name: "addSubMenu",
                proto: "(IIILjava/lang/CharSequence;)Landroid/view/SubMenu;",
                handler: add,
            },
            // cite: frameworks-base Menu.java#clear, removeItem, findItem, getItem, size
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: clear,
            },
            MethodSpec {
                name: "removeItem",
                proto: "(I)V",
                handler: remove_item,
            },
            MethodSpec {
                name: "findItem",
                proto: "(I)Landroid/view/MenuItem;",
                handler: find_item,
            },
            MethodSpec {
                name: "getItem",
                proto: "(I)Landroid/view/MenuItem;",
                handler: get_item,
            },
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: size,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: SUB_MENU,
        superclass: None,
        interfaces: &[MENU],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SubMenu.java#getItem
            MethodSpec {
                name: "getItem",
                proto: "()Landroid/view/MenuItem;",
                handler: get_sub_menu_item,
            },
        ],
    },
];

// cite: frameworks-base MenuBuilder.java#mCallback
pub(crate) fn menu_popup_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: MENU.to_owned(),
        type_descriptor: "Landroid/widget/PopupMenu;".to_owned(),
        name: "mCallback".to_owned(),
    }
}

// cite: frameworks-base SubMenuBuilder.java#mItem
fn sub_menu_item_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: SUB_MENU.to_owned(),
        type_descriptor: "Landroid/view/MenuItem;".to_owned(),
        name: "mItem".to_owned(),
    }
}

// cite: frameworks-base MenuBuilder.java#add, addSubMenu
fn add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu, place @ .., title]) = call.args() else {
        return Ok(None);
    };
    let place = match place {
        [] => [0; 3],
        [DexValue::Int(group_id), DexValue::Int(item_id), DexValue::Int(category_order)] => {
            [*group_id, *item_id, *category_order]
        }
        _ => return Ok(None),
    };
    let title = match (call.method().proto.parameters.last(), title) {
        (Some(parameter), DexValue::Int(resource_id)) if parameter == "I" => {
            match call.vm().string_resource_value(*resource_id) {
                Ok(title) => title,
                Err(thrown) => return Ok(Some(DexExecutionResult::Throw(thrown))),
            }
        }
        _ => null_or(title),
    };
    let Some(item) = call.vm().add_menu_item(menu, place, title) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    let added = if call.method().name == "addSubMenu" {
        call.vm().attach_sub_menu(&item)
    } else {
        item
    };
    Ok(Some(DexExecutionResult::Value(added)))
}

pub(crate) fn null_or(value: &DexValue) -> DexValue {
    match value {
        DexValue::Int(0) => DexValue::Null,
        value => value.clone(),
    }
}

// cite: frameworks-base MenuBuilder.java#clear
fn clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu]) = call.args() else {
        return Ok(None);
    };
    call.app_mut().menu_items.remove(&map_identity_key(menu));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MenuBuilder.java#removeItem, findItemIndex
fn remove_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu, DexValue::Int(item_id)]) = call.args() else {
        return Ok(None);
    };
    let index = call
        .vm()
        .menu_items(menu)
        .iter()
        .position(|item| call.vm().menu_item_int(item, "mId") == *item_id);
    if let Some(index) = index {
        if let Some(items) = call.app_mut().menu_items.get_mut(&map_identity_key(menu)) {
            items.remove(index);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn find_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu, DexValue::Int(item_id)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .find_menu_item(menu, *item_id)
            .unwrap_or(DexValue::Null),
    )))
}

// cite: frameworks-base MenuBuilder.java#getItem
fn get_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let item = usize::try_from(*index)
        .ok()
        .and_then(|index| call.vm().menu_items(menu).get(index).cloned());
    Ok(Some(match item {
        Some(item) => DexExecutionResult::Value(item),
        None => {
            DexExecutionResult::Throw(call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"))
        }
    }))
}

// cite: frameworks-base MenuBuilder.java#size
fn size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        call.vm().menu_items(menu).len() as i32,
    )))
}

// cite: frameworks-base SubMenuBuilder.java#getItem
fn get_sub_menu_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([sub_menu]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .read_field(sub_menu, &sub_menu_item_field())
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base MenuInflater.java#resetGroup
struct MenuGroup {
    id: i32,
    category: i32,
    order: i32,
    checkable: i32,
    visible: bool,
    enabled: bool,
}

const NO_GROUP: MenuGroup = MenuGroup {
    id: 0,
    category: 0,
    order: 0,
    checkable: 0,
    visible: true,
    enabled: true,
};

impl dyn FrameworkVm + '_ {
    pub(crate) fn is_platform_menu(&self, menu: &DexValue) -> bool {
        matches!(value_class_descriptor(menu), Some(MENU | SUB_MENU))
    }

    pub(crate) fn menu_items(&self, menu: &DexValue) -> Vec<DexValue> {
        self.framework()
            .app
            .borrow()
            .menu_items
            .get(&map_identity_key(menu))
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn string_resource_value(
        &self,
        resource_id: i32,
    ) -> std::result::Result<DexValue, DexValue> {
        self.resolve_string_resource_text(resource_id as u32)
            .and_then(|text| text.ok_or_else(|| resource_type_error("string", resource_id as u32)))
            .map(|text| DexValue::String(Rc::from(text)))
            .map_err(|error| self.resource_not_found_exception(error))
    }

    // cite: frameworks-base MenuBuilder.java#addInternal, getOrdering, sCategoryToOrder, findInsertIndex
    // cite: frameworks-base Menu.java#CATEGORY_SHIFT, USER_MASK
    pub(crate) fn add_menu_item(
        &self,
        menu: &DexValue,
        [group_id, item_id, category_order]: [i32; 3],
        title: DexValue,
    ) -> Option<DexValue> {
        const CATEGORY_TO_ORDER: [i32; 6] = [1, 4, 5, 3, 2, 0];
        let category = (category_order as u32 >> 16) as usize;
        let ordering = (CATEGORY_TO_ORDER.get(category)? << 16) | (category_order & 0xffff);
        let item = self.new_menu_item(menu, item_id, title);
        for (name, value) in [
            ("mGroup", group_id),
            ("mCategoryOrder", category_order),
            ("mOrdering", ordering),
        ] {
            self.write_menu_item_int(&item, name, value);
        }
        let index = self
            .menu_items(menu)
            .iter()
            .rposition(|other| self.menu_item_int(other, "mOrdering") <= ordering)
            .map_or(0, |index| index + 1);
        self.framework()
            .app
            .borrow_mut()
            .menu_items
            .entry(map_identity_key(menu))
            .or_default()
            .insert(index, item.clone());
        Some(item)
    }

    // cite: frameworks-base MenuItemImpl.java#setSubMenu
    fn attach_sub_menu(&self, item: &DexValue) -> DexValue {
        let sub_menu = self.allocate_object(SUB_MENU.to_owned());
        self.write_stored_instance_field(&sub_menu, &sub_menu_item_field(), item.clone());
        self.write_menu_item_value(item, "mSubMenu", sub_menu.clone());
        sub_menu
    }

    // cite: frameworks-base MenuBuilder.java#findItem
    fn find_menu_item(&self, menu: &DexValue, item_id: i32) -> Option<DexValue> {
        self.menu_items(menu).into_iter().find_map(|item| {
            if self.menu_item_int(&item, "mId") == item_id {
                return Some(item);
            }
            let sub_menu = self.menu_item_value(&item, "mSubMenu");
            self.find_menu_item(&sub_menu, item_id)
        })
    }

    // cite: frameworks-base MenuBuilder.java#setExclusiveItemChecked
    pub(crate) fn check_exclusive_menu_item(&self, item: &DexValue) {
        let menu = self.menu_item_value(item, "mMenu");
        let group_id = self.menu_item_int(item, "mGroup");
        for other in self.menu_items(&menu) {
            let selectable = EXCLUSIVE | CHECKABLE;
            if self.menu_item_int(&other, "mGroup") == group_id
                && self.menu_item_int(&other, "mFlags") & selectable == selectable
            {
                self.set_menu_item_flag(&other, CHECKED, other == *item);
            }
        }
    }

    // cite: frameworks-base MenuInflater.java#parseMenu
    pub(crate) fn inflate_menu(&self, resource_id: i32, menu: &DexValue) -> Result<()> {
        self.add_parsed_menu(
            self.required_xml_resource_events(resource_id, "menu")?,
            menu,
        )
    }

    pub(crate) fn add_parsed_menu(&self, events: Vec<XmlEvent>, menu: &DexValue) -> Result<()> {
        let mut open_menus = Vec::new();
        let mut unadded_item = None;
        for event in events {
            match event {
                XmlEvent::Start(element) if element.name == "menu" => {
                    let menu = match (open_menus.last(), unadded_item.take()) {
                        (Some((menu, group)), Some(item)) => {
                            let item = self.inflate_menu_item(menu, group, &item)?;
                            self.attach_sub_menu(&item)
                        }
                        _ => menu.clone(),
                    };
                    open_menus.push((menu, NO_GROUP));
                }
                XmlEvent::Start(element) if element.name == "group" => {
                    if let Some((_, group)) = open_menus.last_mut() {
                        *group = self.read_menu_group(&element)?;
                    }
                }
                XmlEvent::Start(element) if element.name == "item" => unadded_item = Some(element),
                XmlEvent::End(element) if element.name == "menu" => {
                    open_menus.pop();
                }
                XmlEvent::End(element) if element.name == "group" => {
                    if let Some((_, group)) = open_menus.last_mut() {
                        *group = NO_GROUP;
                    }
                }
                XmlEvent::End(element) if element.name == "item" => {
                    if let (Some((menu, group)), Some(item)) =
                        (open_menus.last(), unadded_item.take())
                    {
                        self.inflate_menu_item(menu, group, &item)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    // cite: frameworks-base MenuInflater.java#readGroup
    fn read_menu_group(&self, element: &binary_xml::XmlStartElement) -> Result<MenuGroup> {
        let integer = |name| Ok::<_, FenestraError>(self.menu_integer(element, name)?.unwrap_or(0));
        Ok(MenuGroup {
            id: menu_item_id(element).unwrap_or(0),
            category: integer("menuCategory")?,
            order: integer("orderInCategory")?,
            checkable: integer("checkableBehavior")?,
            visible: self.menu_boolean(element, "visible")?.unwrap_or(true),
            enabled: self.menu_boolean(element, "enabled")?.unwrap_or(true),
        })
    }

    // cite: frameworks-base MenuInflater.java#readItem, setItem, getShortcut
    // cite: frameworks-base Menu.java#CATEGORY_MASK, USER_MASK
    fn inflate_menu_item(
        &self,
        menu: &DexValue,
        group: &MenuGroup,
        element: &binary_xml::XmlStartElement,
    ) -> Result<DexValue> {
        let category = self.menu_integer(element, "menuCategory")?;
        let order = self.menu_integer(element, "orderInCategory")?;
        let category_order = (category.unwrap_or(group.category) & !0xffff)
            | (order.unwrap_or(group.order) & 0xffff);
        let place = [group.id, menu_item_id(element).unwrap_or(0), category_order];
        let item = self
            .add_menu_item(menu, place, self.menu_text(element, "title")?)
            .ok_or_else(|| {
                FenestraError::new("menu item order does not contain a valid category")
            })?;

        let checkable = match self.menu_boolean(element, "checkable")? {
            Some(checkable) => i32::from(checkable),
            None => group.checkable,
        };
        let checked = self.menu_boolean(element, "checked")?.unwrap_or(false);
        let visible = self.menu_boolean(element, "visible")?;
        let enabled = self.menu_boolean(element, "enabled")?;
        for (flag, set) in [
            (CHECKABLE, checkable >= 1),
            (EXCLUSIVE, checkable >= 2),
            (CHECKED, checked),
            (HIDDEN, !visible.unwrap_or(group.visible)),
            (ENABLED, enabled.unwrap_or(group.enabled)),
        ] {
            self.set_menu_item_flag(&item, flag, set);
        }

        self.write_menu_item_int(&item, "mIconResId", menu_item_icon(element).unwrap_or(0));
        self.write_menu_item_int(&item, "mShowAsAction", menu_item_show_as_action(element));
        for (name, field) in [
            ("alphabeticShortcut", "mShortcutAlphabeticChar"),
            ("numericShortcut", "mShortcutNumericChar"),
        ] {
            if let DexValue::String(text) = self.menu_text(element, name)? {
                let shortcut = text.encode_utf16().next().unwrap_or(0);
                self.write_menu_item_int(&item, field, i32::from(shortcut));
            }
        }
        for (name, field) in [
            ("titleCondensed", "mTitleCondensed"),
            ("contentDescription", "mContentDescription"),
            ("tooltipText", "mTooltipText"),
        ] {
            self.write_menu_item_value(&item, field, self.menu_text(element, name)?);
        }
        if let Some(method_name) = menu_item_on_click(element)? {
            let listener = synthetic_menu_item_on_click_listener(&method_name);
            self.write_menu_item_value(&item, "mClickListener", listener);
        }
        for name in [
            "actionLayout",
            "actionViewClass",
            "actionProviderClass",
            "iconTint",
            "iconTintMode",
        ] {
            if element.attribute(name).is_some() {
                crate::missing::record(
                    &format!("Landroid/view/MenuInflater;.inflate {name}"),
                    "a menu resource attribute that is not applied",
                );
            }
        }
        Ok(item)
    }

    fn menu_text(&self, element: &binary_xml::XmlStartElement, name: &str) -> Result<DexValue> {
        let text = match element.attribute(name).map(|attribute| &attribute.value) {
            None | Some(binary_xml::XmlValue::Null) => None,
            Some(binary_xml::XmlValue::Reference(resource_id)) => {
                self.resolve_string_resource_text(*resource_id)?
            }
            Some(value) => Some(value.as_text()),
        };
        Ok(text.map_or(DexValue::Null, |text| DexValue::String(Rc::from(text))))
    }

    fn menu_boolean(
        &self,
        element: &binary_xml::XmlStartElement,
        name: &str,
    ) -> Result<Option<bool>> {
        match element.attribute(name).map(|attribute| &attribute.value) {
            Some(binary_xml::XmlValue::Reference(resource_id)) => {
                self.resolve_boolean_resource(*resource_id)
            }
            value => Ok(value.and_then(binary_xml::XmlValue::as_bool)),
        }
    }

    fn menu_integer(
        &self,
        element: &binary_xml::XmlStartElement,
        name: &str,
    ) -> Result<Option<i32>> {
        match element.attribute(name).map(|attribute| &attribute.value) {
            Some(binary_xml::XmlValue::Integer(value)) => Ok(Some(*value)),
            Some(binary_xml::XmlValue::Hex(value)) => Ok(Some(*value as i32)),
            Some(binary_xml::XmlValue::Reference(resource_id)) => {
                self.resolve_integer_resource(*resource_id)
            }
            _ => Ok(None),
        }
    }

    // cite: frameworks-base MenuBuilder.java#getVisibleItems
    fn visible_menu_rows(&self, menu: &DexValue) -> Vec<(i32, DexValue)> {
        let mut rows: Vec<(i32, DexValue)> = Vec::new();
        for item in self.menu_items(menu) {
            if self.menu_item_int(&item, "mFlags") & HIDDEN != 0 {
                continue;
            }
            let item_id = self.menu_item_int(&item, "mId");
            let is_taken = item_id == 0 || rows.iter().any(|(row_id, _)| *row_id == item_id);
            let row_id = match &item {
                DexValue::Object(object) if is_taken => i32::MIN | (object.id & 0x3fff_ffff) as i32,
                _ => item_id,
            };
            rows.push((row_id, item));
        }
        rows
    }

    fn menu_item_title(&self, item: &DexValue) -> String {
        self.char_sequence_text(&self.menu_item_value(item, "mTitle"))
            .unwrap_or_default()
    }

    // cite: frameworks-base ListMenuItemView.java#setCheckable
    fn menu_item_check_mark(&self, item: &DexValue) -> Option<DexMenuCheckMark> {
        let flags = self.menu_item_int(item, "mFlags");
        (flags & CHECKABLE != 0).then_some(DexMenuCheckMark {
            is_exclusive: flags & EXCLUSIVE != 0,
            checked: flags & CHECKED != 0,
        })
    }

    pub(crate) fn options_menu_item(&self, row_id: i32) -> Option<DexValue> {
        let menu = self.framework().app.borrow().options_menu.clone()?;
        self.visible_menu_rows(&menu)
            .into_iter()
            .find_map(|(id, item)| (id == row_id).then_some(item))
    }

    pub(crate) fn options_menu_snapshot(&self, menu: &DexValue) -> Vec<DexMenuItem> {
        self.visible_menu_rows(menu)
            .into_iter()
            .map(|(row_id, item)| {
                let icon = self.menu_item_value(&item, "mIconDrawable");
                let icon_resource = match self.menu_item_int(&item, "mIconResId") {
                    0 => drawable_resource_id_from_snapshot_field(self, &icon),
                    resource_id => u32::try_from(resource_id).ok(),
                };
                let show_as_action = self.menu_item_int(&item, "mShowAsAction");
                self.record_undrawn_action_button(&item, show_as_action, icon_resource);
                DexMenuItem {
                    item_id: row_id,
                    title: self.menu_item_title(&item),
                    icon_resource,
                    icon_tint: self.menu_item_icon_tint(&item),
                    show_as_action,
                    enabled: self.menu_item_int(&item, "mFlags") & ENABLED != 0,
                    check_mark: self.menu_item_check_mark(&item),
                }
            })
            .collect()
    }

    // cite: frameworks-base ActionMenuPresenter.java#getItemView
    // cite: frameworks-base MenuItem.java#SHOW_AS_ACTION_IF_ROOM, SHOW_AS_ACTION_ALWAYS
    fn record_undrawn_action_button(
        &self,
        item: &DexValue,
        show_as_action: i32,
        icon_resource: Option<u32>,
    ) {
        if show_as_action & 3 == 0 {
            return;
        }
        if self.menu_item_value(item, "mActionView") != DexValue::Null {
            crate::missing::record(
                "Landroid/widget/ActionMenuPresenter;.getItemView action view",
                "an action view is not drawn in the action bar; its item is shown instead",
            );
        }
        if icon_resource.is_none() && self.menu_item_value(item, "mIconDrawable") != DexValue::Null
        {
            crate::missing::record(
                "Landroid/widget/ActionMenuPresenter;.getItemView drawable icon",
                "an icon without a resource is not drawn in the action bar",
            );
        }
    }

    // cite: frameworks-base MenuItemImpl.java#applyIconTintIfNecessary
    fn menu_item_icon_tint(&self, item: &DexValue) -> Option<u32> {
        let tint = self.menu_item_value(item, "mIconTintList");
        match self.read_stored_instance_field(&tint, &color_state_list_default_color_field()) {
            Some(DexValue::Int(color)) => Some(color as u32),
            _ => None,
        }
    }

    // cite: frameworks-base StandardMenuPopup.java#tryShow, onSubMenuSelected
    pub(crate) fn show_menu(&self, owner: &DexValue, menu: &DexValue, anchor_view_id: Option<i32>) {
        let items = self
            .visible_menu_rows(menu)
            .into_iter()
            .enumerate()
            .map(|(position, (row_id, item))| RuntimeMenuOverlayItem {
                item_id: row_id,
                title: self.menu_item_title(&item),
                enabled: self.menu_item_int(&item, "mFlags") & ENABLED != 0,
                position: position as i32,
                on_click: None,
                check_mark: self.menu_item_check_mark(&item),
                menu_item: item,
            })
            .collect();
        self.show_menu_overlay(
            owner,
            RuntimeMenuOverlay {
                popup_key: map_identity_key(owner),
                anchor_view_id,
                list_view: owner.clone(),
                items,
            },
        );
    }

    // cite: frameworks-base MenuBuilder.java#performItemAction, dispatchSubMenuSelected
    // cite: frameworks-base ActionMenuPresenter.java#onSubMenuSelected
    pub(crate) fn perform_menu_item(
        &self,
        item: &DexValue,
        anchor_view_id: Option<i32>,
        depth: usize,
    ) -> Result<i32> {
        if self.menu_item_int(item, "mFlags") & ENABLED == 0 {
            return Ok(0);
        }
        let handled = self.invoke_menu_item(item, depth)?;
        let sub_menu = self.menu_item_value(item, "mSubMenu");
        if self.visible_menu_rows(&sub_menu).is_empty() {
            return Ok(handled);
        }
        self.show_menu(&sub_menu, &sub_menu, anchor_view_id);
        Ok(1)
    }

    // cite: frameworks-base MenuItemImpl.java#invoke
    // cite: frameworks-base SubMenuBuilder.java#dispatchMenuItemSelected
    // cite: frameworks-base PopupMenu.java#onMenuItemSelected
    fn invoke_menu_item(&self, item: &DexValue, depth: usize) -> Result<i32> {
        let listener = self.menu_item_value(item, "mClickListener");
        if self.menu_click_listener_handles(&listener, item, depth)? {
            return Ok(1);
        }

        let mut menu = self.menu_item_value(item, "mMenu");
        while let Some(parent_item) = self.read_stored_instance_field(&menu, &sub_menu_item_field())
        {
            menu = self.menu_item_value(&parent_item, "mMenu");
        }
        let handled = match self.read_stored_instance_field(&menu, &menu_popup_field()) {
            Some(popup) => {
                let listener = self
                    .read_stored_instance_field(&popup, &popup_menu_click_listener_field())
                    .unwrap_or(DexValue::Null);
                i32::from(self.menu_click_listener_handles(&listener, item, depth)?)
            }
            None => self.dispatch_options_item_selected(item.clone(), depth)?,
        };
        if handled != 0 {
            return Ok(1);
        }

        let intent = self.menu_item_value(item, "mIntent");
        match self.active_activity_receiver() {
            Some(activity) if dex_value_is_object_like(&intent) => {
                self.call_java_method(
                    &activity,
                    "startActivity",
                    &["Landroid/content/Intent;"],
                    "V",
                    &[intent],
                    depth,
                )?;
                Ok(1)
            }
            _ => Ok(0),
        }
    }

    // cite: frameworks-base MenuItem.java#onMenuItemClick
    // cite: frameworks-base PopupMenu.java#onMenuItemClick
    fn menu_click_listener_handles(
        &self,
        listener: &DexValue,
        item: &DexValue,
        depth: usize,
    ) -> Result<bool> {
        if !dex_value_is_object_like(listener) {
            return Ok(false);
        }
        let handled = self.call_java_method(
            listener,
            "onMenuItemClick",
            &["Landroid/view/MenuItem;"],
            "Z",
            std::slice::from_ref(item),
            depth,
        )?;
        Ok(handled != DexValue::Int(0))
    }

    // cite: frameworks-base ActionMenuItem.java#ActionMenuItem
    // cite: frameworks-base MenuItemImpl.java#MenuItemImpl, mFlags, mShortcutNumericModifiers, mShortcutAlphabeticModifiers
    pub(crate) fn new_menu_item(&self, menu: &DexValue, item_id: i32, title: DexValue) -> DexValue {
        let item = self.allocate_object("Landroid/view/MenuItem;".to_owned());
        self.write_menu_item_int(&item, "mId", item_id);
        self.write_menu_item_int(&item, "mFlags", ENABLED);
        self.write_menu_item_value(&item, "mMenu", menu.clone());
        self.write_menu_item_value(&item, "mTitle", title);
        item
    }

    pub(crate) fn menu_item_int(&self, item: &DexValue, name: &str) -> i32 {
        match self.read_stored_instance_field(item, &menu_item_field(name)) {
            Some(DexValue::Int(value)) => value,
            _ => 0,
        }
    }

    pub(crate) fn write_menu_item_int(&self, item: &DexValue, name: &str, value: i32) {
        self.write_menu_item_value(item, name, DexValue::Int(value));
    }

    pub(crate) fn menu_item_value(&self, item: &DexValue, name: &str) -> DexValue {
        self.read_stored_instance_field(item, &menu_item_field(name))
            .unwrap_or(DexValue::Null)
    }

    pub(crate) fn write_menu_item_value(&self, item: &DexValue, name: &str, value: DexValue) {
        self.write_stored_instance_field(item, &menu_item_field(name), value);
    }

    pub(crate) fn set_menu_item_flag(&self, item: &DexValue, flag: i32, set: bool) {
        let flags = self.menu_item_int(item, "mFlags");
        let flags = if set { flags | flag } else { flags & !flag };
        self.write_menu_item_int(item, "mFlags", flags);
    }
}
