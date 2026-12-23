use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::util::concurrent::time_unit::duration_to_nanos;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore Executor.java#Executor
// cite: libcore ExecutorService.java#ExecutorService
// cite: libcore AbstractExecutorService.java#AbstractExecutorService
// cite: libcore Executors.java#Executors
// cite: libcore Future.java#Future
// cite: libcore RunnableFuture.java#RunnableFuture
// cite: libcore FutureTask.java#FutureTask
// cite: libcore ExecutionException.java#ExecutionException
// cite: libcore CancellationException.java#CancellationException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/Executor;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base HandlerExecutor.java#execute
            MethodSpec {
                name: "execute",
                proto: "(Ljava/lang/Runnable;)V",
                handler: executor_post,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ExecutorService;",
        superclass: None,
        interfaces: &["Ljava/util/concurrent/Executor;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ThreadPoolExecutor.java#execute, submit
            MethodSpec {
                name: "execute",
                proto: "(Ljava/lang/Runnable;)V",
                handler: executor_service_execute,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable_result,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_callable,
            },
            // cite: libcore ExecutorService.java#shutdown, shutdownNow, isShutdown, isTerminated
            MethodSpec {
                name: "shutdown",
                proto: "()V",
                handler: executor_service_shutdown,
            },
            MethodSpec {
                name: "shutdownNow",
                proto: "()Ljava/util/List;",
                handler: executor_service_shutdown_now,
            },
            MethodSpec {
                name: "isShutdown",
                proto: "()Z",
                handler: executor_service_is_shutdown,
            },
            MethodSpec {
                name: "isTerminated",
                proto: "()Z",
                handler: executor_service_is_terminated,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ScheduledExecutorService;",
        superclass: None,
        interfaces: &["Ljava/util/concurrent/ExecutorService;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ScheduledThreadPoolExecutor.java#schedule
            MethodSpec {
                name: "schedule",
                proto: "(Ljava/lang/Runnable;JLjava/util/concurrent/TimeUnit;)Ljava/util/concurrent/ScheduledFuture;",
                handler: executor_service_schedule,
            },
            MethodSpec {
                name: "execute",
                proto: "(Ljava/lang/Runnable;)V",
                handler: executor_service_execute,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable_result,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_callable,
            },
            MethodSpec {
                name: "shutdown",
                proto: "()V",
                handler: executor_service_shutdown,
            },
            // cite: libcore ExecutorService.java#shutdownNow, isShutdown, isTerminated
            MethodSpec {
                name: "shutdownNow",
                proto: "()Ljava/util/List;",
                handler: executor_service_shutdown_now,
            },
            MethodSpec {
                name: "isShutdown",
                proto: "()Z",
                handler: executor_service_is_shutdown,
            },
            MethodSpec {
                name: "isTerminated",
                proto: "()Z",
                handler: executor_service_is_terminated,
            },
        ],
    },
    // cite: libcore ThreadFactory.java#ThreadFactory, newThread
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ThreadFactory;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "newThread",
            proto: "(Ljava/lang/Runnable;)Ljava/lang/Thread;",
            handler: thread_factory_new_thread,
        }],
    },
    // cite: libcore AbstractExecutorService.java#AbstractExecutorService, newTaskFor, submit
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/AbstractExecutorService;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/concurrent/ExecutorService;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "newTaskFor",
                proto: "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/RunnableFuture;",
                handler: abstract_new_task_for_runnable,
            },
            MethodSpec {
                name: "newTaskFor",
                proto: "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/RunnableFuture;",
                handler: abstract_new_task_for_callable,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable_result,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_callable,
            },
        ],
    },
    // cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor, prestartAllCoreThreads, setKeepAliveTime, allowCoreThreadTimeOut
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ThreadPoolExecutor;",
        superclass: Some("Ljava/util/concurrent/AbstractExecutorService;"),
        interfaces: &["Ljava/util/concurrent/ExecutorService;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(IIJLjava/util/concurrent/TimeUnit;Ljava/util/concurrent/BlockingQueue;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(IIJLjava/util/concurrent/TimeUnit;Ljava/util/concurrent/BlockingQueue;Ljava/util/concurrent/ThreadFactory;)V",
                handler: noop_void,
            },
            // cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor
            MethodSpec {
                name: "<init>",
                proto: "(IIJLjava/util/concurrent/TimeUnit;Ljava/util/concurrent/BlockingQueue;Ljava/util/concurrent/RejectedExecutionHandler;)V",
                handler: thread_pool_init_with_handler,
            },
            MethodSpec {
                name: "<init>",
                proto: "(IIJLjava/util/concurrent/TimeUnit;Ljava/util/concurrent/BlockingQueue;Ljava/util/concurrent/ThreadFactory;Ljava/util/concurrent/RejectedExecutionHandler;)V",
                handler: thread_pool_init_with_handler,
            },
            // cite: libcore ThreadPoolExecutor.java#setRejectedExecutionHandler, getRejectedExecutionHandler
            MethodSpec {
                name: "setRejectedExecutionHandler",
                proto: "(Ljava/util/concurrent/RejectedExecutionHandler;)V",
                handler: thread_pool_set_rejected_handler,
            },
            MethodSpec {
                name: "getRejectedExecutionHandler",
                proto: "()Ljava/util/concurrent/RejectedExecutionHandler;",
                handler: thread_pool_get_rejected_handler,
            },
            MethodSpec {
                name: "execute",
                proto: "(Ljava/lang/Runnable;)V",
                handler: executor_service_execute,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable_result,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_callable,
            },
            MethodSpec {
                name: "prestartAllCoreThreads",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "setKeepAliveTime",
                proto: "(JLjava/util/concurrent/TimeUnit;)V",
                handler: noop_void,
            },
            // cite: libcore ScheduledThreadPoolExecutor.java#setRemoveOnCancelPolicy
            MethodSpec {
                name: "setRemoveOnCancelPolicy",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "allowCoreThreadTimeOut",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "shutdown",
                proto: "()V",
                handler: executor_service_shutdown,
            },
            // cite: libcore ThreadPoolExecutor.java#shutdownNow, isShutdown, isTerminated
            MethodSpec {
                name: "shutdownNow",
                proto: "()Ljava/util/List;",
                handler: executor_service_shutdown_now,
            },
            MethodSpec {
                name: "isShutdown",
                proto: "()Z",
                handler: executor_service_is_shutdown,
            },
            MethodSpec {
                name: "isTerminated",
                proto: "()Z",
                handler: executor_service_is_terminated,
            },
        ],
    },
    // cite: libcore ScheduledThreadPoolExecutor.java#ScheduledThreadPoolExecutor
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ScheduledThreadPoolExecutor;",
        superclass: Some("Ljava/util/concurrent/ThreadPoolExecutor;"),
        interfaces: &["Ljava/util/concurrent/ScheduledExecutorService;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(ILjava/util/concurrent/ThreadFactory;)V",
                handler: noop_void,
            },
            // cite: libcore ScheduledThreadPoolExecutor.java#schedule
            MethodSpec {
                name: "schedule",
                proto: "(Ljava/lang/Runnable;JLjava/util/concurrent/TimeUnit;)Ljava/util/concurrent/ScheduledFuture;",
                handler: executor_service_schedule,
            },
            MethodSpec {
                name: "setKeepAliveTime",
                proto: "(JLjava/util/concurrent/TimeUnit;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "allowCoreThreadTimeOut",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "execute",
                proto: "(Ljava/lang/Runnable;)V",
                handler: executor_service_execute,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/lang/Runnable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_runnable,
            },
            MethodSpec {
                name: "submit",
                proto: "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;",
                handler: executor_service_submit_callable,
            },
        ],
    },
    // cite: libcore RejectedExecutionHandler.java#RejectedExecutionHandler
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/RejectedExecutionHandler;",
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
        descriptor: "Ljava/util/concurrent/ThreadPoolExecutor$DiscardPolicy;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/concurrent/RejectedExecutionHandler;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ThreadPoolExecutor.java#DiscardPolicy, rejectedExecution
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "rejectedExecution",
                proto: "(Ljava/lang/Runnable;Ljava/util/concurrent/ThreadPoolExecutor;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/Executors;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Executors.java#newFixedThreadPool, newCachedThreadPool, newSingleThreadExecutor, newSingleThreadScheduledExecutor
            MethodSpec {
                name: "newFixedThreadPool",
                proto: "(I)Ljava/util/concurrent/ExecutorService;",
                handler: new_fixed_thread_pool,
            },
            MethodSpec {
                name: "newFixedThreadPool",
                proto: "(ILjava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;",
                handler: new_fixed_thread_pool,
            },
            MethodSpec {
                name: "newCachedThreadPool",
                proto: "()Ljava/util/concurrent/ExecutorService;",
                handler: new_cached_thread_pool,
            },
            MethodSpec {
                name: "newCachedThreadPool",
                proto: "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;",
                handler: new_cached_thread_pool,
            },
            MethodSpec {
                name: "newSingleThreadExecutor",
                proto: "()Ljava/util/concurrent/ExecutorService;",
                handler: new_single_thread_executor,
            },
            MethodSpec {
                name: "newSingleThreadExecutor",
                proto: "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;",
                handler: new_single_thread_executor,
            },
            MethodSpec {
                name: "newSingleThreadScheduledExecutor",
                proto: "()Ljava/util/concurrent/ScheduledExecutorService;",
                handler: new_single_thread_scheduled_executor,
            },
            MethodSpec {
                name: "newSingleThreadScheduledExecutor",
                proto: "(Ljava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ScheduledExecutorService;",
                handler: new_single_thread_scheduled_executor,
            },
            // cite: libcore Executors.java#newScheduledThreadPool
            MethodSpec {
                name: "newScheduledThreadPool",
                proto: "(I)Ljava/util/concurrent/ScheduledExecutorService;",
                handler: new_scheduled_thread_pool,
            },
            MethodSpec {
                name: "newScheduledThreadPool",
                proto: "(ILjava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ScheduledExecutorService;",
                handler: new_scheduled_thread_pool,
            },
            // cite: libcore Executors.java#unconfigurableExecutorService, DelegatedExecutorService
            MethodSpec {
                name: "unconfigurableExecutorService",
                proto: "(Ljava/util/concurrent/ExecutorService;)Ljava/util/concurrent/ExecutorService;",
                handler: unconfigurable_executor_service,
            },
            // cite: libcore Executors.java#defaultThreadFactory
            MethodSpec {
                name: "defaultThreadFactory",
                proto: "()Ljava/util/concurrent/ThreadFactory;",
                handler: default_thread_factory,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/Future;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Future.java#get
            MethodSpec {
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: future_get,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/RunnableFuture;",
        superclass: None,
        interfaces: &["Ljava/lang/Runnable;", "Ljava/util/concurrent/Future;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/FutureTask;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/concurrent/RunnableFuture;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FutureTask.java#FutureTask, cancel, isCancelled, isDone, get, run, done
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/util/concurrent/Callable;)V",
                handler: future_task_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Runnable;Ljava/lang/Object;)V",
                handler: future_task_init_runnable,
            },
            MethodSpec {
                name: "cancel",
                proto: "(Z)Z",
                handler: future_task_cancel,
            },
            MethodSpec {
                name: "isCancelled",
                proto: "()Z",
                handler: future_task_is_cancelled,
            },
            MethodSpec {
                name: "isDone",
                proto: "()Z",
                handler: future_task_is_done,
            },
            MethodSpec {
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: future_task_get,
            },
            // cite: libcore FutureTask.java#get
            MethodSpec {
                name: "get",
                proto: "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;",
                handler: future_task_get,
            },
            MethodSpec {
                name: "run",
                proto: "()V",
                handler: future_task_run,
            },
            MethodSpec {
                name: "done",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    // cite: libcore ScheduledFuture.java#ScheduledFuture
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ScheduledFuture;",
        superclass: None,
        interfaces: &["Ljava/util/concurrent/Future;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore ScheduledThreadPoolExecutor.java#ScheduledFutureTask
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ScheduledThreadPoolExecutor$ScheduledFutureTask;",
        superclass: Some("Ljava/util/concurrent/FutureTask;"),
        interfaces: &["Ljava/util/concurrent/ScheduledFuture;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/ExecutionException;",
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/CancellationException;",
        superclass: Some("Ljava/lang/IllegalStateException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS,
    },
];

fn executor_post(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(invocation.arguments.get(1), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    if call.vm().executor_execute(invocation).is_some() {
        return Ok(Some(DexExecutionResult::Void));
    }
    if matches!(invocation.arguments.first(), Some(DexValue::Reference(_))) {
        return Ok(call
            .vm()
            .post_handler_runnable(invocation)
            .map(|()| DexExecutionResult::Void));
    }
    Ok(None)
}

// cite: libcore ThreadPoolExecutor.java#execute, reject
fn executor_service_execute(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(invocation.arguments.get(1), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    if let (Some(executor), Some(task)) = (
        invocation.arguments.first().cloned(),
        invocation.arguments.get(1).cloned(),
    ) {
        let executor_key = call.value_identity_key(&executor);
        if call.app().shutdown_executors.contains(&executor_key) {
            return reject_executor_task(call, &executor, &task);
        }
    }
    Ok(call
        .vm()
        .executor_execute(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn new_fixed_thread_pool(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 1 | 2) {
        return Ok(None);
    }
    let DexValue::Int(thread_count) = args[0] else {
        return Ok(None);
    };
    if thread_count <= 0 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Ljava/util/concurrent/ExecutorService;.fixed/{thread_count}"
        )),
    ))))
}

