use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::helpers::map_identity_key;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base Menu.java#Menu
// cite: frameworks-base MenuItem.java#MenuItem, OnMenuItemClickListener, OnActionExpandListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/Menu;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Menu.java#add
            MethodSpec {
                name: "add",
                proto: "(I)Landroid/view/MenuItem;",
                handler: add_title_resource,
            },
            // cite: frameworks-base Menu.java#findItem
            MethodSpec {
                name: "findItem",
                proto: "(I)Landroid/view/MenuItem;",
                handler: find_item,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/MenuItem;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base MenuItem.java#setIcon
            MethodSpec {
                name: "setIcon",
                proto: "(I)Landroid/view/MenuItem;",
                handler: set_icon,
            },
            // cite: frameworks-base MenuItem.java#getItemId
            MethodSpec {
                name: "getItemId",
                proto: "()I",
                handler: get_item_id,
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

fn get_item_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(DexValue::Reference(reference)) = args.first() else {
        return Ok(None);
    };
    let Some(item_id) = reference
        .strip_prefix("Landroid/view/MenuItem;:option/")
        .and_then(|id| id.parse::<i32>().ok())
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(item_id)))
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

// cite: frameworks-base MenuBuilder.java#add, addInternal
fn add_title_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_menu, DexValue::Int(title_resource)]) = call.args() else {
        return Ok(None);
    };
    let title_resource = *title_resource;
    let item = call.alloc_object("Landroid/view/MenuItem;");
    call.write_field(
        &item,
        &title_resource_field(),
        DexValue::Int(title_resource),
    );
    Ok(Some(DexExecutionResult::Value(item)))
}

fn title_resource_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/MenuItem;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mTitleRes".to_owned(),
    }
}

// cite: frameworks-base MenuBuilder.java#findItem
fn find_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([menu, DexValue::Int(item_id)]) = call.args() else {
        return Ok(None);
    };
    let item_id = *item_id;
    let Some(found) = call
        .app()
        .menus
        .get(&map_identity_key(menu))
        .map(|menu| menu.items.iter().any(|item| item.item_id == item_id))
    else {
        return Ok(None);
    };
    let item = if found {
        DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/view/MenuItem;:option/{item_id}"
        )))
    } else {
        DexValue::Null
    };
    Ok(Some(DexExecutionResult::Value(item)))
}

// cite: frameworks-base MenuItemImpl.java#setIcon
fn set_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver @ DexValue::Reference(reference), DexValue::Int(icon)]) = call.args() else {
        return Ok(None);
    };
    let Some(item_id) = reference
        .strip_prefix("Landroid/view/MenuItem;:option/")
        .and_then(|id| id.parse::<i32>().ok())
    else {
        return Ok(None);
    };
    let (receiver, icon) = (receiver.clone(), *icon);
    for menu in call.app_mut().menus.values_mut() {
        for item in menu.items.iter_mut().filter(|item| item.item_id == item_id) {
            item.icon_resource = (icon != 0).then_some(icon);
        }
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}
