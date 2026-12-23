use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base Filterable.java#Filterable
// cite: frameworks-base ThemedSpinnerAdapter.java#ThemedSpinnerAdapter
// cite: frameworks-base ArrayAdapter.java#ArrayAdapter, getCount, getItem, getPosition, getItemId, getView, getDropDownView, setDropDownViewResource, getContext, add, clear
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/Filterable;",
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
        descriptor: "Landroid/widget/ThemedSpinnerAdapter;",
        superclass: None,
        interfaces: &["Landroid/widget/SpinnerAdapter;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/widget/ArrayAdapter;",
        superclass: Some("Landroid/widget/BaseAdapter;"),
        interfaces: &[
            "Landroid/widget/Filterable;",
            "Landroid/widget/ThemedSpinnerAdapter;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base ArrayAdapter.java#ArrayAdapter
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;I)V",
                handler: init_ctx_res,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;II)V",
                handler: init_ctx_res_field,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;I[Ljava/lang/Object;)V",
                handler: init_ctx_res_array,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;II[Ljava/lang/Object;)V",
                handler: init_ctx_res_field_array,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;ILjava/util/List;)V",
                handler: init_ctx_res_list,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;IILjava/util/List;)V",
                handler: init_ctx_res_field_list,
            },
            // cite: frameworks-base ArrayAdapter.java#getCount
            MethodSpec {
                name: "getCount",
                proto: "()I",
                handler: get_count,
            },
            // cite: frameworks-base ArrayAdapter.java#getItem
            MethodSpec {
                name: "getItem",
                proto: "(I)Ljava/lang/Object;",
                handler: get_item,
            },
            // cite: frameworks-base ArrayAdapter.java#getPosition
            MethodSpec {
                name: "getPosition",
                proto: "(Ljava/lang/Object;)I",
                handler: get_position,
            },
            // cite: frameworks-base ArrayAdapter.java#getItemId
            MethodSpec {
                name: "getItemId",
                proto: "(I)J",
                handler: get_item_id,
            },
            // cite: frameworks-base ArrayAdapter.java#getView
            MethodSpec {
                name: "getView",
                proto: "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;",
                handler: get_view,
            },
            // cite: frameworks-base ArrayAdapter.java#getDropDownView
            MethodSpec {
                name: "getDropDownView",
                proto: "(ILandroid/view/View;Landroid/view/ViewGroup;)Landroid/view/View;",
                handler: get_drop_down_view,
            },
            // cite: frameworks-base ArrayAdapter.java#setDropDownViewResource
            MethodSpec {
                name: "setDropDownViewResource",
                proto: "(I)V",
                handler: set_drop_down_view_resource,
            },
            // cite: frameworks-base ArrayAdapter.java#getContext
            MethodSpec {
                name: "getContext",
                proto: "()Landroid/content/Context;",
                handler: get_context,
            },
            // cite: frameworks-base ArrayAdapter.java#add
            MethodSpec {
                name: "add",
                proto: "(Ljava/lang/Object;)V",
                handler: add_item,
            },
            // cite: frameworks-base ArrayAdapter.java#clear
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: clear_items,
            },
        ],
    },
];

fn aa_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/ArrayAdapter;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn store_array_adapter_fields(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    context: DexValue,
    resource: i32,
    field_id: i32,
    objects_list: DexValue,
) {
    call.write_field(
        receiver,
        &aa_field("mContext", "Landroid/content/Context;"),
        context,
    );
    call.write_field(
        receiver,
        &aa_field("mResource", "I"),
        DexValue::Int(resource),
    );
    call.write_field(
        receiver,
        &aa_field("mDropDownResource", "I"),
        DexValue::Int(resource),
    );
    call.write_field(
        receiver,
        &aa_field("mFieldId", "I"),
        DexValue::Int(field_id),
    );
    call.write_field(
        receiver,
        &aa_field("mObjects", "Ljava/util/List;"),
        objects_list,
    );
}