fn new_cached_thread_pool(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljava/util/concurrent/ExecutorService;.cached"),
    ))))
}

fn new_single_thread_executor(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljava/util/concurrent/ExecutorService;.single"),
    ))))
}

fn new_single_thread_scheduled_executor(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljava/util/concurrent/ScheduledExecutorService;.single"),
    ))))
}

// cite: libcore Executors.java#newScheduledThreadPool
// cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor
fn new_scheduled_thread_pool(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 1 | 2) {
        return Ok(None);
    }
    let DexValue::Int(core_pool_size) = args[0] else {
        return Ok(None);
    };
    if core_pool_size < 0 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Ljava/util/concurrent/ScheduledExecutorService;.scheduled/{core_pool_size}"
        )),
    ))))
}

// cite: libcore Executors.java#unconfigurableExecutorService, DelegatedExecutorService
fn unconfigurable_executor_service(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(executor) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if matches!(executor, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Value(executor)))
}

fn future_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    let DexValue::Reference(reference) = &args[0] else {
        return Ok(None);
    };
    let Some(tag) = reference
        .strip_prefix("Lcom/google/common/util/concurrent/ListenableFuture;:workInfosByTag:")
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Ljava/util/List;:workInfosByTag:{tag}:empty")),
    ))))
}

