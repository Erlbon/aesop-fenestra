use crate::framework::android::view::key_event::normalize_meta_state;
use crate::framework::android::view::menu::null_or;
use crate::framework::prelude::*;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const MENU_ITEM: &str = "Landroid/view/MenuItem;";

// cite: frameworks-base MenuItemImpl.java#CHECKABLE, CHECKED, EXCLUSIVE, HIDDEN, ENABLED
pub(crate) const CHECKABLE: i32 = 0x01;
pub(crate) const CHECKED: i32 = 0x02;
pub(crate) const EXCLUSIVE: i32 = 0x04;
pub(crate) const HIDDEN: i32 = 0x08;
pub(crate) const ENABLED: i32 = 0x10;

// cite: frameworks-base MenuItem.java#MenuItem, OnMenuItemClickListener, OnActionExpandListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: MENU_ITEM,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base MenuItem.java#getItemId, getGroupId, getOrder, getAlphabeticShortcut, getNumericShortcut
            MethodSpec {
                name: "getItemId",
                proto: "()I",
                handler: get_int,
            },
            MethodSpec {
                name: "getGroupId",
                proto: "()I",
                handler: get_int,
            },
            MethodSpec {
                name: "getOrder",
                proto: "()I",
                handler: get_int,
            },
            MethodSpec {
                name: "getAlphabeticShortcut",
                proto: "()C",
                handler: get_int,
            },
            MethodSpec {
                name: "getNumericShortcut",
                proto: "()C",
                handler: get_int,
            },
            // cite: frameworks-base MenuItem.java#isCheckable, isChecked, isEnabled, isVisible, hasSubMenu
            MethodSpec {
                name: "isCheckable",
                proto: "()Z",
                handler: get_flag,
            },
            MethodSpec {
                name: "isChecked",
                proto: "()Z",
                handler: get_flag,
            },
            MethodSpec {
                name: "isEnabled",
                proto: "()Z",
                handler: get_flag,
            },
            MethodSpec {
                name: "isVisible",
                proto: "()Z",
                handler: is_visible,
            },
            MethodSpec {
                name: "hasSubMenu",
                proto: "()Z",
                handler: has_sub_menu,
            },
            // cite: frameworks-base MenuItem.java#setCheckable, setChecked, setEnabled, setVisible
            MethodSpec {
                name: "setCheckable",
                proto: "(Z)Landroid/view/MenuItem;",
                handler: set_flag,
            },
            MethodSpec {
                name: "setChecked",
                proto: "(Z)Landroid/view/MenuItem;",
                handler: set_checked,
            },
            MethodSpec {
                name: "setEnabled",
                proto: "(Z)Landroid/view/MenuItem;",
                handler: set_flag,
            },
            MethodSpec {
                name: "setVisible",
                proto: "(Z)Landroid/view/MenuItem;",
                handler: set_visible,
            },
            // cite: frameworks-base MenuItem.java#getTitle, getIntent, getSubMenu, getMenuInfo, getActionView, getTitleCondensed
            MethodSpec {
                name: "getTitle",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_value,
            },
            MethodSpec {
                name: "getIntent",
                proto: "()Landroid/content/Intent;",
                handler: get_value,
            },
            MethodSpec {
                name: "getSubMenu",
                proto: "()Landroid/view/SubMenu;",
                handler: get_value,
            },
            MethodSpec {
                name: "getMenuInfo",
                proto: "()Landroid/view/ContextMenu$ContextMenuInfo;",
                handler: get_menu_info,
            },
            MethodSpec {
                name: "getActionView",
                proto: "()Landroid/view/View;",
                handler: get_value,
            },
            MethodSpec {
                name: "getTitleCondensed",
                proto: "()Ljava/lang/CharSequence;",
                handler: get_title_condensed,
            },
            // cite: frameworks-base MenuItem.java#setTitle, setTitleCondensed, setContentDescription, setTooltipText, setIntent
            MethodSpec {
                name: "setTitle",
                proto: "(Ljava/lang/CharSequence;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            MethodSpec {
                name: "setTitle",
                proto: "(I)Landroid/view/MenuItem;",
                handler: set_title_resource,
            },
            MethodSpec {
                name: "setTitleCondensed",
                proto: "(Ljava/lang/CharSequence;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            MethodSpec {
                name: "setContentDescription",
                proto: "(Ljava/lang/CharSequence;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            MethodSpec {
                name: "setTooltipText",
                proto: "(Ljava/lang/CharSequence;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            MethodSpec {
                name: "setIntent",
                proto: "(Landroid/content/Intent;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            // cite: frameworks-base MenuItem.java#setOnMenuItemClickListener, setOnActionExpandListener
            MethodSpec {
                name: "setOnMenuItemClickListener",
                proto: "(Landroid/view/MenuItem$OnMenuItemClickListener;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            MethodSpec {
                name: "setOnActionExpandListener",
                proto: "(Landroid/view/MenuItem$OnActionExpandListener;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            // cite: frameworks-base MenuItem.java#getIcon, setIcon, setIconTintList, setIconTintMode
            MethodSpec {
                name: "getIcon",
                proto: "()Landroid/graphics/drawable/Drawable;",
                handler: get_icon,
            },
            MethodSpec {
                name: "setIcon",
                proto: "(I)Landroid/view/MenuItem;",
                handler: set_icon,
            },
            MethodSpec {
                name: "setIcon",
                proto: "(Landroid/graphics/drawable/Drawable;)Landroid/view/MenuItem;",
                handler: set_icon,
            },
            MethodSpec {
                name: "setIconTintList",
                proto: "(Landroid/content/res/ColorStateList;)Landroid/view/MenuItem;",
                handler: set_value,
            },
            MethodSpec {
                name: "setIconTintMode",
                proto: "(Landroid/graphics/PorterDuff$Mode;)Landroid/view/MenuItem;",
                handler: set_icon_tint_mode,
            },
            // cite: frameworks-base MenuItem.java#setAlphabeticShortcut, setNumericShortcut, setShortcut
            MethodSpec {
                name: "setAlphabeticShortcut",
                proto: "(C)Landroid/view/MenuItem;",
                handler: set_alphabetic_shortcut,
            },
            MethodSpec {
                name: "setAlphabeticShortcut",
                proto: "(CI)Landroid/view/MenuItem;",
                handler: set_alphabetic_shortcut,
            },
            MethodSpec {
                name: "setNumericShortcut",
                proto: "(C)Landroid/view/MenuItem;",
                handler: set_numeric_shortcut,
            },
            MethodSpec {
                name: "setNumericShortcut",
                proto: "(CI)Landroid/view/MenuItem;",
                handler: set_numeric_shortcut,
            },
            MethodSpec {
                name: "setShortcut",
                proto: "(CC)Landroid/view/MenuItem;",
                handler: set_shortcut,
            },
            // cite: frameworks-base MenuItem.java#setShowAsAction, setActionView, expandActionView, isActionViewExpanded
            MethodSpec {
                name: "setShowAsAction",
                proto: "(I)V",
                handler: set_show_as_action,
            },
            MethodSpec {
                name: "setActionView",
                proto: "(Landroid/view/View;)Landroid/view/MenuItem;",
                handler: set_action_view,
            },
            MethodSpec {
                name: "setActionView",
                proto: "(I)Landroid/view/MenuItem;",
                handler: set_action_view_layout,
            },
            MethodSpec {
                name: "expandActionView",
                proto: "()Z",
                handler: expand_action_view,
            },
            MethodSpec {
                name: "isActionViewExpanded",
                proto: "()Z",
                handler: is_action_view_expanded,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/MenuItem$OnMenuItemClickListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base MenuItem.java#onMenuItemClick
            MethodSpec {
                name: "onMenuItemClick",
                proto: "(Landroid/view/MenuItem;)Z",
                handler: on_menu_item_click,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/MenuItem$OnActionExpandListener;",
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

// cite: frameworks-base MenuItemImpl.java#MenuItemImpl
pub(crate) fn menu_item_field(name: &str) -> DexFieldId {
    let type_descriptor = match name {
        "mTitle" | "mTitleCondensed" | "mContentDescription" | "mTooltipText" => {
            "Ljava/lang/CharSequence;"
        }
        "mIntent" => "Landroid/content/Intent;",
        "mMenu" => "Landroid/view/Menu;",
        "mSubMenu" => "Landroid/view/SubMenu;",
        "mActionView" => "Landroid/view/View;",
        "mIconDrawable" => "Landroid/graphics/drawable/Drawable;",
        "mIconTintList" => "Landroid/content/res/ColorStateList;",
        "mIconTintMode" => "Landroid/graphics/PorterDuff$Mode;",
        "mClickListener" => "Landroid/view/MenuItem$OnMenuItemClickListener;",
        "mOnActionExpandListener" => "Landroid/view/MenuItem$OnActionExpandListener;",
        _ => "I",
    };
    DexFieldId {
        class_descriptor: MENU_ITEM.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn boolean(value: bool) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(i32::from(value))))
}

fn this_item(call: &FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).cloned().map(DexExecutionResult::Value))
}

fn get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item]) = call.args() else {
        return Ok(None);
    };
    let field = match call.method().name.as_str() {
        "getItemId" => "mId",
        "getGroupId" => "mGroup",
        "getOrder" => "mCategoryOrder",
        "getAlphabeticShortcut" => "mShortcutAlphabeticChar",
        "getNumericShortcut" => "mShortcutNumericChar",
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Int(
        call.vm().menu_item_int(item, field),
    )))
}

