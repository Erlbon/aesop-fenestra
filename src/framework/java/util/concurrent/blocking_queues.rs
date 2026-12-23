use std::time::{Duration, Instant};

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::host_wait::{current_thread_key, drive, Attempt, Driven};
use crate::framework::java::util::concurrent::time_unit::duration_to_nanos;
use crate::framework::state::PendingOp;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const BLOCKING_QUEUE: &str = "Ljava/util/concurrent/BlockingQueue;";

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
        descriptor: BLOCKING_QUEUE,
        superclass: None,
        interfaces: &["Ljava/util/Queue;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: BLOCKING_QUEUE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/BlockingDeque;",
        superclass: None,
        interfaces: &[BLOCKING_QUEUE, "Ljava/util/Deque;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore ArrayBlockingQueue.java#ArrayBlockingQueue
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ArrayBlockingQueue;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &[BLOCKING_QUEUE],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LINKED_QUEUE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/LinkedBlockingQueue;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &[BLOCKING_QUEUE],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LINKED_QUEUE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/LinkedBlockingDeque;",
        superclass: Some("Ljava/util/AbstractQueue;"),
        interfaces: &["Ljava/util/concurrent/BlockingDeque;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LINKED_QUEUE_METHODS,
    },
];

// cite: libcore BlockingQueue.java#put, take, offer, poll, drainTo
const BLOCKING_QUEUE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;)V",
        handler: queue_put,
    },
    MethodSpec {
        name: "take",
        proto: "()Ljava/lang/Object;",
        handler: queue_take,
    },
    MethodSpec {
        name: "offer",
        proto: "(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Z",
        handler: queue_offer_timed,
    },
    MethodSpec {
        name: "poll",
        proto: "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;",
        handler: queue_poll_timed,
    },
    MethodSpec {
        name: "drainTo",
        proto: "(Ljava/util/Collection;)I",
        handler: queue_drain_to,
    },
    MethodSpec {
        name: "drainTo",
        proto: "(Ljava/util/Collection;I)I",
        handler: queue_drain_to,
    },
];

// cite: libcore LinkedBlockingDeque.java#LinkedBlockingDeque, clear, drainTo
const LINKED_QUEUE_METHODS: &[MethodSpec] = &[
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
    MethodSpec {
        name: "poll",
        proto: "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;",
        handler: queue_poll_timed,
    },
    MethodSpec {
        name: "take",
        proto: "()Ljava/lang/Object;",
        handler: queue_take,
    },
    MethodSpec {
        name: "offer",
        proto: "(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Z",
        handler: queue_offer_timed,
    },
    MethodSpec {
        name: "clear",
        proto: "()V",
        handler: queue_clear,
    },
    MethodSpec {
        name: "drainTo",
        proto: "(Ljava/util/Collection;)I",
        handler: queue_drain_to,
    },
    MethodSpec {
        name: "drainTo",
        proto: "(Ljava/util/Collection;I)I",
        handler: queue_drain_to,
    },
];

// cite: libcore LinkedBlockingQueue.java#poll, take
fn queue_poll_timed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (receiver, amount, unit) = match call.args() {
        Some([receiver, DexValue::Long(low), DexValue::Long(high), unit]) if low == high => {
            (receiver, *low, unit)
        }
        Some([receiver, DexValue::Long(amount), unit]) => (receiver, *amount, unit),
        _ => return Ok(None),
    };
    let timeout = Duration::from_nanos(u64::try_from(duration_to_nanos(amount, unit)).unwrap_or(0));
    wait_for_item(call, receiver, Some(timeout))
}

fn queue_take(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    wait_for_item(call, receiver, None)
}

fn wait_for_item(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    timeout: Option<Duration>,
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    let wait_key = format!("queue-wait:{key}:{}", current_thread_key(call));
    let driven = drive(call, || {
        let front = {
            let mut collections = call.collections_mut();
            collections
                .list_entries
                .get_mut(&key)
                .filter(|items| !items.is_empty())
                .map(|items| items.remove(0))
        };
        if let Some(item) = front {
            call.io_net_mut().pending_ops.remove(&wait_key);
            return Ok(Attempt::Ready(item));
        }
        let Some(timeout) = timeout else {
            return Ok(Attempt::WouldBlock);
        };
        let mut io_net = call.io_net_mut();
        let since = match io_net.pending_ops.get(&wait_key) {
            Some(PendingOp::QueueWait { since }) => *since,
            _ => {
                let now = Instant::now();
                io_net
                    .pending_ops
                    .insert(wait_key.clone(), PendingOp::QueueWait { since: now });
                now
            }
        };
        if since.elapsed() >= timeout {
            io_net.pending_ops.remove(&wait_key);
            return Ok(Attempt::Ready(DexValue::Null));
        }
        Ok(Attempt::WouldBlock)
    })?;
    Ok(Some(match driven {
        Driven::Ready(item) => DexExecutionResult::Value(item),
        Driven::Parked(parked) => parked,
    }))
}

fn queue_offer_timed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(item) = call.arg(1) else {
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

fn queue_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.collections_mut()
        .list_entries
        .entry(key)
        .or_default()
        .clear();
    Ok(Some(DexExecutionResult::Void))
}

fn queue_drain_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (receiver, target, limit) = match call.args() {
        Some([receiver, target]) => (receiver, target, i32::MAX),
        Some([receiver, target, DexValue::Int(limit)]) => (receiver, target, *limit),
        _ => return Ok(None),
    };
    let queue_key = call.value_identity_key(receiver);
    let target_key = call.value_identity_key(target);
    if queue_key == target_key {
        return Ok(Some(crate::framework::java::net::errors::throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "",
        )));
    }
    let mut collections = call.collections_mut();
    if !collections.list_entries.contains_key(&target_key) {
        return Ok(None);
    }
    let queue = collections.list_entries.entry(queue_key).or_default();
    let taken: Vec<DexValue> = queue
        .drain(..queue.len().min(usize::try_from(limit).unwrap_or(0)))
        .collect();
    let count = taken.len() as i32;
    collections
        .list_entries
        .entry(target_key)
        .or_default()
        .extend(taken);
    Ok(Some(DexExecutionResult::Int(count)))
}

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
