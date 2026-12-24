use std::time::Duration;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::framework::java::lang::{core_impl as java_core, primitives_impl as java_primitives};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore Thread.java#Thread, UncaughtExceptionHandler
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Thread;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Runnable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Runnable;)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Runnable;Ljava/lang/String;)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "currentThread",
                proto: "()Ljava/lang/Thread;",
                handler: thread_current_thread,
            },
            // cite: libcore Thread.java#interrupted, isInterrupted, interrupt
            MethodSpec {
                name: "interrupted",
                proto: "()Z",
                handler: thread_interrupted,
            },
            MethodSpec {
                name: "isInterrupted",
                proto: "()Z",
                handler: thread_is_interrupted,
            },
            MethodSpec {
                name: "interrupt",
                proto: "()V",
                handler: thread_interrupt,
            },
            MethodSpec {
                name: "getUncaughtExceptionHandler",
                proto: "()Ljava/lang/Thread$UncaughtExceptionHandler;",
                handler: thread_get_uncaught_exception_handler,
            },
            MethodSpec {
                name: "getDefaultUncaughtExceptionHandler",
                proto: "()Ljava/lang/Thread$UncaughtExceptionHandler;",
                handler: thread_get_default_uncaught_exception_handler,
            },
            MethodSpec {
                name: "setDefaultUncaughtExceptionHandler",
                proto: "(Ljava/lang/Thread$UncaughtExceptionHandler;)V",
                handler: thread_set_default_uncaught_exception_handler,
            },
            // cite: libcore Thread.java#setUncaughtExceptionHandler
            MethodSpec {
                name: "setUncaughtExceptionHandler",
                proto: "(Ljava/lang/Thread$UncaughtExceptionHandler;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "start",
                proto: "()V",
                handler: thread_start,
            },
            MethodSpec {
                name: "setDaemon",
                proto: "(Z)V",
                handler: thread_set_daemon,
            },
            MethodSpec {
                name: "setContextClassLoader",
                proto: "(Ljava/lang/ClassLoader;)V",
                handler: thread_set_context_class_loader,
            },
            MethodSpec {
                name: "setName",
                proto: "(Ljava/lang/String;)V",
                handler: thread_set_name,
            },
            // cite: libcore Thread.java#getName
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: thread_get_name,
            },
            MethodSpec {
                name: "getId",
                proto: "()J",
                handler: thread_get_id,
            },
            // cite: libcore Thread.java#isAlive
            MethodSpec {
                name: "isAlive",
                proto: "()Z",
                handler: thread_is_alive,
            },
            // cite: libcore Thread.java#join
            MethodSpec {
                name: "join",
                proto: "()V",
                handler: thread_join,
            },
            MethodSpec {
                name: "join",
                proto: "(J)V",
                handler: thread_join,
            },
            // cite: libcore Thread.java#sleep
            MethodSpec {
                name: "sleep",
                proto: "(J)V",
                handler: thread_sleep,
            },
            MethodSpec {
                name: "sleep",
                proto: "(JI)V",
                handler: thread_sleep_nanos,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Thread$UncaughtExceptionHandler;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "uncaughtException",
            proto: "(Ljava/lang/Thread;Ljava/lang/Throwable;)V",
            handler: thread_uncaught_exception,
        }],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn is_main_guest_thread(thread: &DexValue) -> bool {
    matches!(thread, DexValue::Reference(r) if r.as_ref() == "Ljava/lang/Thread;:main")
}

fn thread_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        let descriptor = call.method().proto.descriptor();
        if call
            .vm()
            .initialize_thread(invocation, &descriptor)
            .is_none()
        {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_current_thread(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Thread.java#currentThread
    Ok(Some(DexExecutionResult::Value(
        call.vm().current_guest_thread(),
    )))
}

// cite: libcore Thread.java#interrupted, isInterrupted, interrupt
fn thread_interrupted_field() -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "interrupted".to_owned(),
        type_descriptor: "Z".to_owned(),
    }
}

fn thread_interrupted(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let current = call.vm().current_guest_thread();
    let field = thread_interrupted_field();
    let was = matches!(call.read_field(&current, &field), Some(DexValue::Int(v)) if v != 0);
    if was {
        call.write_field(&current, &field, DexValue::Int(0));
    }
    Ok(Some(DexExecutionResult::Int(i32::from(was))))
}