fn flag_of(call: &FrameworkCall<'_>) -> Option<i32> {
    match call.method().name.as_str() {
        "isCheckable" | "setCheckable" => Some(CHECKABLE),
        "isChecked" => Some(CHECKED),
        "isEnabled" | "setEnabled" => Some(ENABLED),
        _ => None,
    }
}

fn get_flag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([item]), Some(flag)) = (call.args(), flag_of(call)) else {
        return Ok(None);
    };
    boolean(call.vm().menu_item_int(item, "mFlags") & flag != 0)
}

fn set_flag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([item, DexValue::Int(set)]), Some(flag)) = (call.args(), flag_of(call)) else {
        return Ok(None);
    };
    call.vm().set_menu_item_flag(item, flag, *set != 0);
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#isVisible
fn is_visible(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item]) = call.args() else {
        return Ok(None);
    };
    boolean(call.vm().menu_item_int(item, "mFlags") & HIDDEN == 0)
}

// cite: frameworks-base MenuItemImpl.java#setVisible, setVisibleInt
fn set_visible(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(visible)]) = call.args() else {
        return Ok(None);
    };
    call.vm().set_menu_item_flag(item, HIDDEN, *visible == 0);
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#setChecked, setCheckedInt
fn set_checked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(checked)]) = call.args() else {
        return Ok(None);
    };
    if call.vm().menu_item_int(item, "mFlags") & EXCLUSIVE != 0 {
        call.vm().check_exclusive_menu_item(item);
    } else {
        call.vm().set_menu_item_flag(item, CHECKED, *checked != 0);
    }
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#hasSubMenu
fn has_sub_menu(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item]) = call.args() else {
        return Ok(None);
    };
    boolean(call.vm().menu_item_value(item, "mSubMenu") != DexValue::Null)
}

