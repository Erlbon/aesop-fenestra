use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base SparseArray.java#SparseArray
// cite: frameworks-base SparseLongArray.java#SparseLongArray
// cite: frameworks-base SparseBooleanArray.java#SparseBooleanArray
// cite: frameworks-base SparseIntArray.java#SparseIntArray
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/util/SparseArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SparseArray.java#SparseArray
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init,
            },
            // cite: frameworks-base SparseArray.java#size
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: size,
            },
            // cite: frameworks-base SparseArray.java#put, append
            MethodSpec {
                name: "put",
                proto: "(ILjava/lang/Object;)V",
                handler: put_object,
            },
            MethodSpec {
                name: "append",
                proto: "(ILjava/lang/Object;)V",
                handler: put_object,
            },
            // cite: frameworks-base SparseArray.java#get
            MethodSpec {
                name: "get",
                proto: "(I)Ljava/lang/Object;",
                handler: get_object,
            },
            MethodSpec {
                name: "get",
                proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
                handler: get_object_default,
            },
            // cite: frameworks-base SparseArray.java#remove, delete
            MethodSpec {
                name: "remove",
                proto: "(I)V",
                handler: remove,
            },
            MethodSpec {
                name: "delete",
                proto: "(I)V",
                handler: remove,
            },
            // cite: frameworks-base SparseArray.java#removeAt
            MethodSpec {
                name: "removeAt",
                proto: "(I)V",
                handler: remove_at,
            },
            // cite: frameworks-base SparseArray.java#clear
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: clear,
            },
            // cite: frameworks-base SparseArray.java#valueAt
            MethodSpec {
                name: "valueAt",
                proto: "(I)Ljava/lang/Object;",
                handler: value_at_object,
            },
            // cite: frameworks-base SparseArray.java#keyAt
            MethodSpec {
                name: "keyAt",
                proto: "(I)I",
                handler: key_at,
            },
            // cite: frameworks-base SparseArray.java#contentEquals
            MethodSpec {
                name: "contentEquals",
                proto: "(Landroid/util/SparseArray;)Z",
                handler: content_equals,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/util/SparseLongArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SparseLongArray.java#SparseLongArray
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init,
            },
            // cite: frameworks-base SparseLongArray.java#size
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: size,
            },
            // cite: frameworks-base SparseLongArray.java#put, append
            MethodSpec {
                name: "put",
                proto: "(IJ)V",
                handler: put_long,
            },
            MethodSpec {
                name: "append",
                proto: "(IJ)V",
                handler: put_long,
            },
            // cite: frameworks-base SparseLongArray.java#get
            MethodSpec {
                name: "get",
                proto: "(I)J",
                handler: get_long,
            },
            MethodSpec {
                name: "get",
                proto: "(IJ)J",
                handler: get_long,
            },
            // cite: frameworks-base SparseLongArray.java#delete
            MethodSpec {
                name: "remove",
                proto: "(I)V",
                handler: remove,
            },
            MethodSpec {
                name: "delete",
                proto: "(I)V",
                handler: remove,
            },
            // cite: frameworks-base SparseLongArray.java#removeAt
            MethodSpec {
                name: "removeAt",
                proto: "(I)V",
                handler: remove_at,
            },
            // cite: frameworks-base SparseLongArray.java#clear
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: clear,
            },
            // cite: frameworks-base SparseLongArray.java#valueAt
            MethodSpec {
                name: "valueAt",
                proto: "(I)J",
                handler: value_at_long,
            },
            // cite: frameworks-base SparseLongArray.java#keyAt
            MethodSpec {
                name: "keyAt",
                proto: "(I)I",
                handler: key_at,
            },
            // cite: frameworks-base SparseLongArray.java#indexOfKey
            MethodSpec {
                name: "indexOfKey",
                proto: "(I)I",
                handler: index_of_key,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/util/SparseBooleanArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SparseBooleanArray.java#SparseBooleanArray
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init,
            },
            // cite: frameworks-base SparseBooleanArray.java#size
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: size,
            },
            // cite: frameworks-base SparseBooleanArray.java#put, append
            MethodSpec {
                name: "put",
                proto: "(IZ)V",
                handler: put_boolean,
            },
            MethodSpec {
                name: "append",
                proto: "(IZ)V",
                handler: put_boolean,
            },
            // cite: frameworks-base SparseBooleanArray.java#get
            MethodSpec {
                name: "get",
                proto: "(I)Z",
                handler: get_boolean,
            },
            MethodSpec {
                name: "get",
                proto: "(IZ)Z",
                handler: get_boolean,
            },
            // cite: frameworks-base SparseBooleanArray.java#delete
            MethodSpec {
                name: "remove",
                proto: "(I)V",
                handler: remove,
            },
            MethodSpec {
                name: "delete",
                proto: "(I)V",
                handler: remove,
            },
            // cite: frameworks-base SparseBooleanArray.java#removeAt
            MethodSpec {
                name: "removeAt",
                proto: "(I)V",
                handler: remove_at,
            },
            // cite: frameworks-base SparseBooleanArray.java#clear
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: clear,
            },
            // cite: frameworks-base SparseBooleanArray.java#valueAt
            MethodSpec {
                name: "valueAt",
                proto: "(I)Z",
                handler: value_at_boolean,
            },
            // cite: frameworks-base SparseBooleanArray.java#clone
            MethodSpec {
                name: "clone",
                proto: "()Landroid/util/SparseBooleanArray;",
                handler: clone_boolean,
            },
            // cite: frameworks-base SparseBooleanArray.java#keyAt
            MethodSpec {
                name: "keyAt",
                proto: "(I)I",
                handler: key_at,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/util/SparseIntArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SparseIntArray.java#SparseIntArray
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init,
            },
            // cite: frameworks-base SparseIntArray.java#size
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: size,
            },
            // cite: frameworks-base SparseIntArray.java#put, append
            MethodSpec {
                name: "put",
                proto: "(II)V",
                handler: put_int,
            },
            MethodSpec {
                name: "append",
                proto: "(II)V",
                handler: put_int,
            },
            // cite: frameworks-base SparseIntArray.java#get
            MethodSpec {
                name: "get",
                proto: "(I)I",
                handler: get_int,
            },
            MethodSpec {
                name: "get",
                proto: "(II)I",
                handler: get_int_default,
            },
            // cite: frameworks-base SparseIntArray.java#delete
            MethodSpec {
                name: "delete",
                proto: "(I)V",
                handler: remove,
            },
            MethodSpec {
                name: "removeAt",
                proto: "(I)V",
                handler: remove_at,
            },
            // cite: frameworks-base SparseIntArray.java#clear
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: clear,
            },
            // cite: frameworks-base SparseIntArray.java#keyAt, valueAt, indexOfKey, indexOfValue
            MethodSpec {
                name: "keyAt",
                proto: "(I)I",
                handler: key_at,
            },
            MethodSpec {
                name: "valueAt",
                proto: "(I)I",
                handler: value_at_int,
            },
            MethodSpec {
                name: "indexOfKey",
                proto: "(I)I",
                handler: index_of_key,
            },
            MethodSpec {
                name: "indexOfValue",
                proto: "(I)I",
                handler: index_of_int_value,
            },
        ],
    },
];

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_sparse_array(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_size(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base SparseArray.java#contentEquals
// cite: libcore Objects.java#equals
fn content_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, other]) = call.args() else {
        return Ok(None);
    };
    if matches!(other, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let sorted_entries = |array: &DexValue| {
        let collections = call.vm().framework().collections.borrow();
        let mut entries = collections
            .sparse_array_entries
            .get_value(array)
            .cloned()
            .unwrap_or_default();
        entries.sort_by_key(|(key, _)| *key);
        entries
    };
    let (entries, other_entries) = (sorted_entries(array), sorted_entries(other));
    if entries.len() != other_entries.len() {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    for ((key, value), (other_key, other_value)) in entries.into_iter().zip(other_entries) {
        if key != other_key {
            return Ok(Some(DexExecutionResult::Int(0)));
        }
        let equal = call.vm().call_java_static(
            "Ljava/util/Objects;",
            "equals",
            &["Ljava/lang/Object;", "Ljava/lang/Object;"],
            "Z",
            &[value, other_value],
            call.depth(),
        )?;
        if equal != DexValue::Int(1) {
            return Ok(Some(DexExecutionResult::Int(0)));
        }
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn put_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_put(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_get(invocation, None)
        .map(DexExecutionResult::Value))
}

fn get_object_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let default_value = invocation.arguments.get(2).cloned();
    Ok(call
        .vm()
        .sparse_array_get(invocation, default_value)
        .map(DexExecutionResult::Value))
}

fn remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_remove(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_remove_at(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_clear(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn value_at_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_value_at(invocation)
        .map(DexExecutionResult::Value))
}

fn key_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_key_at(invocation)
        .map(DexExecutionResult::Int))
}