fn future_task_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .future_task_init(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn future_task_init_runnable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .future_task_init_runnable(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn future_task_cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .future_task_cancel(invocation)
        .map(DexExecutionResult::Int))
}

fn future_task_is_cancelled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .future_task_is_cancelled(invocation)
        .map(DexExecutionResult::Int))
}

fn future_task_is_done(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .future_task_is_done(invocation)
        .map(DexExecutionResult::Int))
}

fn future_task_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(call.vm().future_task_get(invocation, call.depth())?))
}

fn future_task_run(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(Some(call.vm().future_task_run(invocation, call.depth())?))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn default_thread_factory(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljava/util/concurrent/ThreadFactory;.default"),
    ))))
}

// cite: libcore Executors.java#DefaultThreadFactory
fn thread_factory_new_thread(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, runnable]) = call.args() else {
        return Ok(None);
    };
    let runnable = runnable.clone();
    let thread = call.alloc_object("Ljava/lang/Thread;");
    call.write_field(
        &thread,
        &crate::dex::DexFieldId {
            class_descriptor: "Ljava/lang/Thread;".to_owned(),
            name: "target".to_owned(),
            type_descriptor: "Ljava/lang/Runnable;".to_owned(),
        },
        runnable,
    );
    Ok(Some(DexExecutionResult::Value(thread)))
}

