use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: libcore PriorityBlockingQueue.java#PriorityBlockingQueue
// cite: libcore LinkedBlockingQueue.java#LinkedBlockingQueue
// cite: libcore SynchronousQueue.java#SynchronousQueue
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/SynchronousQueue;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &["Ljava/util/Queue;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: synchronous_queue_init,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/PriorityBlockingQueue;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &["Ljava/util/Queue;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: queue_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: queue_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(ILjava/util/Comparator;)V",
                handler: priority_queue_init_with_comparator,
            },
            MethodSpec {
                name: "add",
                proto: "(Ljava/lang/Object;)Z",
                handler: priority_queue_add,
            },
            MethodSpec {
                name: "offer",
                proto: "(Ljava/lang/Object;)Z",
                handler: priority_queue_add,
            },
            MethodSpec {
                name: "poll",
                proto: "()Ljava/lang/Object;",
                handler: priority_blocking_queue_poll,
            },
            MethodSpec {
                name: "peek",
                proto: "()Ljava/lang/Object;",
                handler: priority_blocking_queue_peek,
            },
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: queue_size,
            },
            MethodSpec {
                name: "isEmpty",
                proto: "()Z",
                handler: queue_is_empty,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/LinkedBlockingQueue;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &["Ljava/util/Queue;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: queue_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: queue_init,
            },
            MethodSpec {
                name: "add",
                proto: "(Ljava/lang/Object;)Z",
                handler: queue_add,
            },
            MethodSpec {
                name: "offer",
                proto: "(Ljava/lang/Object;)Z",
                handler: queue_add,
            },
            MethodSpec {
                name: "put",
                proto: "(Ljava/lang/Object;)V",
                handler: queue_put,
            },
            MethodSpec {
                name: "poll",
                proto: "()Ljava/lang/Object;",
                handler: queue_poll,
            },
            MethodSpec {
                name: "peek",
                proto: "()Ljava/lang/Object;",
                handler: queue_peek,
            },
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: queue_size,
            },
            MethodSpec {
                name: "isEmpty",
                proto: "()Z",
                handler: queue_is_empty,
            },
        ],
    },
];

fn synchronous_queue_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn queue_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.collections_mut().list_entries.entry(key).or_default();
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore PriorityBlockingQueue.java#PriorityBlockingQueue
fn priority_queue_init_with_comparator(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _capacity, comparator]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let comparator = comparator.clone();
    let mut collections = call.collections_mut();
    collections.list_entries.entry(key.clone()).or_default();
    if !matches!(comparator, DexValue::Null | DexValue::Int(0)) {
        collections.tree_set_comparators.insert(key, comparator);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore PriorityBlockingQueue.java#offer
fn priority_queue_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, item]) = call.args() else {
        return Ok(None);
    };
    if matches!(item, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let key = call.value_identity_key(receiver);
    let item = item.clone();
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .push(item);
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: libcore PriorityBlockingQueue.java#poll
fn priority_blocking_queue_poll(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let depth = call.depth() + 1;
    let item = call.vm().priority_queue_poll(&receiver, depth)?;
    Ok(Some(DexExecutionResult::Value(item)))
}

// cite: libcore PriorityBlockingQueue.java#peek
fn priority_blocking_queue_peek(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let depth = call.depth() + 1;
    let item = call.vm().priority_queue_peek(&receiver, depth)?;
    Ok(Some(DexExecutionResult::Value(item)))
}

fn queue_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, item]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let item = item.clone();
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .push(item);
    Ok(Some(DexExecutionResult::Int(1)))
}

fn queue_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let _ = queue_add(call)?;
    Ok(Some(DexExecutionResult::Void))
}

fn queue_poll(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let item = call
        .collections_mut()
        .list_entries
        .get_mut(&key)
        .and_then(|v| {
            if v.is_empty() {
                None
            } else {
                Some(v.remove(0))
            }
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(item)))
}

fn queue_peek(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let item = call
        .collections()
        .list_entries
        .get(&key)
        .and_then(|v| v.first().cloned())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(item)))
}

fn queue_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let len = call
        .collections()
        .list_entries
        .get(&key)
        .map_or(0, Vec::len) as i32;
    Ok(Some(DexExecutionResult::Int(len)))
}

fn queue_is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let empty = call
        .collections()
        .list_entries
        .get(&key)
        .is_none_or(Vec::is_empty);
    Ok(Some(DexExecutionResult::Int(i32::from(empty))))
}
