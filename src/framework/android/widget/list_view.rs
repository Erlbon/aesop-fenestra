use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base ListView.java#ListView
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/widget/ListView;",
    superclass: Some("Landroid/widget/AbsListView;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base ListView.java#ListView
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
            handler: noop_void,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/content/Context;Landroid/util/AttributeSet;II)V",
            handler: noop_void,
        },
        // cite: frameworks-base ListView.java#setDividerHeight
        MethodSpec {
            name: "setDividerHeight",
            proto: "(I)V",
            handler: set_divider_height,
        },
        // cite: frameworks-base ListView.java#getDividerHeight
        MethodSpec {
            name: "getDividerHeight",
            proto: "()I",
            handler: get_divider_height,
        },
        // cite: frameworks-base ListView.java#setDivider
        MethodSpec {
            name: "setDivider",
            proto: "(Landroid/graphics/drawable/Drawable;)V",
            handler: set_divider,
        },
        // cite: frameworks-base ListView.java#getDivider
        MethodSpec {
            name: "getDivider",
            proto: "()Landroid/graphics/drawable/Drawable;",
            handler: get_divider,
        },
        // cite: frameworks-base ListView.java#setAdapter
        MethodSpec {
            name: "setAdapter",
            proto: "(Landroid/widget/ListAdapter;)V",
            handler: set_adapter,
        },
        // cite: frameworks-base ListView.java#getAdapter
        MethodSpec {
            name: "getAdapter",
            proto: "()Landroid/widget/Adapter;",
            handler: get_adapter,
        },
        MethodSpec {
            name: "getAdapter",
            proto: "()Landroid/widget/ListAdapter;",
            handler: get_adapter,
        },
        // cite: frameworks-base ListView.java#setItemsCanFocus, getItemsCanFocus
        MethodSpec {
            name: "setItemsCanFocus",
            proto: "(Z)V",
            handler: set_items_can_focus,
        },
        MethodSpec {
            name: "getItemsCanFocus",
            proto: "()Z",
            handler: get_items_can_focus,
        },
        // cite: frameworks-base View.java#isInTouchMode
        MethodSpec {
            name: "isInTouchMode",
            proto: "()Z",
            handler: return_zero,
        },
    ],
}];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base ListView.java#setItemsCanFocus
fn set_items_can_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(can_focus)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, can_focus) = (receiver.clone(), i32::from(*can_focus != 0));
    let field = DexFieldId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "mItemsCanFocus".to_owned(),
    };
    call.write_field(&receiver, &field, DexValue::Int(can_focus));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ListView.java#getItemsCanFocus
fn get_items_can_focus(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let field = DexFieldId {
        class_descriptor: "Landroid/widget/ListView;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "mItemsCanFocus".to_owned(),
    };
    let value = match call.read_field(receiver, &field) {
        Some(DexValue::Int(v)) => i32::from(v != 0),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(value)))
}

fn set_divider_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_list_view_divider_height(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_divider_height(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_list_view_divider_height(invocation)
        .map(DexExecutionResult::Int))
}

fn set_divider(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_list_view_divider(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_divider(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_list_view_divider(invocation)
        .map(DexExecutionResult::Value))
}

fn set_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_adapter_view_adapter(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_adapter_view_adapter(invocation)
        .map(DexExecutionResult::Value))
}