// cite: frameworks-base MenuItemImpl.java#mTitle, mIntent, mSubMenu, mActionView, mTitleCondensed, mContentDescription, mTooltipText, mClickListener, mOnActionExpandListener, mIconTintList
fn value_field(call: &FrameworkCall<'_>) -> Option<&'static str> {
    match call.method().name.as_str() {
        "getTitle" | "setTitle" => Some("mTitle"),
        "getIntent" | "setIntent" => Some("mIntent"),
        "getSubMenu" => Some("mSubMenu"),
        "getActionView" => Some("mActionView"),
        "setTitleCondensed" => Some("mTitleCondensed"),
        "setContentDescription" => Some("mContentDescription"),
        "setTooltipText" => Some("mTooltipText"),
        "setOnMenuItemClickListener" => Some("mClickListener"),
        "setOnActionExpandListener" => Some("mOnActionExpandListener"),
        "setIconTintList" => Some("mIconTintList"),
        _ => None,
    }
}

fn get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([item]), Some(field)) = (call.args(), value_field(call)) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.vm().menu_item_value(item, field),
    )))
}

fn set_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([item, value]), Some(field)) = (call.args(), value_field(call)) else {
        return Ok(None);
    };
    call.vm().write_menu_item_value(item, field, null_or(value));
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#setMenuInfo, getMenuInfo
fn get_menu_info(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base MenuItemImpl.java#getTitleCondensed
fn get_title_condensed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item]) = call.args() else {
        return Ok(None);
    };
    let title = match call.vm().menu_item_value(item, "mTitleCondensed") {
        DexValue::Null => call.vm().menu_item_value(item, "mTitle"),
        condensed => condensed,
    };
    Ok(Some(DexExecutionResult::Value(title)))
}