fn dispatch_executor_execute(
    call: &mut FrameworkCall<'_>,
    executor: &DexValue,
    task: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    if let Some(desc) = call.value_class_descriptor(executor).map(str::to_owned) {
        let execute_method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "execute".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Ljava/lang/Runnable;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &execute_method)?
        {
            return match call.vm().execute_method(
                None,
                &resolved,
                Some(&[executor.clone(), task.clone()]),
                call.depth() + 1,
            )? {
                DexExecutionResult::Void => Ok(Some(DexExecutionResult::Void)),
                DexExecutionResult::Throw(ex) => Ok(Some(DexExecutionResult::Throw(ex))),
                DexExecutionResult::Parked(execution) => {
                    Ok(Some(DexExecutionResult::Parked(execution)))
                }
                _ => Ok(None),
            };
        }
    }
    let executor_key = call.value_identity_key(executor);
    if call.app().shutdown_executors.contains(&executor_key) {
        return reject_executor_task(call, executor, task);
    }
    let exec_inv = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![executor.clone(), task.clone()],
    };
    if call.vm().executor_execute(&exec_inv).is_some() {
        return Ok(Some(DexExecutionResult::Void));
    }
    Ok(None)
}

// cite: libcore AbstractExecutorService.java#newTaskFor
fn abstract_new_task_for_runnable(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, runnable, result]) = call.args() else {
        return Ok(None);
    };
    let runnable = runnable.clone();
    let result = result.clone();
    let task = call.alloc_object("Ljava/util/concurrent/FutureTask;");
    let init_inv = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![task.clone(), runnable, result],
    };
    let _ = call.vm().future_task_init_runnable(&init_inv);
    Ok(Some(DexExecutionResult::Value(task)))
}

