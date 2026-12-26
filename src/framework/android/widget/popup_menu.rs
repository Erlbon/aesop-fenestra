use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::popup_menu_menu_field;
use crate::framework::android::view::menu::menu_popup_field;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base PopupMenu.java#PopupMenu, OnMenuItemClickListener, OnDismissListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/PopupMenu;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base PopupMenu.java#PopupMenu
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/view/View;)V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/view/View;I)V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/view/View;III)V",
                handler: init,
            },
            // cite: frameworks-base PopupMenu.java#getMenu
            MethodSpec {
                name: "getMenu",
                proto: "()Landroid/view/Menu;",
                handler: get_menu,
            },
            // cite: frameworks-base PopupMenu.java#getMenuInflater
            MethodSpec {
                name: "getMenuInflater",
                proto: "()Landroid/view/MenuInflater;",
                handler: get_menu_inflater,
            },
            // cite: frameworks-base PopupMenu.java#inflate
            MethodSpec {
                name: "inflate",
                proto: "(I)V",
                handler: inflate,
            },
            // cite: frameworks-base PopupMenu.java#setOnMenuItemClickListener
            MethodSpec {
                name: "setOnMenuItemClickListener",
                proto: "(Landroid/widget/PopupMenu$OnMenuItemClickListener;)V",
                handler: set_on_menu_item_click_listener,
            },
            // cite: frameworks-base PopupMenu.java#show
            MethodSpec {
                name: "show",
                proto: "()V",
                handler: show,
            },
            // cite: frameworks-base PopupMenu.java#dismiss
            MethodSpec {
                name: "dismiss",
                proto: "()V",
                handler: dismiss,
            },
            // cite: frameworks-base PopupMenu.java#setForceShowIcon
            MethodSpec {
                name: "setForceShowIcon",
                proto: "(Z)V",
                handler: noop_void,
            },
            // cite: frameworks-base PopupMenu.java#setGravity
            MethodSpec {
                name: "setGravity",
                proto: "(I)V",
                handler: noop_void,
            },
            // cite: frameworks-base PopupMenu.java#setOnDismissListener
            MethodSpec {
                name: "setOnDismissListener",
                proto: "(Landroid/widget/PopupMenu$OnDismissListener;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/PopupMenu$OnMenuItemClickListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/PopupMenu$OnDismissListener;",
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

fn anchor_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/PopupMenu;".to_owned(),
        type_descriptor: "Landroid/view/View;".to_owned(),
        name: "anchor".to_owned(),
    }
}

fn click_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/PopupMenu;".to_owned(),
        type_descriptor: "Landroid/widget/PopupMenu$OnMenuItemClickListener;".to_owned(),
        name: "menuItemClickListener".to_owned(),
    }
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if let (Some(receiver), Some(anchor)) = (args.first(), args.get(2)) {
        call.write_field(receiver, &anchor_field(), anchor.clone());
        let menu = call.alloc_object("Landroid/view/Menu;");
        call.write_field(&menu, &menu_popup_field(), receiver.clone());
        call.write_field(receiver, &popup_menu_menu_field(), menu);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PopupMenu.java#getMenu
fn get_menu(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([popup]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .read_field(popup, &popup_menu_menu_field())
        .map(DexExecutionResult::Value))
}

fn get_menu_inflater(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object("Landroid/view/MenuInflater;"),
    )))
}

// cite: frameworks-base PopupMenu.java#inflate
fn inflate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([popup, DexValue::Int(resource_id)]) = call.args() else {
        return Ok(None);
    };
    let Some(menu) = call.read_field(popup, &popup_menu_menu_field()) else {
        return Ok(None);
    };
    call.vm().inflate_menu(*resource_id, &menu)?;
    Ok(Some(DexExecutionResult::Void))
}

fn set_on_menu_item_click_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if let (Some(receiver), Some(listener)) = (args.first(), args.get(1)) {
        call.write_field(receiver, &click_listener_field(), listener.clone());
    }
    Ok(Some(DexExecutionResult::Void))
}

fn show(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .show_popup_menu(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn dismiss(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .dismiss_popup_menu(invocation)
        .map(|()| DexExecutionResult::Void))
}
