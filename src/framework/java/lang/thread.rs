use std::time::Duration;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::framework::java::lang::class::enum_constant_reference;
use crate::framework::java::lang::core_impl::{thread_field, thread_join_key, THREAD_GROUP};
use crate::framework::java::lang::{core_impl as java_core, primitives_impl as java_primitives};
use crate::framework::java::net::errors::{throw, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, InstanceFieldGetterFn, InstanceFieldSpec, MethodSpec,
    ACC_ABSTRACT, ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC, ACC_STATIC,
};

const fn thread_state_field(
    name: &'static str,
    type_descriptor: &'static str,
    default: InstanceFieldGetterFn,
) -> InstanceFieldSpec {
    InstanceFieldSpec {
        name,
        type_descriptor,
        default,
        writable: true,
    }
}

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
        // cite: libcore Thread.java#threadLocalRandomSeed, threadLocalRandomProbe, threadLocalRandomSecondarySeed, threadLocals, inheritableThreadLocals, inheritedAccessControlContext
        instance_fields: &[
            thread_state_field("threadLocalRandomSeed", "J", |_, _| Some(DexValue::Long(0))),
            thread_state_field("threadLocalRandomProbe", "I", |_, _| Some(DexValue::Int(0))),
            thread_state_field("threadLocalRandomSecondarySeed", "I", |_, _| {
                Some(DexValue::Int(0))
            }),
            thread_state_field(
                "threadLocals",
                "Ljava/lang/ThreadLocal$ThreadLocalMap;",
                |_, _| Some(DexValue::Null),
            ),
            thread_state_field(
                "inheritableThreadLocals",
                "Ljava/lang/ThreadLocal$ThreadLocalMap;",
                |_, _| Some(DexValue::Null),
            ),
            thread_state_field(
                "inheritedAccessControlContext",
                "Ljava/security/AccessControlContext;",
                |_, _| Some(DexValue::Null),
            ),
        ],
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
                name: "<init>",
                proto: "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;J)V",
                handler: thread_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;JZ)V",
                handler: thread_init,
            },
            // cite: libcore Thread.java#getState, isAlive, getThreadGroup, getPriority, setPriority, isDaemon, getContextClassLoader, onSpinWait, yield
            MethodSpec {
                name: "getState",
                proto: "()Ljava/lang/Thread$State;",
                handler: thread_get_state,
            },
            MethodSpec {
                name: "isAlive",
                proto: "()Z",
                handler: thread_is_alive,
            },
            MethodSpec {
                name: "getThreadGroup",
                proto: "()Ljava/lang/ThreadGroup;",
                handler: thread_get_thread_group,
            },
            MethodSpec {
                name: "getPriority",
                proto: "()I",
                handler: thread_get_priority,
            },
            MethodSpec {
                name: "setPriority",
                proto: "(I)V",
                handler: thread_set_priority,
            },
            MethodSpec {
                name: "isDaemon",
                proto: "()Z",
                handler: thread_is_daemon,
            },
            MethodSpec {
                name: "getContextClassLoader",
                proto: "()Ljava/lang/ClassLoader;",
                handler: thread_get_context_class_loader,
            },
            MethodSpec {
                name: "onSpinWait",
                proto: "()V",
                handler: thread_yield,
            },
            MethodSpec {
                name: "yield",
                proto: "()V",
                handler: thread_yield,
            },
            MethodSpec {
                name: "currentThread",
                proto: "()Ljava/lang/Thread;",
                handler: thread_current_thread,
            },
            // cite: libcore Thread.java#blockedOn
            MethodSpec {
                name: "blockedOn",
                proto: "(Lsun/nio/ch/Interruptible;)V",
                handler: thread_blocked_on,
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
            // cite: libcore Thread.java#run
            MethodSpec {
                name: "run",
                proto: "()V",
                handler: thread_run,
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
            MethodSpec {
                name: "join",
                proto: "(JI)V",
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
    // cite: libcore Thread.java#State, NEW, RUNNABLE, BLOCKED, WAITING, TIMED_WAITING, TERMINATED
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Thread$State;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "NEW",
            "RUNNABLE",
            "BLOCKED",
            "WAITING",
            "TIMED_WAITING",
            "TERMINATED",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: THREAD_GROUP,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Thread$UncaughtExceptionHandler;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ThreadGroup.java#ThreadGroup, getName, getParent, getMaxPriority, allowThreadSuspension
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: thread_group_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V",
                handler: thread_group_init,
            },
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: thread_group_get_name,
            },
            MethodSpec {
                name: "getParent",
                proto: "()Ljava/lang/ThreadGroup;",
                handler: thread_group_get_parent,
            },
            MethodSpec {
                name: "getMaxPriority",
                proto: "()I",
                handler: thread_group_get_max_priority,
            },
            MethodSpec {
                name: "allowThreadSuspension",
                proto: "(Z)Z",
                handler: thread_group_allow_thread_suspension,
            },
        ],
    },
];

