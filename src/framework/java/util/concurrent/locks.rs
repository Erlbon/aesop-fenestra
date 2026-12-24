use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::framework::java::lang::core_impl::thread_field;
use crate::framework::java::lang::thread::{
    current_thread_is_interrupted, park_current_thread, thread_get_id,
};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: libcore LockSupport.java#LockSupport
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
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
}];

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