// cite: libcore AbstractExecutorService.java#newTaskFor
fn abstract_new_task_for_callable(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, callable]) = call.args() else {
        return Ok(None);
    };
    let callable = callable.clone();
    let task = call.alloc_object("Ljava/util/concurrent/FutureTask;");
    let init_inv = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![task.clone(), callable],
    };
    let _ = call.vm().future_task_init(&init_inv);
    Ok(Some(DexExecutionResult::Value(task)))
}

fn dispatch_new_task_for_runnable(
    call: &mut FrameworkCall<'_>,
    executor: &DexValue,
    runnable: &DexValue,
    result: &DexValue,
) -> Result<DexExecutionResult> {
    if let Some(desc) = call.value_class_descriptor(executor).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "newTaskFor".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LLL".to_owned(),
                return_type: "Ljava/util/concurrent/RunnableFuture;".to_owned(),
                parameters: vec![
                    "Ljava/lang/Runnable;".to_owned(),
                    "Ljava/lang/Object;".to_owned(),
                ],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            return call.vm().execute_method(
                None,
                &resolved,
                Some(&[executor.clone(), runnable.clone(), result.clone()]),
                call.depth() + 1,
            );
        }
    }
    let task = call.alloc_object("Ljava/util/concurrent/FutureTask;");
    let init_inv = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![task.clone(), runnable.clone(), result.clone()],
    };
    let _ = call.vm().future_task_init_runnable(&init_inv);
    Ok(DexExecutionResult::Value(task))
}

fn dispatch_new_task_for_callable(
    call: &mut FrameworkCall<'_>,
    executor: &DexValue,
    callable: &DexValue,
) -> Result<DexExecutionResult> {
    if let Some(desc) = call.value_class_descriptor(executor).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: desc.clone(),
            name: "newTaskFor".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LL".to_owned(),
                return_type: "Ljava/util/concurrent/RunnableFuture;".to_owned(),
                parameters: vec!["Ljava/util/concurrent/Callable;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&desc, &method)?
        {
            return call.vm().execute_method(
                None,
                &resolved,
                Some(&[executor.clone(), callable.clone()]),
                call.depth() + 1,
            );
        }
    }
    let task = call.alloc_object("Ljava/util/concurrent/FutureTask;");
    let init_inv = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![task.clone(), callable.clone()],
    };
    let _ = call.vm().future_task_init(&init_inv);
    Ok(DexExecutionResult::Value(task))
}

