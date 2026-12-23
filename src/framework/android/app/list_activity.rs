use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::android::view::impls::helpers::adapter_view_empty_view_field;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

pub(crate) const ITEM_CLICK_LISTENER: &str = "Landroid/app/ListActivity$1;";
const ANDROID_R_ID_LIST: i32 = 0x0102_000a;
const ANDROID_R_ID_EMPTY: i32 = 0x0102_0004;

// cite: frameworks-base ListActivity.java#ListActivity
// cite: frameworks-base public-final.xml#list, empty
// cite: frameworks-base ListActivity.java#onContentChanged
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/app/ListActivity;",
    superclass: Some("Landroid/app/Activity;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base ListActivity.java#ListActivity
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_void,
        },
        // cite: frameworks-base ListActivity.java#getListView, ensureList
        MethodSpec {
            name: "getListView",
            proto: "()Landroid/widget/ListView;",
            handler: get_list_view,
        },
        // cite: frameworks-base ListActivity.java#setListAdapter
        MethodSpec {
            name: "setListAdapter",
            proto: "(Landroid/widget/ListAdapter;)V",
            handler: set_list_adapter,
        },
        // cite: frameworks-base ListActivity.java#getListAdapter
        MethodSpec {
            name: "getListAdapter",
            proto: "()Landroid/widget/ListAdapter;",
            handler: get_list_adapter,
        },
        // cite: frameworks-base ListActivity.java#onListItemClick
        MethodSpec {
            name: "onListItemClick",
            proto: "(Landroid/widget/ListView;Landroid/view/View;IJ)V",
            handler: noop_void,
        },
    ],
}];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn adapter_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/ListActivity;".to_owned(),
        type_descriptor: "Landroid/widget/ListAdapter;".to_owned(),
        name: "mAdapter".to_owned(),
    }
}

fn list_view(call: &FrameworkCall<'_>, invocation: &DexInvocation) -> Option<DexValue> {
    let activity = invocation.arguments.first()?.clone();
    let find = DexInvocation {
        arguments: smallvec::smallvec![activity, DexValue::Int(ANDROID_R_ID_LIST)],
        ..invocation.clone()
    };
    call.vm()
        .view_find_view_by_id(&find)
        .filter(|view| !matches!(view, DexValue::Null))
}

fn get_list_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(list_view(call, invocation).map(DexExecutionResult::Value))
}

fn set_list_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [activity, adapter] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let Some(list) = list_view(call, invocation) else {
        return Ok(None);
    };
    call.write_field(activity, &adapter_field(), adapter.clone());
    let find_empty = DexInvocation {
        arguments: smallvec::smallvec![activity.clone(), DexValue::Int(ANDROID_R_ID_EMPTY)],
        ..invocation.clone()
    };
    if let Some(empty) = call
        .vm()
        .view_find_view_by_id(&find_empty)
        .filter(|view| !matches!(view, DexValue::Null))
    {
        call.write_field(&list, &adapter_view_empty_view_field(), empty);
    }
    let set_adapter = DexInvocation {
        arguments: smallvec::smallvec![list.clone(), adapter.clone()],
        ..invocation.clone()
    };
    call.vm()
        .bind_adapter_view(&set_adapter, &list, adapter, call.depth() + 1)?;
    let listener = call.alloc_object(ITEM_CLICK_LISTENER);
    Ok(call
        .vm()
        .set_list_activity_item_click_listener(&list, listener, activity)
        .then_some(DexExecutionResult::Void))
}

fn get_list_adapter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(activity) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.read_field(&activity, &adapter_field())
            .unwrap_or(DexValue::Null),
    )))
}