fn index_of_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_array_index_of_key(invocation)
        .map(DexExecutionResult::Int))
}

fn put_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_long_array_put(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_long_array_get(invocation, 0)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn value_at_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_long_array_value_at(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn put_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_boolean_array_put(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_boolean_array_get(invocation, 0)
        .map(DexExecutionResult::Int))
}

fn value_at_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .sparse_boolean_array_value_at(invocation)
        .map(DexExecutionResult::Int))
}

// cite: frameworks-base SparseIntArray.java#put, append
fn put_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(key), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let id = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let entries = collections.sparse_array_entries.entry(id).or_default();
    match entries.binary_search_by_key(key, |(k, _)| *k) {
        Ok(idx) => entries[idx].1 = DexValue::Int(*value),
        Err(idx) => entries.insert(idx, (*key, DexValue::Int(*value))),
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base SparseIntArray.java#get
fn get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(key)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let id = call.value_identity_key(receiver);
    let value = call
        .collections()
        .sparse_array_entries
        .get(&id)
        .and_then(|entries| {
            entries
                .binary_search_by_key(key, |(k, _)| *k)
                .ok()
                .and_then(|idx| match entries[idx].1 {
                    DexValue::Int(v) => Some(v),
                    _ => None,
                })
        })
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base SparseIntArray.java#get
fn get_int_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(key), DexValue::Int(default_value)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let id = call.value_identity_key(receiver);
    let value = call
        .collections()
        .sparse_array_entries
        .get(&id)
        .and_then(|entries| {
            entries
                .binary_search_by_key(key, |(k, _)| *k)
                .ok()
                .and_then(|idx| match entries[idx].1 {
                    DexValue::Int(v) => Some(v),
                    _ => None,
                })
        })
        .unwrap_or(*default_value);
    Ok(Some(DexExecutionResult::Int(value)))
}