// cite: libcore AbstractExecutorService.java#submit
fn executor_service_submit_runnable(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([executor, runnable]) = call.args() else {
        return Ok(None);
    };
    if matches!(runnable, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let executor = executor.clone();
    let runnable = runnable.clone();
    let task = match dispatch_new_task_for_runnable(call, &executor, &runnable, &DexValue::Null)? {
        DexExecutionResult::Value(task) => task,
        other => return Ok(Some(other)),
    };
    match dispatch_executor_execute(call, &executor, &task)? {
        Some(DexExecutionResult::Throw(ex)) => Ok(Some(DexExecutionResult::Throw(ex))),
        Some(DexExecutionResult::Parked(execution)) => {
            Ok(Some(DexExecutionResult::Parked(execution)))
        }
        Some(_) => Ok(Some(DexExecutionResult::Value(task))),
        None => Ok(None),
    }
}

// cite: libcore ScheduledThreadPoolExecutor.java#schedule, triggerTime
fn executor_service_schedule(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([executor, runnable, DexValue::Long(delay), _, unit]) = call.args() else {
        return Ok(None);
    };
    if matches!(runnable, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let delay_millis = duration_to_nanos(*delay, unit).max(0) / 1_000_000;
    let executor = executor.clone();
    let runnable = runnable.clone();
    let task =
        call.alloc_object("Ljava/util/concurrent/ScheduledThreadPoolExecutor$ScheduledFutureTask;");
    let init_inv = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::smallvec![task.clone(), runnable, DexValue::Null],
    };
    if call.vm().future_task_init_runnable(&init_inv).is_none() {
        return Ok(None);
    }
    let executor_key = call.value_identity_key(&executor);
    call.vm()
        .vm_post_handler_runnable(executor_key, task.clone(), delay_millis, false);
    Ok(Some(DexExecutionResult::Value(task)))
}

// cite: libcore AbstractExecutorService.java#submit
fn executor_service_submit_runnable_result(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([executor, runnable, result]) = call.args() else {
        return Ok(None);
    };
    if matches!(runnable, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let executor = executor.clone();
    let runnable = runnable.clone();
    let result = result.clone();
    let task = match dispatch_new_task_for_runnable(call, &executor, &runnable, &result)? {
        DexExecutionResult::Value(task) => task,
        other => return Ok(Some(other)),
    };
    match dispatch_executor_execute(call, &executor, &task)? {
        Some(DexExecutionResult::Throw(ex)) => Ok(Some(DexExecutionResult::Throw(ex))),
        Some(DexExecutionResult::Parked(execution)) => {
            Ok(Some(DexExecutionResult::Parked(execution)))
        }
        Some(_) => Ok(Some(DexExecutionResult::Value(task))),
        None => Ok(None),
    }
}

// cite: libcore AbstractExecutorService.java#submit
fn executor_service_submit_callable(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([executor, callable]) = call.args() else {
        return Ok(None);
    };
    if matches!(callable, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let executor = executor.clone();
    let callable = callable.clone();
    let task = match dispatch_new_task_for_callable(call, &executor, &callable)? {
        DexExecutionResult::Value(task) => task,
        other => return Ok(Some(other)),
    };
    match dispatch_executor_execute(call, &executor, &task)? {
        Some(DexExecutionResult::Throw(ex)) => Ok(Some(DexExecutionResult::Throw(ex))),
        Some(DexExecutionResult::Parked(execution)) => {
            Ok(Some(DexExecutionResult::Parked(execution)))
        }
        Some(_) => Ok(Some(DexExecutionResult::Value(task))),
        None => Ok(None),
    }
}

fn thread_pool_handler_field() -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Ljava/util/concurrent/ThreadPoolExecutor;".to_owned(),
        name: "handler".to_owned(),
        type_descriptor: "Ljava/util/concurrent/RejectedExecutionHandler;".to_owned(),
    }
}

// cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor
fn thread_pool_init_with_handler(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(handler)) = (args.first().cloned(), args.last().cloned()) else {
        return Ok(None);
    };
    if matches!(handler, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.write_field(&receiver, &thread_pool_handler_field(), handler);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ThreadPoolExecutor.java#setRejectedExecutionHandler
fn thread_pool_set_rejected_handler(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, handler]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let handler = handler.clone();
    if matches!(handler, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.write_field(&receiver, &thread_pool_handler_field(), handler);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ThreadPoolExecutor.java#getRejectedExecutionHandler
fn thread_pool_get_rejected_handler(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let handler = call
        .read_field(receiver, &thread_pool_handler_field())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(handler)))
}

// cite: libcore ThreadPoolExecutor.java#reject, DiscardPolicy, AbortPolicy
fn reject_executor_task(
    call: &mut FrameworkCall<'_>,
    executor: &DexValue,
    task: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    if let Some(handler) = call.read_field(executor, &thread_pool_handler_field()) {
        if let Some(desc) = call.value_class_descriptor(&handler).map(str::to_owned) {
            if desc == "Ljava/util/concurrent/ThreadPoolExecutor$DiscardPolicy;" {
                return Ok(Some(DexExecutionResult::Void));
            }
            let method = crate::dex::DexMethodId {
                class_descriptor: desc.clone(),
                name: "rejectedExecution".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "VLL".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec![
                        "Ljava/lang/Runnable;".to_owned(),
                        "Ljava/util/concurrent/ThreadPoolExecutor;".to_owned(),
                    ],
                },
            };
            if let Some(resolved) = call
                .vm()
                .resolve_exact_method_in_class_hierarchy(&desc, &method)?
            {
                let result = call.vm().execute_method(
                    None,
                    &resolved,
                    Some(&[handler, task.clone(), executor.clone()]),
                    call.depth() + 1,
                )?;
                return Ok(Some(result));
            }
        }
    }
    Ok(Some(DexExecutionResult::Throw(call.alloc_object(
        "Ljava/util/concurrent/RejectedExecutionException;",
    ))))
}