const NORMAL_PRIORITY: i32 = 5;
const MAXIMUM_PRIORITY: i32 = 10;
const MAIN_THREAD_GROUP: &str = "Ljava/lang/ThreadGroup;:main";
const SYSTEM_THREAD_GROUP: &str = "Ljava/lang/ThreadGroup;:system";

fn reference(text: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(text))
}

fn thread_flag(call: &FrameworkCall<'_>, thread: &DexValue, name: &str) -> bool {
    matches!(call.read_field(thread, &thread_field(name, "Z")), Some(DexValue::Int(value)) if value != 0)
}

// cite: libcore Thread.java#isAlive
fn thread_runs(call: &FrameworkCall<'_>, thread: &DexValue) -> bool {
    is_main_guest_thread(thread)
        || *thread == call.vm().current_guest_thread()
        || (thread_flag(call, thread, "started") && !thread_flag(call, thread, "terminated"))
}

fn thread_is_alive(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .map(|thread| DexExecutionResult::Int(i32::from(thread_runs(call, thread)))))
}

// cite: libcore Thread.java#getState, State
fn thread_get_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(thread) = call.arg(0) else {
        return Ok(None);
    };
    let state = if !thread_runs(call, thread) {
        if thread_flag(call, thread, "terminated") {
            "TERMINATED"
        } else {
            "NEW"
        }
    } else {
        match call.vm().thread_park_is_timed(thread) {
            None => "RUNNABLE",
            Some(true) => "TIMED_WAITING",
            Some(false) => "WAITING",
        }
    };
    Ok(Some(DexExecutionResult::Value(enum_constant_reference(
        "Ljava/lang/Thread$State;",
        state,
    ))))
}

// cite: libcore Thread.java#getThreadGroup
pub(crate) fn thread_group_of(call: &FrameworkCall<'_>, thread: &DexValue) -> DexValue {
    if !thread_runs(call, thread) && thread_flag(call, thread, "terminated") {
        return DexValue::Null;
    }
    call.read_field(thread, &thread_field("group", THREAD_GROUP))
        .unwrap_or_else(|| reference(MAIN_THREAD_GROUP))
}

fn thread_get_thread_group(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .map(|thread| DexExecutionResult::Value(thread_group_of(call, thread))))
}

// cite: libcore Thread.java#getPriority, NORM_PRIORITY
fn thread_get_priority(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(thread) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        match call.read_field(thread, &thread_field("priority", "I")) {
            Some(DexValue::Int(priority)) => priority,
            _ => NORMAL_PRIORITY,
        },
    )))
}

// cite: libcore Thread.java#setPriority
fn thread_set_priority(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([thread, DexValue::Int(priority)]) = call.args() else {
        return Ok(None);
    };
    if !(1..=MAXIMUM_PRIORITY).contains(priority) {
        return Ok(Some(throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            &format!("Priority out of range: {priority}"),
        )));
    }
    let group = thread_group_of(call, thread);
    if call.value_is_object_like(&group) {
        let priority = (*priority).min(thread_group_max_priority(call, &group));
        call.write_field(
            thread,
            &thread_field("priority", "I"),
            DexValue::Int(priority),
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Thread.java#isDaemon
fn thread_is_daemon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .map(|thread| DexExecutionResult::Int(i32::from(thread_flag(call, thread, "daemon")))))
}

// cite: libcore Thread.java#getContextClassLoader
fn thread_get_context_class_loader(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let field = thread_field("contextClassLoader", "Ljava/lang/ClassLoader;");
    Ok(call.arg(0).map(|thread| {
        DexExecutionResult::Value(
            call.read_field(thread, &field)
                .unwrap_or_else(|| reference("Ljava/lang/ClassLoader;.app")),
        )
    }))
}

// cite: libcore Thread.java#yield, onSpinWait
pub(crate) fn thread_yield(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    park_current_thread(call, DexParkedExecution::yielding())
}