// cite: frameworks-base SparseIntArray.java#valueAt
fn value_at_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let Ok(idx) = usize::try_from(*index) else {
        return Ok(None);
    };
    let id = call.value_identity_key(receiver);
    let value = call
        .collections()
        .sparse_array_entries
        .get(&id)
        .and_then(|entries| entries.get(idx))
        .and_then(|(_, v)| match v {
            DexValue::Int(v) => Some(*v),
            _ => None,
        });
    Ok(value.map(DexExecutionResult::Int))
}

// cite: frameworks-base SparseIntArray.java#indexOfValue
fn index_of_int_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(target)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let id = call.value_identity_key(receiver);
    let found = call
        .collections()
        .sparse_array_entries
        .get(&id)
        .and_then(|entries| {
            entries
                .iter()
                .position(|(_, v)| matches!(v, DexValue::Int(n) if n == target))
        })
        .map(|idx| idx as i32)
        .unwrap_or(-1);
    Ok(Some(DexExecutionResult::Int(found)))
}

fn clone_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([source]) = call.args() else {
        return Ok(None);
    };
    let copy = call.alloc_object("Landroid/util/SparseBooleanArray;");
    let mut collections = call.collections_mut();
    let entries = collections
        .sparse_array_entries
        .get(&call.value_identity_key(source))
        .cloned()
        .unwrap_or_default();
    collections
        .sparse_array_entries
        .insert(call.value_identity_key(&copy), entries);
    drop(collections);
    Ok(Some(DexExecutionResult::Value(copy)))
}