fn thread_is_interrupted(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let val = matches!(
        call.read_field(receiver, &thread_interrupted_field()),
        Some(DexValue::Int(v)) if v != 0
    );
    Ok(Some(DexExecutionResult::Int(i32::from(val))))
}

fn thread_interrupt(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    call.write_field(&receiver, &thread_interrupted_field(), DexValue::Int(1));
    call.vm().unpark_thread(&receiver);
    Ok(Some(DexExecutionResult::Void))
}

fn thread_get_uncaught_exception_handler(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if java_core::thread_reference(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(
        java_core::thread_uncaught_exception_handler(),
    )))
}

fn default_uncaught_exception_handler_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/Thread$UncaughtExceptionHandler;".to_owned(),
        name: "defaultUncaughtExceptionHandler".to_owned(),
    }
}

// cite: libcore Thread.java#getDefaultUncaughtExceptionHandler, defaultUncaughtExceptionHandler
fn thread_get_default_uncaught_exception_handler(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let handler = call
        .vm()
        .read_static_field(&default_uncaught_exception_handler_field())
        .unwrap_or_else(java_core::thread_uncaught_exception_handler);
    Ok(Some(DexExecutionResult::Value(handler)))
}

// cite: libcore Thread.java#setDefaultUncaughtExceptionHandler, defaultUncaughtExceptionHandler
fn thread_set_default_uncaught_exception_handler(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(handler) = call.arg(0) else {
        return Ok(None);
    };
    call.vm()
        .write_static_field(&default_uncaught_exception_handler_field(), handler.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Thread.java#start
fn thread_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().thread_start(invocation).is_none() {
        return Ok(None);
    }
    if let Some(thread) = invocation.arguments.first().cloned() {
        call.vm().post_main_thread_start_thread(thread);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_set_daemon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().thread_set_daemon(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_set_context_class_loader(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call
        .vm()
        .thread_set_context_class_loader(invocation)
        .is_none()
    {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_set_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().thread_set_name(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Thread.java#getName
fn thread_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .thread_get_name(invocation)
        .map(|name| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(name)))))
}

fn thread_get_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if java_primitives::thread_get_id(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Long(1))))
}

fn thread_join(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let _ = call.vm().pump_pending_threads(call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Thread.java#sleep
fn thread_sleep(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let millis = match args {
        [DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => *lo,
        [DexValue::Long(ms)] => *ms,
        _ => return Ok(None),
    };
    if millis > 0 {
        let current = call.vm().current_guest_thread();
        if call.vm().looper_of_thread(&current).is_none() {
            return Ok(Some(DexExecutionResult::Parked(
                DexParkedExecution::with_park_timeout(millis.saturating_mul(1_000_000)),
            )));
        }
        std::thread::sleep(Duration::from_millis(millis as u64));
        let now = call.vm().main_thread_uptime_millis();
        call.vm()
            .advance_main_thread_uptime(now.saturating_add(millis));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Thread.java#sleep
fn thread_sleep_nanos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (millis, extra_nanos) = match args {
        [DexValue::Long(lo), DexValue::Long(hi), DexValue::Int(ns)] if lo == hi => (*lo, *ns),
        [DexValue::Long(ms), DexValue::Int(ns)] => (*ms, *ns),
        _ => return Ok(None),
    };
    if millis > 0 || extra_nanos > 0 {
        let current = call.vm().current_guest_thread();
        if !is_main_guest_thread(&current) {
            let total_nanos = millis
                .max(0)
                .saturating_mul(1_000_000)
                .saturating_add(i64::from(extra_nanos.max(0)));
            return Ok(Some(DexExecutionResult::Parked(
                DexParkedExecution::with_park_timeout(total_nanos),
            )));
        }
        std::thread::sleep(
            Duration::from_millis(millis.max(0) as u64)
                + Duration::from_nanos(extra_nanos.max(0) as u64),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_uncaught_exception(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if java_core::thread_uncaught_exception(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_is_alive(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(thread) = call.arg(0) else {
        return Ok(None);
    };
    let alive = is_main_guest_thread(thread) || call.vm().thread_is_alive(thread);
    Ok(Some(DexExecutionResult::Int(i32::from(alive))))
}