// cite: libcore LockSupport.java#park
pub(crate) fn park_current_thread(
    call: &FrameworkCall<'_>,
    execution: DexParkedExecution,
) -> Result<Option<DexExecutionResult>> {
    if is_main_guest_thread(&call.vm().current_guest_thread()) {
        call.vm()
            .complete_parked_current_thread(execution, call.depth())?;
        return Ok(Some(DexExecutionResult::Void));
    }
    Ok(Some(DexExecutionResult::Parked(execution)))
}

fn thread_group_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: THREAD_GROUP.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

// cite: libcore ThreadGroup.java#ThreadGroup
fn thread_group_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (group, parent, name) = match args {
        [group, name] => (
            group,
            thread_group_of(call, &call.vm().current_guest_thread()),
            name,
        ),
        [group, parent, name] => (group, parent.clone(), name),
        _ => return Ok(None),
    };
    if !call.value_is_object_like(&parent) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let max_priority = thread_group_max_priority(call, &parent);
    for (field, value) in [
        (
            thread_group_field("name", "Ljava/lang/String;"),
            name.clone(),
        ),
        (thread_group_field("parent", THREAD_GROUP), parent),
        (
            thread_group_field("maxPriority", "I"),
            DexValue::Int(max_priority),
        ),
    ] {
        call.write_field(group, &field, value);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ThreadGroup.java#getMaxPriority
fn thread_group_max_priority(call: &FrameworkCall<'_>, group: &DexValue) -> i32 {
    match call.read_field(group, &thread_group_field("maxPriority", "I")) {
        Some(DexValue::Int(priority)) => priority,
        _ => MAXIMUM_PRIORITY,
    }
}

fn thread_group_get_max_priority(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .map(|group| DexExecutionResult::Int(thread_group_max_priority(call, group))))
}

// cite: libcore ThreadGroup.java#getName, systemThreadGroup, mainThreadGroup
fn thread_group_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(group) = call.arg(0) else {
        return Ok(None);
    };
    let name = match group {
        DexValue::Reference(reference) => reference
            .strip_prefix("Ljava/lang/ThreadGroup;:")
            .map(|name| DexValue::String(name.into())),
        _ => call.read_field(group, &thread_group_field("name", "Ljava/lang/String;")),
    };
    Ok(name.map(DexExecutionResult::Value))
}

// cite: libcore ThreadGroup.java#getParent, systemThreadGroup, mainThreadGroup
fn thread_group_get_parent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(group) = call.arg(0) else {
        return Ok(None);
    };
    let parent = match group {
        DexValue::Reference(text) if text.as_ref() == MAIN_THREAD_GROUP => {
            Some(reference(SYSTEM_THREAD_GROUP))
        }
        DexValue::Reference(_) => Some(DexValue::Null),
        _ => call.read_field(group, &thread_group_field("parent", THREAD_GROUP)),
    };
    Ok(parent.map(DexExecutionResult::Value))
}

// cite: libcore ThreadGroup.java#allowThreadSuspension
fn thread_group_allow_thread_suspension(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn is_main_guest_thread(thread: &DexValue) -> bool {
    matches!(thread, DexValue::Reference(r) if r.as_ref() == "Ljava/lang/Thread;:main")
}

fn thread_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let parameters = &call.method().proto.parameters;
    let name = parameters
        .iter()
        .position(|parameter| parameter == "Ljava/lang/String;")
        .and_then(|index| call.arg(index + 1));
    if matches!(name, Some(DexValue::Null | DexValue::Int(0))) {
        return Ok(Some(throw(
            call,
            "Ljava/lang/NullPointerException;",
            "name cannot be null",
        )));
    }
    Ok(call
        .vm()
        .initialize_thread(invocation, parameters)
        .map(|()| DexExecutionResult::Void))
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
    let was = take_current_interrupt(call);
    Ok(Some(DexExecutionResult::Int(i32::from(was))))
}

pub(crate) fn current_thread_is_interrupted(call: &FrameworkCall<'_>) -> bool {
    thread_flag(call, &call.vm().current_guest_thread(), "interrupted")
}