// cite: libcore ThreadPoolExecutor.java#shutdown
fn executor_service_shutdown(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(executor) = call.arg(0).cloned() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if matches!(executor, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let key = call.value_identity_key(&executor);
    call.app_mut().shutdown_executors.insert(key);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ThreadPoolExecutor.java#shutdownNow, interruptWorkers
fn executor_service_shutdown_now(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(executor) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if matches!(executor, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let key = call.value_identity_key(&executor);
    let workers = {
        let mut app = call.app_mut();
        app.shutdown_executors.insert(key.clone());
        app.executor_workers.get(&key).cloned().unwrap_or_default()
    };
    let interrupted_field = crate::dex::DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        name: "interrupted".to_owned(),
        type_descriptor: "Z".to_owned(),
    };
    for worker in workers {
        call.write_field(&worker, &interrupted_field, DexValue::Int(1));
        call.vm().unpark_thread(&worker);
    }
    let list = call.alloc_object("Ljava/util/ArrayList;");
    let list_key = call.value_identity_key(&list);
    call.collections_mut()
        .list_entries
        .entry(list_key)
        .or_default();
    Ok(Some(DexExecutionResult::Value(list)))
}

// cite: libcore ThreadPoolExecutor.java#isShutdown
fn executor_service_is_shutdown(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(executor) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(executor);
    let shutdown = call.app().shutdown_executors.contains(&key);
    Ok(Some(DexExecutionResult::Int(i32::from(shutdown))))
}

// cite: libcore ThreadPoolExecutor.java#isTerminated
fn executor_service_is_terminated(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(executor) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(executor);
    let app = call.app();
    let terminated = app.shutdown_executors.contains(&key)
        && app
            .executor_workers
            .get(&key)
            .map(|workers| {
                workers.iter().all(|w| {
                    !app.busy_executor_workers
                        .contains(&call.value_identity_key(w))
                })
            })
            .unwrap_or(true);
    Ok(Some(DexExecutionResult::Int(i32::from(terminated))))
}