// cite: frameworks-base MenuItemImpl.java#setTitle
fn set_title_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(resource_id)]) = call.args() else {
        return Ok(None);
    };
    match call.vm().string_resource_value(*resource_id) {
        Ok(title) => {
            call.vm().write_menu_item_value(item, "mTitle", title);
            this_item(call)
        }
        Err(thrown) => Ok(Some(DexExecutionResult::Throw(thrown))),
    }
}

// cite: frameworks-base MenuItemImpl.java#setIcon, mIconResId, mIconDrawable, NO_ICON
fn set_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, icon]) = call.args() else {
        return Ok(None);
    };
    let (resource_id, drawable) = match icon {
        DexValue::Int(resource_id) => (*resource_id, DexValue::Null),
        drawable => (0, drawable.clone()),
    };
    call.vm()
        .write_menu_item_int(item, "mIconResId", resource_id);
    call.vm()
        .write_menu_item_value(item, "mIconDrawable", drawable);
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#getIcon, applyIconTintIfNecessary
fn get_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let resource_id = vm.menu_item_int(item, "mIconResId");
    if resource_id != 0 {
        let icon = vm.drawable_resource_value(resource_id as u32);
        vm.write_menu_item_value(item, "mIconDrawable", icon);
        vm.write_menu_item_int(item, "mIconResId", 0);
    }
    let icon = vm.menu_item_value(item, "mIconDrawable");
    let tint = vm.menu_item_value(item, "mIconTintList");
    if icon == DexValue::Null || tint == DexValue::Null {
        return Ok(Some(DexExecutionResult::Value(icon)));
    }
    let icon = vm.call_java_method(
        &icon,
        "mutate",
        &[],
        "Landroid/graphics/drawable/Drawable;",
        &[],
        call.depth(),
    )?;
    vm.call_java_method(
        &icon,
        "setTintList",
        &["Landroid/content/res/ColorStateList;"],
        "V",
        &[tint],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(icon)))
}

// cite: frameworks-base MenuItemImpl.java#setIconTintMode
// cite: frameworks-base Drawable.java#DEFAULT_TINT_MODE
fn set_icon_tint_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, mode]) = call.args() else {
        return Ok(None);
    };
    match mode {
        DexValue::Null | DexValue::Int(0) => this_item(call),
        DexValue::Reference(mode) if mode.ends_with(";.SRC_IN") => this_item(call),
        _ => Ok(None),
    }
}

// cite: frameworks-base MenuItemImpl.java#setAlphabeticShortcut
// cite: libcore Character.java#toLowerCase
fn set_alphabetic_shortcut(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(shortcut), modifiers @ ..]) = call.args() else {
        return Ok(None);
    };
    let shortcut = lower_case_char(*shortcut);
    call.vm()
        .write_menu_item_int(item, "mShortcutAlphabeticChar", shortcut);
    write_modifiers(call, item, "mShortcutAlphabeticModifiers", modifiers);
    this_item(call)
}

// cite: frameworks-base KeyEvent.java#normalizeMetaState
fn write_modifiers(call: &FrameworkCall<'_>, item: &DexValue, field: &str, given: &[DexValue]) {
    if let [DexValue::Int(modifiers)] = given {
        call.vm()
            .write_menu_item_int(item, field, normalize_meta_state(*modifiers));
    }
}