fn take_current_interrupt(call: &FrameworkCall<'_>) -> bool {
    let was = current_thread_is_interrupted(call);
    if was {
        call.write_field(
            &call.vm().current_guest_thread(),
            &thread_interrupted_field(),
            DexValue::Int(0),
        );
    }
    was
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

fn thread_blocker_field() -> DexFieldId {
    thread_field("blocker", "Lsun/nio/ch/Interruptible;")
}

// cite: libcore Thread.java#blockedOn
fn thread_blocked_on(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(thread), Some(blocker)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    call.write_field(&thread, &thread_blocker_field(), blocker);
    Ok(Some(DexExecutionResult::Void))
}

fn thread_interrupt(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    call.write_field(&receiver, &thread_interrupted_field(), DexValue::Int(1));
    call.vm().unpark_thread(&receiver);
    if let Some(blocker) = call.read_field(&receiver, &thread_blocker_field()) {
        if blocker != DexValue::Null {
            call.vm().call_java_method(
                &blocker,
                "interrupt",
                &["Ljava/lang/Thread;"],
                "V",
                &[receiver],
                call.depth(),
            )?;
        }
    }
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

// cite: libcore Thread.java#getId
pub(crate) fn thread_get_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(java_primitives::thread_identifier)
        .map(|id| DexExecutionResult::Value(DexValue::Long(id))))
}

// cite: libcore Thread.java#join
fn join_timeout_millis(
    call: &FrameworkCall<'_>,
    millis: i64,
    nanos: i32,
) -> std::result::Result<i64, DexExecutionResult> {
    let message = if millis < 0 {
        "timeout value is negative"
    } else if !(0..=999_999).contains(&nanos) {
        "nanosecond timeout value out of range"
    } else if nanos >= 500_000 || (nanos != 0 && millis == 0) {
        return Ok(millis.saturating_add(1));
    } else {
        return Ok(millis);
    };
    Err(throw(call, ILLEGAL_ARGUMENT_EXCEPTION, message))
}

// cite: libcore Thread.java#join, isAlive
fn thread_run(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(thread) = call.arg(0) else {
        return Ok(None);
    };
    let vm = call.vm();
    match vm.thread_target(thread) {
        None | Some(DexValue::Null | DexValue::Int(0)) => Ok(Some(DexExecutionResult::Void)),
        Some(target) => vm
            .dispatch_object_method(
                &target,
                "run",
                call.method().proto.clone(),
                Vec::new(),
                "Thread.run",
                call.depth(),
            )
            .map(Some),
    }
}

fn thread_join(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([thread, timeout @ ..]) = call.args() else {
        return Ok(None);
    };
    let (millis, nanos) = match timeout {
        [] => (0, 0),
        [DexValue::Long(millis), _] => (*millis, 0),
        [DexValue::Long(millis), _, DexValue::Int(nanos)] => (*millis, *nanos),
        _ => return Ok(None),
    };
    let millis = match join_timeout_millis(call, millis, nanos) {
        Ok(millis) => millis,
        Err(thrown) => return Ok(Some(thrown)),
    };
    let current = call.vm().current_guest_thread();
    let deadline_field = thread_field("joinDeadline", "J");
    let deadline = match call.read_field(&current, &deadline_field) {
        Some(DexValue::Long(deadline)) => Some(deadline),
        _ => (millis > 0).then(|| call.vm().main_thread_uptime_millis().saturating_add(millis)),
    };
    let key = thread_join_key(thread);
    let finished = loop {
        let remaining = deadline.map(|deadline| deadline - call.vm().main_thread_uptime_millis());
        if !thread_runs(call, thread) || remaining.is_some_and(|remaining| remaining <= 0) {
            break DexExecutionResult::Void;
        }
        if take_current_interrupt(call) {
            break DexExecutionResult::Throw(call.alloc_object("Ljava/lang/InterruptedException;"));
        }
        {
            let mut collections = call.collections_mut();
            let joiners = collections
                .condition_waiters
                .entry(key.clone())
                .or_default();
            if !joiners.contains(&current) {
                joiners.push(current.clone());
            }
        }
        let parked = DexParkedExecution::retry_after_wake(
            remaining.map(|remaining| remaining.saturating_mul(1_000_000)),
        );
        if !is_main_guest_thread(&current) {
            if let Some(deadline) = deadline {
                call.write_field(&current, &deadline_field, DexValue::Long(deadline));
            }
            return Ok(Some(DexExecutionResult::Parked(parked)));
        }
        call.vm()
            .complete_parked_current_thread(parked, call.depth())?;
    };
    call.remove_field(&current, &deadline_field);
    if let Some(joiners) = call.collections_mut().condition_waiters.get_mut(&key) {
        joiners.retain(|joiner| *joiner != current);
    }
    Ok(Some(finished))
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
