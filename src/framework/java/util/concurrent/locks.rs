use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::framework::java::lang::core_impl::thread_field;
use crate::framework::java::lang::thread::{
    current_thread_is_interrupted, park_current_thread, thread_get_id,
};
use crate::framework::java::util::concurrent::time_unit::duration_to_nanos;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const MAIN_GUEST_THREAD_REF: &str = "Ljava/lang/Thread;:main";

const CONDITION_METHODS: &[MethodSpec] = &[
    // cite: libcore Condition.java#await, awaitUninterruptibly, awaitNanos, signal, signalAll
    MethodSpec {
        name: "await",
        proto: "()V",
        handler: condition_await,
    },
    MethodSpec {
        name: "awaitUninterruptibly",
        proto: "()V",
        handler: condition_await,
    },
    MethodSpec {
        name: "awaitNanos",
        proto: "(J)J",
        handler: condition_await_nanos,
    },
    MethodSpec {
        name: "await",
        proto: "(JLjava/util/concurrent/TimeUnit;)Z",
        handler: condition_await_time_unit,
    },
    MethodSpec {
        name: "signal",
        proto: "()V",
        handler: condition_signal,
    },
    MethodSpec {
        name: "signalAll",
        proto: "()V",
        handler: condition_signal_all,
    },
];

const LOCK_METHODS: &[MethodSpec] = &[
    // cite: libcore Lock.java#lock, lockInterruptibly, unlock, tryLock, newCondition
    MethodSpec {
        name: "lock",
        proto: "()V",
        handler: noop_void,
    },
    MethodSpec {
        name: "lockInterruptibly",
        proto: "()V",
        handler: noop_void,
    },
    MethodSpec {
        name: "unlock",
        proto: "()V",
        handler: noop_void,
    },
    MethodSpec {
        name: "tryLock",
        proto: "()Z",
        handler: return_one,
    },
    MethodSpec {
        name: "tryLock",
        proto: "(JLjava/util/concurrent/TimeUnit;)Z",
        handler: return_one,
    },
    MethodSpec {
        name: "newCondition",
        proto: "()Ljava/util/concurrent/locks/Condition;",
        handler: new_condition,
    },
];