fn lower_case_char(value: i32) -> i32 {
    char::from_u32(value as u32)
        .and_then(|character| character.to_lowercase().next())
        .map_or(value, |character| character as i32)
}

// cite: frameworks-base MenuItemImpl.java#setNumericShortcut
fn set_numeric_shortcut(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(shortcut), modifiers @ ..]) = call.args() else {
        return Ok(None);
    };
    call.vm()
        .write_menu_item_int(item, "mShortcutNumericChar", *shortcut);
    write_modifiers(call, item, "mShortcutNumericModifiers", modifiers);
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#setShortcut
fn set_shortcut(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(numeric), DexValue::Int(alphabetic)]) = call.args() else {
        return Ok(None);
    };
    for (field, shortcut) in [
        ("mShortcutNumericChar", *numeric),
        ("mShortcutAlphabeticChar", lower_case_char(*alphabetic)),
    ] {
        call.vm().write_menu_item_int(item, field, shortcut);
    }
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#setShowAsAction, SHOW_AS_ACTION_MASK
fn set_show_as_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, DexValue::Int(show_as_action)]) = call.args() else {
        return Ok(None);
    };
    if show_as_action & 3 == 3 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    call.vm()
        .write_menu_item_int(item, "mShowAsAction", *show_as_action);
    Ok(Some(DexExecutionResult::Void))
}

fn set_action_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, view]) = call.args() else {
        return Ok(None);
    };
    store_action_view(call, item, null_or(view))
}

// cite: frameworks-base MenuItemImpl.java#setActionView
fn store_action_view(
    call: &FrameworkCall<'_>,
    item: &DexValue,
    view: DexValue,
) -> Result<Option<DexExecutionResult>> {
    let vm = call.vm();
    let item_id = vm.menu_item_int(item, "mId");
    if view != DexValue::Null && item_id > 0 {
        let view_id = vm.call_java_method(&view, "getId", &[], "I", &[], call.depth())?;
        if view_id == DexValue::Int(-1) {
            let id = [DexValue::Int(item_id)];
            vm.call_java_method(&view, "setId", &["I"], "V", &id, call.depth())?;
        }
    }
    vm.write_menu_item_value(item, "mActionView", view);
    this_item(call)
}

// cite: frameworks-base MenuItemImpl.java#setActionView
fn set_action_view_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item, layout @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let Some(context) = vm.active_activity_receiver() else {
        return Ok(None);
    };
    let inflater = vm.call_java_static(
        "Landroid/view/LayoutInflater;",
        "from",
        &["Landroid/content/Context;"],
        "Landroid/view/LayoutInflater;",
        std::slice::from_ref(&context),
        call.depth(),
    )?;
    let parent = vm.new_java_object(
        "Landroid/widget/LinearLayout;",
        &["Landroid/content/Context;"],
        &[context],
        call.depth(),
    )?;
    let view = vm.call_java_method(
        &inflater,
        "inflate",
        &["I", "Landroid/view/ViewGroup;", "Z"],
        "Landroid/view/View;",
        &[layout.clone(), parent, DexValue::Int(0)],
        call.depth(),
    )?;
    store_action_view(call, item, view)
}

// cite: frameworks-base MenuItemImpl.java#expandActionView, hasCollapsibleActionView
// cite: frameworks-base MenuItem.java#SHOW_AS_ACTION_COLLAPSE_ACTION_VIEW
fn expand_action_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([item]) = call.args() else {
        return Ok(None);
    };
    let collapses = call.vm().menu_item_int(item, "mShowAsAction") & 8 != 0;
    if collapses && call.vm().menu_item_value(item, "mActionView") != DexValue::Null {
        return Ok(None);
    }
    boolean(false)
}

// cite: frameworks-base MenuItemImpl.java#isActionViewExpanded, setActionViewExpanded
fn is_action_view_expanded(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    boolean(false)
}

fn on_menu_item_click(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let handled = call
        .vm()
        .dispatch_menu_item_declared_on_click_handler(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Int(handled)))
}