fn new_backing_list(call: &mut FrameworkCall<'_>, initial: Vec<DexValue>) -> DexValue {
    let list = call.alloc_object("Ljava/util/ArrayList;");
    call.collections_mut()
        .list_entries
        .insert_value(&list, initial);
    list
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter
fn init_ctx_res(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::Int(resource)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, context, resource) = (receiver.clone(), context.clone(), *resource);
    let list = new_backing_list(call, Vec::new());
    store_array_adapter_fields(call, &receiver, context, resource, 0, list);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter
fn init_ctx_res_field(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::Int(resource), DexValue::Int(field_id)]) = call.args()
    else {
        return Ok(None);
    };
    let (receiver, context, resource, field_id) =
        (receiver.clone(), context.clone(), *resource, *field_id);
    let list = new_backing_list(call, Vec::new());
    store_array_adapter_fields(call, &receiver, context, resource, field_id, list);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter
fn init_ctx_res_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::Int(resource), objects]) = call.args() else {
        return Ok(None);
    };
    let (receiver, context, resource, objects) = (
        receiver.clone(),
        context.clone(),
        *resource,
        objects.clone(),
    );
    let items = call.vm().array_to_vec(&objects).unwrap_or_default();
    let list = new_backing_list(call, items);
    store_array_adapter_fields(call, &receiver, context, resource, 0, list);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter
fn init_ctx_res_field_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::Int(resource), DexValue::Int(field_id), objects]) =
        call.args()
    else {
        return Ok(None);
    };
    let (receiver, context, resource, field_id, objects) = (
        receiver.clone(),
        context.clone(),
        *resource,
        *field_id,
        objects.clone(),
    );
    let items = call.vm().array_to_vec(&objects).unwrap_or_default();
    let list = new_backing_list(call, items);
    store_array_adapter_fields(call, &receiver, context, resource, field_id, list);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter
fn init_ctx_res_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::Int(resource), objects]) = call.args() else {
        return Ok(None);
    };
    let (receiver, context, resource, objects) = (
        receiver.clone(),
        context.clone(),
        *resource,
        objects.clone(),
    );
    store_array_adapter_fields(call, &receiver, context, resource, 0, objects);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#ArrayAdapter
fn init_ctx_res_field_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::Int(resource), DexValue::Int(field_id), objects]) =
        call.args()
    else {
        return Ok(None);
    };
    let (receiver, context, resource, field_id, objects) = (
        receiver.clone(),
        context.clone(),
        *resource,
        *field_id,
        objects.clone(),
    );
    store_array_adapter_fields(call, &receiver, context, resource, field_id, objects);
    Ok(Some(DexExecutionResult::Void))
}

fn objects_list_value(call: &FrameworkCall<'_>, receiver: &DexValue) -> Option<DexValue> {
    call.read_field(receiver, &aa_field("mObjects", "Ljava/util/List;"))
        .filter(|value| !matches!(value, DexValue::Null | DexValue::Int(0)))
}

// cite: frameworks-base ArrayAdapter.java#getCount
fn get_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let Some(list) = objects_list_value(call, receiver) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let len = call
        .collections()
        .list_entries
        .get_value(&list)
        .map_or(0, Vec::len);
    Ok(Some(DexExecutionResult::Int(len as i32)))
}

// cite: frameworks-base ArrayAdapter.java#getItem
fn get_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(position)]) = call.args() else {
        return Ok(None);
    };
    let Ok(index) = usize::try_from(*position) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let Some(list) = objects_list_value(call, receiver) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        )));
    };
    let item = call
        .collections()
        .list_entries
        .get_value(&list)
        .and_then(|entries| entries.get(index).cloned());
    match item {
        Some(value) => Ok(Some(DexExecutionResult::Value(value))),
        None => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"),
        ))),
    }
}

// cite: frameworks-base ArrayAdapter.java#getPosition
fn get_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, item]) = call.args() else {
        return Ok(None);
    };
    let (receiver, item) = (receiver.clone(), item.clone());
    let Some(list) = objects_list_value(call, &receiver) else {
        return Ok(Some(DexExecutionResult::Int(-1)));
    };
    let entries = call
        .collections()
        .list_entries
        .get_value(&list)
        .cloned()
        .unwrap_or_default();
    for (idx, candidate) in entries.iter().enumerate() {
        if call
            .vm()
            .runtime_values_equal(candidate, &item, call.depth() + 1, true)?
        {
            return Ok(Some(DexExecutionResult::Int(idx as i32)));
        }
    }
    Ok(Some(DexExecutionResult::Int(-1)))
}