// cite: libcore Lock.java#Lock, newCondition
// cite: libcore ReadWriteLock.java#ReadWriteLock, readLock, writeLock
// cite: libcore Condition.java#Condition
// cite: libcore AbstractQueuedSynchronizer.java#ConditionObject
// cite: libcore ReentrantLock.java#ReentrantLock, newCondition
// cite: libcore ReentrantReadWriteLock.java#ReentrantReadWriteLock, ReadLock, WriteLock
// cite: libcore LockSupport.java#LockSupport
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/Condition;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONDITION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/AbstractQueuedSynchronizer$ConditionObject;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/util/concurrent/locks/Condition;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONDITION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/Lock;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LOCK_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/ReadWriteLock;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ReadWriteLock.java#readLock, writeLock
            MethodSpec {
                name: "readLock",
                proto: "()Ljava/util/concurrent/locks/Lock;",
                handler: rw_read_lock,
            },
            MethodSpec {
                name: "writeLock",
                proto: "()Ljava/util/concurrent/locks/Lock;",
                handler: rw_write_lock,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/util/concurrent/locks/Lock;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LOCK_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/util/concurrent/locks/Lock;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: LOCK_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/util/concurrent/locks/ReadWriteLock;",
            "Ljava/io/Serializable;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ReentrantReadWriteLock.java#ReentrantReadWriteLock, readLock, writeLock
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "readLock",
                proto: "()Ljava/util/concurrent/locks/Lock;",
                handler: rw_read_lock,
            },
            MethodSpec {
                name: "readLock",
                proto: "()Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;",
                handler: rw_read_lock,
            },
            MethodSpec {
                name: "writeLock",
                proto: "()Ljava/util/concurrent/locks/Lock;",
                handler: rw_write_lock,
            },
            MethodSpec {
                name: "writeLock",
                proto: "()Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;",
                handler: rw_write_lock,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/ReentrantLock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/io/Serializable;",
            "Ljava/util/concurrent/locks/Lock;",
        ],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ReentrantLock.java#ReentrantLock, lock, unlock, tryLock, newCondition
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "lock",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "unlock",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "tryLock",
                proto: "()Z",
                handler: return_one,
            },
            MethodSpec {
                name: "newCondition",
                proto: "()Ljava/util/concurrent/locks/Condition;",
                handler: new_condition,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/locks/LockSupport;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore LockSupport.java#park, parkUntil, setCurrentBlocker, getThreadId
            MethodSpec {
                name: "park",
                proto: "()V",
                handler: park,
            },
            MethodSpec {
                name: "park",
                proto: "(Ljava/lang/Object;)V",
                handler: park,
            },
            MethodSpec {
                name: "parkUntil",
                proto: "(J)V",
                handler: park_until,
            },
            MethodSpec {
                name: "parkUntil",
                proto: "(Ljava/lang/Object;J)V",
                handler: park_until,
            },
            MethodSpec {
                name: "setCurrentBlocker",
                proto: "(Ljava/lang/Object;)V",
                handler: set_current_blocker,
            },
            MethodSpec {
                name: "getThreadId",
                proto: "(Ljava/lang/Thread;)J",
                handler: thread_get_id,
            },
            // cite: libcore LockSupport.java#parkNanos, unpark
            MethodSpec {
                name: "parkNanos",
                proto: "(J)V",
                handler: park_nanos,
            },
            MethodSpec {
                name: "parkNanos",
                proto: "(Ljava/lang/Object;J)V",
                handler: park_nanos,
            },
            MethodSpec {
                name: "unpark",
                proto: "(Ljava/lang/Thread;)V",
                handler: unpark,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn current_thread_is_main(thread: &DexValue) -> bool {
    matches!(thread, DexValue::Reference(r) if r.as_ref() == MAIN_GUEST_THREAD_REF)
}

// cite: libcore ReentrantLock.java#newCondition
fn new_condition(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let condition = call
        .alloc_object("Ljava/util/concurrent/locks/AbstractQueuedSynchronizer$ConditionObject;");
    Ok(Some(DexExecutionResult::Value(condition)))
}

// cite: libcore ReentrantReadWriteLock.java#readLock, readerLock
fn rw_read_lock(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock;".to_owned(),
        name: "readerLock".to_owned(),
        type_descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;".to_owned(),
    };
    if let Some(existing) = call.read_field(&receiver, &field) {
        if call.value_is_object_like(&existing) {
            return Ok(Some(DexExecutionResult::Value(existing)));
        }
    }
    let lock = call.alloc_object("Ljava/util/concurrent/locks/ReentrantReadWriteLock$ReadLock;");
    call.write_field(&receiver, &field, lock.clone());
    Ok(Some(DexExecutionResult::Value(lock)))
}

// cite: libcore ReentrantReadWriteLock.java#writeLock, writerLock
fn rw_write_lock(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock;".to_owned(),
        name: "writerLock".to_owned(),
        type_descriptor: "Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;".to_owned(),
    };
    if let Some(existing) = call.read_field(&receiver, &field) {
        if call.value_is_object_like(&existing) {
            return Ok(Some(DexExecutionResult::Value(existing)));
        }
    }
    let lock = call.alloc_object("Ljava/util/concurrent/locks/ReentrantReadWriteLock$WriteLock;");
    call.write_field(&receiver, &field, lock.clone());
    Ok(Some(DexExecutionResult::Value(lock)))
}

// cite: libcore AbstractQueuedSynchronizer.java#await
fn condition_await(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let current = call.vm().current_guest_thread();
    if current_thread_is_main(&current) {
        let _ = call.vm().pump_pending_threads(call.depth())?;
        return Ok(Some(DexExecutionResult::Void));
    }
    let cond_key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let waiters = collections.condition_waiters.entry(cond_key).or_default();
    if !waiters.contains(&current) {
        waiters.push(current);
    }
    Ok(Some(
        DexExecutionResult::Parked(DexParkedExecution::empty()),
    ))
}

// cite: libcore AbstractQueuedSynchronizer.java#awaitNanos
fn condition_await_nanos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, nanos) = match args {
        [receiver, DexValue::Long(nanos)] => (receiver, *nanos),
        [receiver, DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => (receiver, *lo),
        _ => return Ok(None),
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if nanos <= 0 {
        return Ok(Some(DexExecutionResult::Value(DexValue::Long(0))));
    }
    let current = call.vm().current_guest_thread();
    if current_thread_is_main(&current) {
        let _ = call.vm().pump_pending_threads(call.depth())?;
        return Ok(Some(DexExecutionResult::Value(DexValue::Long(0))));
    }
    let cond_key = call.value_identity_key(receiver);
    let mut collections = call.collections_mut();
    let waiters = collections.condition_waiters.entry(cond_key).or_default();
    if !waiters.contains(&current) {
        waiters.push(current);
    }
    Ok(Some(DexExecutionResult::Parked(
        DexParkedExecution::with_park_timeout(nanos),
    )))
}

// cite: libcore AbstractQueuedSynchronizer.java#await
fn condition_await_time_unit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, amount, unit) = match args {
        [receiver, DexValue::Long(amount), unit] => (receiver, *amount, unit),
        [receiver, DexValue::Long(lo), DexValue::Long(hi), unit] if lo == hi => {
            (receiver, *lo, unit)
        }
        _ => return Ok(None),
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if amount <= 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let current = call.vm().current_guest_thread();
    if current_thread_is_main(&current) {
        let _ = call.vm().pump_pending_threads(call.depth())?;
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    let cond_key = call.value_identity_key(receiver);
    let timeout_nanos = duration_to_nanos(amount, unit);
    let mut collections = call.collections_mut();
    let waiters = collections.condition_waiters.entry(cond_key).or_default();
    if !waiters.contains(&current) {
        waiters.push(current);
    }
    let mut parked = DexParkedExecution::with_park_timeout(timeout_nanos);
    parked.replace_void_result_after_current_steps(DexValue::Int(1));
    Ok(Some(DexExecutionResult::Parked(parked)))
}

// cite: libcore AbstractQueuedSynchronizer.java#signal
fn condition_signal(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let cond_key = call.value_identity_key(receiver);
    let waiter = {
        let mut collections = call.collections_mut();
        collections
            .condition_waiters
            .get_mut(&cond_key)
            .and_then(|waiters| (!waiters.is_empty()).then(|| waiters.remove(0)))
    };
    if let Some(thread) = waiter {
        let _ = call.vm().unpark_thread(&thread);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore AbstractQueuedSynchronizer.java#signalAll
fn condition_signal_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let cond_key = call.value_identity_key(receiver);
    let waiters = {
        let mut collections = call.collections_mut();
        collections
            .condition_waiters
            .remove(&cond_key)
            .unwrap_or_default()
    };
    for thread in waiters {
        let _ = call.vm().unpark_thread(&thread);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore LockSupport.java#park, parkNanos, parkUntil
fn park_unless_interrupted(
    call: &FrameworkCall<'_>,
    timeout_nanos: Option<i64>,
) -> Result<Option<DexExecutionResult>> {
    if timeout_nanos.is_some_and(|nanos| nanos <= 0) || current_thread_is_interrupted(call) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let execution = match timeout_nanos {
        Some(nanos) => DexParkedExecution::with_park_timeout(nanos),
        None => DexParkedExecution::empty(),
    };
    park_current_thread(call, execution)
}

fn park(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    park_unless_interrupted(call, None)
}

// cite: libcore LockSupport.java#parkNanos
fn park_nanos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(nanos)) = call.args().and_then(<[DexValue]>::last) else {
        return Ok(None);
    };
    park_unless_interrupted(call, Some(*nanos))
}

// cite: libcore LockSupport.java#parkUntil
fn park_until(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(deadline)) = call.args().and_then(<[DexValue]>::last) else {
        return Ok(None);
    };
    park_unless_interrupted(call, Some(nanos_until(call, *deadline)))
}

fn nanos_until(call: &FrameworkCall<'_>, deadline_millis: i64) -> i64 {
    deadline_millis
        .saturating_sub(call.vm().current_wall_clock_millis())
        .saturating_mul(1_000_000)
}

// cite: libcore LockSupport.java#setCurrentBlocker
fn set_current_blocker(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(blocker) = call.arg(0) else {
        return Ok(None);
    };
    call.write_field(
        &call.vm().current_guest_thread(),
        &thread_field("parkBlocker", "Ljava/lang/Object;"),
        blocker.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn unpark(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .lock_support_unpark(invocation)
        .map(|()| DexExecutionResult::Void))
}