// cite: frameworks-base ArrayAdapter.java#getItemId
fn get_item_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, DexValue::Int(position)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(i64::from(
        *position,
    )))))
}

// cite: frameworks-base ArrayAdapter.java#getView, createViewFromResource
fn get_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    create_view_from_resource(call, "mResource")
}

// cite: frameworks-base ArrayAdapter.java#getDropDownView, createViewFromResource
fn get_drop_down_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    create_view_from_resource(call, "mDropDownResource")
}

fn create_view_from_resource(
    call: &mut FrameworkCall<'_>,
    resource_field_name: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some([receiver, DexValue::Int(position), convert_view, parent]) = call.args() else {
        return Ok(None);
    };
    let (receiver, position, convert_view, parent) = (
        receiver.clone(),
        *position,
        convert_view.clone(),
        parent.clone(),
    );
    let resource_id = match call.read_field(&receiver, &aa_field(resource_field_name, "I")) {
        Some(DexValue::Int(id)) => id,
        _ => return Ok(None),
    };
    let field_id = match call.read_field(&receiver, &aa_field("mFieldId", "I")) {
        Some(DexValue::Int(id)) => id,
        _ => 0,
    };
    let view = if matches!(convert_view, DexValue::Null | DexValue::Int(0)) {
        let inflater = DexValue::Reference(Rc::from("Landroid/view/LayoutInflater;.bootstrap"));
        let inflate_inv = DexInvocation {
            arguments: smallvec::smallvec![
                inflater,
                DexValue::Int(resource_id),
                parent,
                DexValue::Int(0),
            ],
            ..invocation.clone()
        };
        call.vm()
            .layout_inflater_inflate_and_finish(&inflate_inv, 4, call.depth() + 1)?
    } else {
        convert_view
    };

    let text_view = if field_id == 0 {
        view.clone()
    } else {
        let find_inv = DexInvocation {
            arguments: smallvec::smallvec![view.clone(), DexValue::Int(field_id)],
            ..invocation.clone()
        };
        match call.vm().view_find_view_by_id(&find_inv) {
            Some(found) if !matches!(found, DexValue::Null | DexValue::Int(0)) => found,
            _ => view.clone(),
        }
    };

    let item = objects_list_value(call, &receiver).and_then(|list| {
        usize::try_from(position).ok().and_then(|idx| {
            call.collections()
                .list_entries
                .get_value(&list)
                .and_then(|entries| entries.get(idx).cloned())
        })
    });
    let text = match item {
        None | Some(DexValue::Null) | Some(DexValue::Int(0)) => String::new(),
        Some(value) => match call.vm().char_sequence_text(&value) {
            Some(s) => s,
            None => call.vm().string_value_of_object(&value, call.depth() + 1)?,
        },
    };
    crate::input_dispatcher::write_view_text_string(call.vm(), &text_view, &text);

    Ok(Some(DexExecutionResult::Value(view)))
}

// cite: frameworks-base ArrayAdapter.java#setDropDownViewResource
fn set_drop_down_view_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(resource)]) = call.args() else {
        return Ok(None);
    };
    let (receiver, resource) = (receiver.clone(), *resource);
    call.write_field(
        &receiver,
        &aa_field("mDropDownResource", "I"),
        DexValue::Int(resource),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#getContext
fn get_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let ctx = call
        .read_field(receiver, &aa_field("mContext", "Landroid/content/Context;"))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(ctx)))
}

// cite: frameworks-base ArrayAdapter.java#add, mNotifyOnChange
fn add_item(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, item]) = call.args() else {
        return Ok(None);
    };
    let (receiver, item) = (receiver.clone(), item.clone());
    if let Some(list) = objects_list_value(call, &receiver) {
        call.collections_mut()
            .list_entries
            .entry_or_default_value(&list)
            .push(item);
        call.vm()
            .notify_adapter_changed(&receiver, call.depth() + 1)?;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ArrayAdapter.java#clear, mNotifyOnChange
fn clear_items(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if let Some(list) = objects_list_value(call, &receiver) {
        if let Some(entries) = call.collections_mut().list_entries.get_value_mut(&list) {
            entries.clear();
        }
        call.vm()
            .notify_adapter_changed(&receiver, call.depth() + 1)?;
    }
    Ok(Some(DexExecutionResult::Void))
}
