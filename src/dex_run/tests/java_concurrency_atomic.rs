use super::super::*;
use super::helpers::*;

#[test]
fn builtin_atomic_boolean_stores_and_updates_state() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicBoolean;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicBoolean;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicBoolean;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let get_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicBoolean;".to_owned(),
        name: "getAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicBoolean;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned(), "Z".to_owned()],
        },
    };
    let object = DexValue::Reference(std::rc::Rc::from("atomic-bool"));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![object.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![object.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![object.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                object.clone(),
                DexValue::Int(1),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                object.clone(),
                DexValue::Int(0),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_set,
            Some(&test_invocation(vec![object.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_executors_new_fixed_thread_pool_returns_executor_service() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/Executors;".to_owned(),
        name: "newFixedThreadPool".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIL".to_owned(),
            return_type: "Ljava/util/concurrent/ExecutorService;".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Ljava/util/concurrent/ThreadFactory;".to_owned(),
            ],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Int(2),
        DexValue::Reference(std::rc::Rc::from("thread-factory")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/util/concurrent/ExecutorService;.fixed/2")
        )))
    );
}

#[test]
fn builtin_executors_new_cached_thread_pool_returns_executor_service() {
    // cite: libcore Executors.java#newCachedThreadPool
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/Executors;".to_owned(),
        name: "newCachedThreadPool".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/concurrent/ExecutorService;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(Vec::new()))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/util/concurrent/ExecutorService;.cached")
        )))
    );
}

#[test]
fn builtin_future_task_callable_constructor_stores_callable() {
    // cite: libcore FutureTask.java#FutureTask
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/util/concurrent/Callable;".to_owned()],
        },
    };
    let task = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let callable = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Lexample/ListFilesCallable;"),
    });
    let callable_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/util/concurrent/Callable;".to_owned(),
        name: "callable".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![task.clone(), callable.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&task, &callable_field),
        Some(callable)
    );
}

#[test]
fn builtin_future_task_runnable_constructor_stores_runnable_and_fixed_result() {
    // cite: libcore FutureTask.java#FutureTask
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let task = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let runnable = DexValue::Object(DexObjectRef {
        id: 4,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let runnable_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Runnable;".to_owned(),
        name: "runnable".to_owned(),
    };
    let result_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "runnableResult".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                task.clone(),
                runnable.clone(),
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&task, &runnable_field),
        Some(runnable)
    );
    assert_eq!(
        program.read_stored_instance_field(&task, &result_field),
        Some(DexValue::Int(0))
    );
}

#[test]
fn builtin_future_task_cancel_marks_incomplete_task_cancelled_and_done() {
    // cite: libcore FutureTask.java#cancel
    let program = DexProgram::new(Vec::new());
    let cancel = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "cancel".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_cancelled = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "isCancelled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_done = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "isDone".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let task = DexValue::Object(DexObjectRef {
        id: 5,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let task_invocation = test_invocation(vec![task.clone()]);

    assert_eq!(
        program.invoke_method(&is_cancelled, Some(&task_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_done, Some(&task_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &cancel,
            Some(&test_invocation(vec![task.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_cancelled, Some(&task_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&is_done, Some(&task_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_future_task_cancel_returns_false_for_an_already_done_task() {
    // cite: libcore FutureTask.java#cancel
    let program = DexProgram::new(Vec::new());
    let cancel = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "cancel".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let is_cancelled = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "isCancelled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let task = DexValue::Object(DexObjectRef {
        id: 6,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let done_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "done".to_owned(),
    };
    assert!(program.write_stored_instance_field(&task, &done_field, DexValue::Int(1)));

    assert_eq!(
        program.invoke_method(
            &cancel,
            Some(&test_invocation(vec![task.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&is_cancelled, Some(&test_invocation(vec![task]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn future_task_get_runs_an_unstarted_callable_task_inline_and_returns_its_outcome() {
    // cite: libcore FutureTask.java#get, report
    let program = DexProgram::new(Vec::new());
    let task = DexValue::Object(DexObjectRef {
        id: 10,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let outcome_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "outcome".to_owned(),
    };
    let done_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "done".to_owned(),
    };
    assert!(program.write_stored_instance_field(&task, &done_field, DexValue::Int(1)));
    let value = DexValue::Reference(std::rc::Rc::from("result"));
    assert!(program.write_stored_instance_field(&task, &outcome_field, value.clone()));

    let invocation = test_invocation(vec![task]);
    assert_eq!(
        program.future_task_get(&invocation, 0).unwrap(),
        DexExecutionResult::Value(value)
    );
}

#[test]
fn future_task_get_throws_execution_exception_wrapping_a_stored_failure() {
    // cite: libcore FutureTask.java#report
    let program = DexProgram::new(Vec::new());
    let task = DexValue::Object(DexObjectRef {
        id: 11,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let done_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "done".to_owned(),
    };
    let exception_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "outcomeException".to_owned(),
    };
    let cause = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ljava/io/IOException;"),
    });
    assert!(program.write_stored_instance_field(&task, &done_field, DexValue::Int(1)));
    assert!(program.write_stored_instance_field(&task, &exception_field, cause.clone()));

    let invocation = test_invocation(vec![task]);
    let DexExecutionResult::Throw(exception) = program.future_task_get(&invocation, 0).unwrap()
    else {
        panic!("expected FutureTask.get to throw when outcomeException is set");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/util/concurrent/ExecutionException;")
    );
    let cause_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "cause".to_owned(),
    };
    assert_eq!(
        program.read_stored_instance_field(&exception, &cause_field),
        Some(cause)
    );
}

#[test]
fn future_task_get_throws_cancellation_exception_for_a_cancelled_task() {
    // cite: libcore FutureTask.java#report
    let program = DexProgram::new(Vec::new());
    let task = DexValue::Object(DexObjectRef {
        id: 13,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/FutureTask;"),
    });
    let cancel = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "cancel".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    assert_eq!(
        program.invoke_method(
            &cancel,
            Some(&test_invocation(vec![task.clone(), DexValue::Int(0)]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    let invocation = test_invocation(vec![task]);
    let DexExecutionResult::Throw(exception) = program.future_task_get(&invocation, 0).unwrap()
    else {
        panic!("expected FutureTask.get to throw for a cancelled task");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/util/concurrent/CancellationException;")
    );
}

#[test]
fn thread_start_runs_future_task_target_and_marks_done() {
    // cite: libcore Thread.java#run
    // cite: libcore FutureTask.java#run, isDone, get
    let program = DexProgram::new(Vec::new());
    let inner_task = program.allocate_object("Ljava/util/concurrent/FutureTask;".to_owned());
    let done_field = DexFieldId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "done".to_owned(),
    };
    program.write_stored_instance_field(&inner_task, &done_field, DexValue::Int(1));

    let fixed_result = DexValue::String(std::rc::Rc::from("completed"));
    let task = program.allocate_object("Ljava/util/concurrent/FutureTask;".to_owned());
    let init = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Runnable;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![
                task.clone(),
                inner_task,
                fixed_result.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );

    let thread = program.allocate_object("Ljava/lang/Thread;".to_owned());
    program.write_stored_instance_field(
        &thread,
        &DexFieldId {
            class_descriptor: "Ljava/lang/Thread;".to_owned(),
            name: "target".to_owned(),
            type_descriptor: "Ljava/lang/Runnable;".to_owned(),
        },
        task.clone(),
    );
    program
        .run_started_thread(&thread, 0)
        .expect("Thread.start should run FutureTask target");

    let is_done = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/FutureTask;".to_owned(),
        name: "isDone".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    assert_eq!(
        program.invoke_method(&is_done, Some(&test_invocation(vec![task.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .future_task_get(&test_invocation(vec![task]), 0)
            .unwrap(),
        DexExecutionResult::Value(fixed_result)
    );
}

#[test]
fn builtin_lock_support_unpark_accepts_thread_or_null() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/LockSupport;".to_owned(),
        name: "unpark".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Thread;".to_owned()],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 27,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![thread]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Null]))),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_lock_support_unpark_queues_parked_thread_resume() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/LockSupport;".to_owned(),
        name: "unpark".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Thread;".to_owned()],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 42,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });
    program
        .runtime
        .store_parked_thread(&thread, DexParkedExecution::empty())
        .unwrap();

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![thread.clone()]))),
        Some(DexExecutionResult::Void)
    );

    let runtime = program.runtime.vm.borrow();
    assert!(runtime.parked_threads.is_empty());
    assert_eq!(runtime.thread_resumes.len(), 1);
    assert_eq!(runtime.thread_resumes[0].thread, thread);
}

#[test]
fn lock_support_unpark_before_park_grants_a_permit() {
    // cite: libcore LockSupport.java#unpark
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/LockSupport;".to_owned(),
        name: "unpark".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Thread;".to_owned()],
        },
    };
    let thread = DexValue::Object(DexObjectRef {
        id: 43,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![thread.clone()]))),
        Some(DexExecutionResult::Void)
    );

    program
        .runtime
        .store_parked_thread(&thread, DexParkedExecution::empty())
        .unwrap();

    let runtime = program.runtime.vm.borrow();
    assert!(runtime.parked_threads.is_empty());
    assert_eq!(runtime.thread_resumes.len(), 1);
    assert_eq!(runtime.thread_resumes[0].thread, thread);
}

#[test]
fn timed_park_resumes_when_the_uptime_clock_reaches_the_deadline() {
    // cite: libcore LockSupport.java#parkNanos
    let program = DexProgram::new(Vec::new());
    let thread = DexValue::Object(DexObjectRef {
        id: 44,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });

    program
        .runtime
        .store_parked_thread(&thread, DexParkedExecution::with_park_timeout(50_000_000))
        .unwrap();

    {
        program.runtime.resume_expired_parked_threads();
        assert!(program.runtime.vm.borrow().thread_resumes.is_empty());

        program.runtime.vm.borrow_mut().main_thread_uptime_millis += 50;
        program.runtime.resume_expired_parked_threads();
        let vm = program.runtime.vm.borrow();
        assert_eq!(vm.thread_resumes.len(), 1);
        assert_eq!(vm.thread_resumes[0].thread, thread);
        assert!(vm.parked_threads.is_empty());
    }
}

#[test]
fn builtin_reentrant_lock_supports_single_threaded_lock_flow() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/ReentrantLock;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let lock = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/ReentrantLock;".to_owned(),
        name: "lock".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let try_lock = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/ReentrantLock;".to_owned(),
        name: "tryLock".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let unlock = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/locks/ReentrantLock;".to_owned(),
        name: "unlock".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let object = DexValue::Reference(std::rc::Rc::from("lock"));

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![object.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&lock, Some(&test_invocation(vec![object.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&try_lock, Some(&test_invocation(vec![object.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&unlock, Some(&test_invocation(vec![object]))),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_atomic_integer_constructor_returns_void() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let increment_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "incrementAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_and_increment = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "getAndIncrement".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let decrement_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "decrementAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let add_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "addAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_and_add = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "getAndAdd".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZII".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned()],
        },
    };
    let invocation = test_invocation(vec![DexValue::Reference(std::rc::Rc::from("counter"))]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&increment_and_get, Some(&invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&increment_and_get, Some(&invocation)),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(&get_and_increment, Some(&invocation)),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(&decrement_and_get, Some(&invocation)),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("counter")),
                DexValue::Int(10),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&invocation)),
        Some(DexExecutionResult::Int(10))
    );
    assert_eq!(
        program.invoke_method(
            &add_and_get,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("counter")),
                DexValue::Int(3),
            ]))
        ),
        Some(DexExecutionResult::Int(13))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_add,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("counter")),
                DexValue::Int(2),
            ]))
        ),
        Some(DexExecutionResult::Int(13))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("counter")),
                DexValue::Int(15),
                DexValue::Int(20),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&invocation)),
        Some(DexExecutionResult::Int(20))
    );
}

#[test]
fn builtin_atomic_integer_int_constructor_stores_initial_value() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let increment_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;".to_owned(),
        name: "incrementAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("counter")),
        DexValue::Int(41),
    ]);
    let counter_invocation =
        test_invocation(vec![DexValue::Reference(std::rc::Rc::from("counter"))]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&increment_and_get, Some(&counter_invocation)),
        Some(DexExecutionResult::Int(42))
    );
}

#[test]
fn builtin_atomic_reference_constructor_stores_initial_value() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReference;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let object = DexValue::Reference(std::rc::Rc::from("atomic-ref"));
    let value = DexValue::Reference(std::rc::Rc::from("initial"));
    let invocation = test_invocation(vec![object.clone(), value.clone()]);
    let null_object = DexValue::Reference(std::rc::Rc::from("atomic-null-ref"));
    let null_invocation = test_invocation(vec![null_object.clone(), DexValue::Int(0)]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&method, Some(&null_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .atomic_reference_values
            .get(&map_identity_key(&object)),
        Some(&value)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .collections
            .borrow()
            .atomic_reference_values
            .get(&map_identity_key(&null_object)),
        Some(&DexValue::Null)
    );
}

#[test]
fn builtin_atomic_reference_get_and_set_round_trip_values() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReference;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReference;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReference;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let get_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReference;".to_owned(),
        name: "getAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReference;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let object = DexValue::Reference(std::rc::Rc::from("atomic-ref"));
    let object_invocation = test_invocation(vec![object.clone()]);
    let value = DexValue::Reference(std::rc::Rc::from("updated"));
    let next_value = DexValue::Reference(std::rc::Rc::from("next"));
    let final_value = DexValue::Reference(std::rc::Rc::from("final"));

    assert_eq!(
        program.invoke_method(&get, Some(&object_invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&constructor, Some(&object_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&object_invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![object.clone(), value.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&object_invocation)),
        Some(DexExecutionResult::Value(value))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                object.clone(),
                DexValue::Null,
                next_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                object.clone(),
                DexValue::Reference(std::rc::Rc::from("updated")),
                next_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&object_invocation)),
        Some(DexExecutionResult::Value(next_value))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_set,
            Some(&test_invocation(vec![object.clone(), final_value.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("next")
        )))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&object_invocation)),
        Some(DexExecutionResult::Value(final_value))
    );
}

#[test]
fn builtin_atomic_reference_array_stores_slots() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let length = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;".to_owned(),
        name: "length".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/lang/Object;".to_owned()],
        },
    };
    let get_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;".to_owned(),
        name: "getAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/lang/Object;".to_owned()],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZILL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let array = DexValue::Reference(std::rc::Rc::from("atomic-array"));
    let value = DexValue::Reference(std::rc::Rc::from("stored"));
    let next_value = DexValue::Reference(std::rc::Rc::from("next"));
    let final_value = DexValue::Reference(std::rc::Rc::from("final"));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(2)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&length, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(1),
                value.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(1)]))
        ),
        Some(DexExecutionResult::Value(value.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(1),
                DexValue::Null,
                next_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(1),
                value,
                next_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![array, DexValue::Int(1)]))),
        Some(DexExecutionResult::Value(next_value))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_set,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("atomic-array")),
                DexValue::Int(1),
                final_value.clone()
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("next")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from("atomic-array")),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Value(final_value))
    );
}

#[test]
fn builtin_atomic_reference_field_updater_get_reads_reached_state_field() {
    let program = DexProgram::new(Vec::new());
    let new_updater = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: "newUpdater".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLLL".to_owned(),
            return_type: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
            parameters: vec![
                "Ljava/lang/Class;".to_owned(),
                "Ljava/lang/Class;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let lazy_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: "lazySet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let get_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: "getAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let holder = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("LJ1/a;"),
    });
    let updater = DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;:LJ1/a;._state",
    ));
    let field = DexFieldId {
        class_descriptor: "LJ1/a;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "_state".to_owned(),
    };
    let value = DexValue::Reference(std::rc::Rc::from(
        "Landroidx/lifecycle/l;.b:Landroidx/lifecycle/l;",
    ));
    let next_value = DexValue::Reference(std::rc::Rc::from(
        "Landroidx/lifecycle/l;.c:Landroidx/lifecycle/l;",
    ));
    let Some(DexExecutionResult::Value(created_updater)) = program.invoke_method(
        &new_updater,
        Some(&test_invocation(vec![
            DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:LJ1/a;")),
            DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Ljava/lang/Object;")),
            DexValue::String(std::rc::Rc::from("_state")),
        ])),
    ) else {
        panic!("AtomicReferenceFieldUpdater.newUpdater should return an updater reference");
    };
    let invocation = test_invocation(vec![updater.clone(), holder.clone()]);
    let created_invocation = test_invocation(vec![created_updater.clone(), holder.clone()]);
    let set_invocation = test_invocation(vec![created_updater, holder.clone(), next_value.clone()]);

    assert_eq!(
        program.invoke_method(&get, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert!(program.write_stored_instance_field(&holder, &field, value.clone()));
    assert_eq!(
        program.invoke_method(&get, Some(&invocation)),
        Some(DexExecutionResult::Value(value.clone()))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&created_invocation)),
        Some(DexExecutionResult::Value(value.clone()))
    );
    assert_eq!(
        program.invoke_method(&set, Some(&set_invocation)),
        Some(DexExecutionResult::Void)
    );
    // cite: libcore AtomicReferenceFieldUpdater.java#lazySet
    assert_eq!(
        program.invoke_method(
            &lazy_set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                next_value.clone(),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                value.clone(),
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                next_value.clone(),
                value.clone(),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&created_invocation)),
        Some(DexExecutionResult::Value(value.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_set,
            Some(&test_invocation(vec![updater, holder, next_value.clone(),])),
        ),
        Some(DexExecutionResult::Value(value))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&created_invocation)),
        Some(DexExecutionResult::Value(next_value))
    );
}

#[test]
fn builtin_atomic_integer_field_updater_reads_writes_and_compares_int_fields() {
    let program = DexProgram::new(Vec::new());
    let new_updater = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "newUpdater".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
            parameters: vec![
                "Ljava/lang/Class;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned(), "I".to_owned()],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLII".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let increment_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "incrementAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let get_and_increment = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "getAndIncrement".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let get_and_decrement = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "getAndDecrement".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let add_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "addAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned(), "I".to_owned()],
        },
    };
    let decrement_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;".to_owned(),
        name: "decrementAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let holder = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/Holder;"),
    });
    let field = DexFieldId {
        class_descriptor: "Lexample/Holder;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "state".to_owned(),
    };

    let Some(DexExecutionResult::Value(updater)) = program.invoke_method(
        &new_updater,
        Some(&test_invocation(vec![
            DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Lexample/Holder;")),
            DexValue::String(std::rc::Rc::from("state")),
        ])),
    ) else {
        panic!("AtomicIntegerFieldUpdater.newUpdater should return an updater reference");
    };

    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Int(5),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&holder, &field),
        Some(DexValue::Int(5))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Int(4),
                DexValue::Int(7),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Int(5),
                DexValue::Int(7),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &increment_and_get,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Int(8))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_increment,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Int(8))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_decrement,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Int(9))
    );
    assert_eq!(
        program.invoke_method(
            &decrement_and_get,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        program.invoke_method(
            &add_and_get,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Int(11))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![updater, holder]))),
        Some(DexExecutionResult::Int(11))
    );
}

#[test]
fn builtin_atomic_long_field_updater_reads_writes_and_compares_long_fields() {
    let program = DexProgram::new(Vec::new());
    let new_updater = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "newUpdater".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLL".to_owned(),
            return_type: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
            parameters: vec![
                "Ljava/lang/Class;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JL".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let get_and_increment = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "getAndIncrement".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JL".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let increment_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "incrementAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JL".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let add_and_get = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "addAndGet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JLJ".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned(), "J".to_owned()],
        },
    };
    let set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned(), "J".to_owned()],
        },
    };
    let compare_and_set = DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;".to_owned(),
        name: "compareAndSet".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLJJ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "J".to_owned(),
                "J".to_owned(),
            ],
        },
    };
    let holder = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/Holder;"),
    });

    let Some(DexExecutionResult::Value(updater)) = program.invoke_method(
        &new_updater,
        Some(&test_invocation(vec![
            DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Lexample/Holder;")),
            DexValue::String(std::rc::Rc::from("counter")),
        ])),
    ) else {
        panic!("AtomicLongFieldUpdater.newUpdater should return an updater reference");
    };

    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(0)))
    );
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Long(5),
                DexValue::Long(5),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &compare_and_set,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Long(5),
                DexValue::Long(5),
                DexValue::Long(8),
                DexValue::Long(8),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_increment,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(8)))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(9)))
    );
    assert_eq!(
        program.invoke_method(
            &increment_and_get,
            Some(&test_invocation(vec![updater.clone(), holder.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(10)))
    );
    assert_eq!(
        program.invoke_method(
            &add_and_get,
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Long(4),
                DexValue::Long(4),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(14)))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&test_invocation(vec![updater, holder]))),
        Some(DexExecutionResult::Value(DexValue::Long(14)))
    );
}

#[test]
fn builtin_unsafe_object_field_offset_drives_compare_and_swap_object() {
    let program = DexProgram::new(Vec::new());
    let object_field_offset = DexMethodId {
        class_descriptor: "Lsun/misc/Unsafe;".to_owned(),
        name: "objectFieldOffset".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JL".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["Ljava/lang/reflect/Field;".to_owned()],
        },
    };
    let compare_and_swap_object = DexMethodId {
        class_descriptor: "Lsun/misc/Unsafe;".to_owned(),
        name: "compareAndSwapObject".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLJLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "J".to_owned(),
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let put_object_volatile = DexMethodId {
        class_descriptor: "Lsun/misc/Unsafe;".to_owned(),
        name: "putObjectVolatile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLJL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "J".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let get_object_volatile = DexMethodId {
        class_descriptor: "Lsun/misc/Unsafe;".to_owned(),
        name: "getObjectVolatile".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLJ".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned(), "J".to_owned()],
        },
    };
    let get_and_set_object = DexMethodId {
        class_descriptor: "Lsun/misc/Unsafe;".to_owned(),
        name: "getAndSetObject".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLJL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "J".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    let unsafe_value = DexValue::Reference(std::rc::Rc::from("Lsun/misc/Unsafe;:theUnsafe"));
    let field = DexFieldId {
        class_descriptor: "Lexample/Holder;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "_state".to_owned(),
    };
    let field_reference = DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/reflect/Field;:Lexample/Holder;:_state:Ljava/lang/Object;:0",
    ));
    let holder = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lexample/Holder;"),
    });
    let next = DexValue::Reference(std::rc::Rc::from("Lexample/State;.ready"));
    let later = DexValue::Reference(std::rc::Rc::from("Lexample/State;.later"));
    let final_value = DexValue::Reference(std::rc::Rc::from("Lexample/State;.final"));

    let Some(DexExecutionResult::Value(DexValue::Long(offset))) = program.invoke_method(
        &object_field_offset,
        Some(&test_invocation(vec![
            unsafe_value.clone(),
            field_reference,
        ])),
    ) else {
        panic!("objectFieldOffset should return a long offset");
    };

    assert_eq!(
        program.invoke_method(
            &compare_and_swap_object,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(offset),
                DexValue::Long(offset),
                DexValue::Null,
                next.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&holder, &field),
        Some(next)
    );
    assert_eq!(
        program.invoke_method(
            &put_object_volatile,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(offset),
                DexValue::Long(offset),
                later.clone(),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&holder, &field),
        Some(later.clone())
    );
    assert_eq!(
        program.invoke_method(
            &get_and_set_object,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(offset),
                DexValue::Long(offset),
                final_value.clone(),
            ])),
        ),
        Some(DexExecutionResult::Value(later))
    );
    assert_eq!(
        program.invoke_method(
            &get_object_volatile,
            Some(&test_invocation(vec![
                unsafe_value,
                holder,
                DexValue::Long(offset),
                DexValue::Long(offset),
            ])),
        ),
        Some(DexExecutionResult::Value(final_value))
    );
}

// cite: libcore Unsafe.java#compareAndSwapObject, getObjectVolatile
#[test]
fn builtin_unsafe_object_field_holding_a_zero_constant_reads_and_swaps_as_null() {
    let program = DexProgram::new(Vec::new());
    let holder = program.allocate_object("Lexample/Holder;".to_owned());
    let field = DexFieldId {
        class_descriptor: "Lexample/Holder;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "_state".to_owned(),
    };
    assert!(program.write_stored_instance_field(&holder, &field, DexValue::Int(0)));
    let Some(DexExecutionResult::Value(DexValue::Long(offset))) = program.invoke_builtin_method(
        &unsafe_method("objectFieldOffset", "J", &["Ljava/lang/reflect/Field;"]),
        Some(&test_invocation(vec![
            unsafe_receiver(),
            DexValue::Reference(std::rc::Rc::from(
                "Ljava/lang/reflect/Field;:Lexample/Holder;:_state:Ljava/lang/Object;:0",
            )),
        ])),
    ) else {
        panic!("objectFieldOffset should return a long offset");
    };
    let slot = vec![
        unsafe_receiver(),
        holder.clone(),
        DexValue::Long(offset),
        DexValue::Long(offset),
    ];
    let ready = DexValue::Reference(std::rc::Rc::from("Lexample/State;.ready"));
    let mut swap = slot.clone();
    swap.extend([DexValue::Null, ready.clone()]);

    assert_eq!(
        program.invoke_builtin_method(
            &unsafe_method(
                "getObjectVolatile",
                "Ljava/lang/Object;",
                &["Ljava/lang/Object;", "J"],
            ),
            Some(&test_invocation(slot)),
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_builtin_method(
            &unsafe_method(
                "compareAndSwapObject",
                "Z",
                &[
                    "Ljava/lang/Object;",
                    "J",
                    "Ljava/lang/Object;",
                    "Ljava/lang/Object;",
                ],
            ),
            Some(&test_invocation(swap)),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&holder, &field),
        Some(ready)
    );
}

// cite: libcore Unsafe.java#getIntVolatile, putIntVolatile, compareAndSwapInt, getLongVolatile, putLongVolatile, compareAndSwapLong
#[test]
fn builtin_unsafe_int_and_long_volatile_and_cas_update_instance_fields() {
    let program = DexProgram::new(Vec::new());
    let method = |name: &str, shorty: &str, ret: &str, params: &[&str]| DexMethodId {
        class_descriptor: "Lsun/misc/Unsafe;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: shorty.to_owned(),
            return_type: ret.to_owned(),
            parameters: params.iter().map(|s| (*s).to_owned()).collect(),
        },
    };
    let object_field_offset = method(
        "objectFieldOffset",
        "JL",
        "J",
        &["Ljava/lang/reflect/Field;"],
    );
    let get_int_volatile = method("getIntVolatile", "ILJ", "I", &["Ljava/lang/Object;", "J"]);
    let put_int_volatile = method(
        "putIntVolatile",
        "VLJI",
        "V",
        &["Ljava/lang/Object;", "J", "I"],
    );
    let cas_int = method(
        "compareAndSwapInt",
        "ZLJII",
        "Z",
        &["Ljava/lang/Object;", "J", "I", "I"],
    );
    let get_and_add_int = method(
        "getAndAddInt",
        "ILJI",
        "I",
        &["Ljava/lang/Object;", "J", "I"],
    );
    let get_long_volatile = method("getLongVolatile", "JLJ", "J", &["Ljava/lang/Object;", "J"]);
    let put_long_volatile = method(
        "putLongVolatile",
        "VLJJ",
        "V",
        &["Ljava/lang/Object;", "J", "J"],
    );
    let cas_long = method(
        "compareAndSwapLong",
        "ZLJJJ",
        "Z",
        &["Ljava/lang/Object;", "J", "J", "J"],
    );

    let unsafe_value = DexValue::Reference(std::rc::Rc::from("Lsun/misc/Unsafe;:theUnsafe"));
    let holder = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Lexample/Counter;"),
    });
    let int_field_ref = DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/reflect/Field;:Lexample/Counter;:count:I:0",
    ));
    let long_field_ref = DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/reflect/Field;:Lexample/Counter;:stamp:J:0",
    ));

    let Some(DexExecutionResult::Value(DexValue::Long(int_off))) = program.invoke_method(
        &object_field_offset,
        Some(&test_invocation(vec![unsafe_value.clone(), int_field_ref])),
    ) else {
        panic!("expected int field offset");
    };
    let Some(DexExecutionResult::Value(DexValue::Long(long_off))) = program.invoke_method(
        &object_field_offset,
        Some(&test_invocation(vec![unsafe_value.clone(), long_field_ref])),
    ) else {
        panic!("expected long field offset");
    };

    assert_eq!(
        program.invoke_method(
            &get_int_volatile,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(int_off),
                DexValue::Long(int_off),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &cas_int,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(int_off),
                DexValue::Long(int_off),
                DexValue::Int(0),
                DexValue::Int(5),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &cas_int,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(int_off),
                DexValue::Long(int_off),
                DexValue::Int(0),
                DexValue::Int(9),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &get_and_add_int,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(int_off),
                DexValue::Long(int_off),
                DexValue::Int(3),
            ])),
        ),
        Some(DexExecutionResult::Int(5))
    );
    assert_eq!(
        program.invoke_method(
            &put_int_volatile,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(int_off),
                DexValue::Long(int_off),
                DexValue::Int(42),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_int_volatile,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(int_off),
                DexValue::Long(int_off),
            ])),
        ),
        Some(DexExecutionResult::Int(42))
    );

    assert_eq!(
        program.invoke_method(
            &get_long_volatile,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(long_off),
                DexValue::Long(long_off),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(0)))
    );
    assert_eq!(
        program.invoke_method(
            &cas_long,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(long_off),
                DexValue::Long(long_off),
                DexValue::Long(0),
                DexValue::Long(0),
                DexValue::Long(1234),
                DexValue::Long(1234),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &put_long_volatile,
            Some(&test_invocation(vec![
                unsafe_value.clone(),
                holder.clone(),
                DexValue::Long(long_off),
                DexValue::Long(long_off),
                DexValue::Long(9876),
                DexValue::Long(9876),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_long_volatile,
            Some(&test_invocation(vec![
                unsafe_value,
                holder,
                DexValue::Long(long_off),
                DexValue::Long(long_off),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(9876)))
    );
}

// cite: libcore Reference.java#get
#[test]
fn builtin_weak_reference_get_returns_null_when_unset_and_referent_when_initialized() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let weak_reference_get = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let reference_get = DexMethodId {
        class_descriptor: "Ljava/lang/ref/Reference;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let weak_reference = DexValue::Reference(std::rc::Rc::from("weak-reference"));
    let referent = DexValue::Reference(std::rc::Rc::from("referent"));
    let constructor_invocation = test_invocation(vec![weak_reference.clone(), referent.clone()]);
    let get_invocation = test_invocation(vec![weak_reference]);

    assert_eq!(
        program.invoke_method(&weak_reference_get, None),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&reference_get, None),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&constructor, Some(&constructor_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&weak_reference_get, Some(&get_invocation)),
        Some(DexExecutionResult::Value(referent))
    );
}

#[test]
fn builtin_reference_clear_makes_a_subsequent_get_return_null() {
    // cite: libcore Reference.java#clear
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let clear = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "clear".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let weak_reference_get = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let weak_reference = DexValue::Reference(std::rc::Rc::from("clearable-weak-reference"));
    let referent = DexValue::Reference(std::rc::Rc::from("referent"));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![weak_reference.clone(), referent]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&clear, Some(&test_invocation(vec![weak_reference.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &weak_reference_get,
            Some(&test_invocation(vec![weak_reference]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn builtin_reference_queue_and_queued_weak_reference_are_supported() {
    let program = DexProgram::new(Vec::new());
    let queue_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/ref/ReferenceQueue;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let poll = DexMethodId {
        class_descriptor: "Ljava/lang/ref/ReferenceQueue;".to_owned(),
        name: "poll".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/ref/Reference;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let weak_reference_constructor = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/ref/ReferenceQueue;".to_owned(),
            ],
        },
    };
    let weak_reference_get = DexMethodId {
        class_descriptor: "Ljava/lang/ref/WeakReference;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let queue = DexValue::Reference(std::rc::Rc::from("reference-queue"));
    let weak_reference = DexValue::Reference(std::rc::Rc::from("queued-weak-reference"));
    let referent = DexValue::Reference(std::rc::Rc::from("referent"));

    assert_eq!(
        program.invoke_method(
            &queue_constructor,
            Some(&test_invocation(vec![queue.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&poll, Some(&test_invocation(vec![queue.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &weak_reference_constructor,
            Some(&test_invocation(vec![
                weak_reference.clone(),
                referent.clone(),
                queue,
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &weak_reference_get,
            Some(&test_invocation(vec![weak_reference]))
        ),
        Some(DexExecutionResult::Value(referent))
    );
}

// cite: libcore SecurityException.java#SecurityException
#[test]
fn security_exception_constructors_and_message_match_libcore() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let ex_default = program.allocate_object("Ljava/lang/SecurityException;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/lang/SecurityException;",
            "<init>",
            "V",
            vec![],
            vec![ex_default.clone()],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Ljava/lang/Class;",
            "isInstance",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Ljava/lang/Class;:Ljava/lang/RuntimeException;"
                )),
                ex_default,
            ],
        ),
        Some(DexExecutionResult::Int(1))
    );

    let ex_msg = program.allocate_object("Ljava/lang/SecurityException;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/lang/SecurityException;",
            "<init>",
            "V",
            vec!["Ljava/lang/String;"],
            vec![
                ex_msg.clone(),
                DexValue::String(std::rc::Rc::from("Provider must grant uri permissions")),
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Ljava/lang/Throwable;",
            "getMessage",
            "Ljava/lang/String;",
            vec![],
            vec![ex_msg.clone()],
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("Provider must grant uri permissions")
        )))
    );

    let ex_cause = program.allocate_object("Ljava/lang/SecurityException;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/lang/SecurityException;",
            "<init>",
            "V",
            vec!["Ljava/lang/String;", "Ljava/lang/Throwable;"],
            vec![
                ex_cause.clone(),
                DexValue::String(std::rc::Rc::from("wrapped")),
                ex_msg,
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Ljava/lang/Throwable;",
            "getMessage",
            "Ljava/lang/String;",
            vec![],
            vec![ex_cause],
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("wrapped")
        )))
    );
}

// cite: libcore ConcurrentLinkedQueue.java#ConcurrentLinkedQueue, offer, add, poll, peek, isEmpty, size, contains, remove, clear, addAll, iterator, toArray
#[test]
fn concurrent_linked_queue_fifo_null_checks_and_collection_ops_match_libcore() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let q = program.allocate_object("Ljava/util/concurrent/ConcurrentLinkedQueue;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/lang/Class;",
            "isInstance",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![
                DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Ljava/util/Queue;")),
                q.clone(),
            ],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/lang/Class;",
            "isInstance",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Ljava/lang/Class;:Ljava/util/AbstractQueue;"
                )),
                q.clone(),
            ],
        ),
        Some(DexExecutionResult::Int(1))
    );

    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "<init>",
            "V",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "isEmpty",
            "Z",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "poll",
            "Ljava/lang/Object;",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );

    match invoke(
        "Ljava/util/concurrent/ConcurrentLinkedQueue;",
        "offer",
        "Z",
        vec!["Ljava/lang/Object;"],
        vec![q.clone(), DexValue::Null],
    ) {
        Some(DexExecutionResult::Throw(DexValue::Object(obj))) => {
            assert_eq!(
                obj.class_descriptor.as_ref(),
                "Ljava/lang/NullPointerException;"
            );
        }
        other => panic!("expected NullPointerException on offer(null), got {other:?}"),
    }

    let a = DexValue::String(std::rc::Rc::from("alpha"));
    let b = DexValue::String(std::rc::Rc::from("beta"));
    let c = DexValue::String(std::rc::Rc::from("gamma"));
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "offer",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![q.clone(), a.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "add",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![q.clone(), b.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "offer",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![q.clone(), c.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "size",
            "I",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "contains",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![q.clone(), DexValue::Null],
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "contains",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![q.clone(), b.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "remove",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![q.clone(), b],
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "peek",
            "Ljava/lang/Object;",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Value(a.clone()))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "poll",
            "Ljava/lang/Object;",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Value(a))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "poll",
            "Ljava/lang/Object;",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Value(c))
    );
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/ConcurrentLinkedQueue;",
            "isEmpty",
            "Z",
            vec![],
            vec![q.clone()],
        ),
        Some(DexExecutionResult::Int(1))
    );

    match invoke(
        "Ljava/util/concurrent/ConcurrentLinkedQueue;",
        "addAll",
        "Z",
        vec!["Ljava/util/Collection;"],
        vec![q.clone(), q],
    ) {
        Some(DexExecutionResult::Throw(DexValue::Object(obj))) => {
            assert_eq!(
                obj.class_descriptor.as_ref(),
                "Ljava/lang/IllegalArgumentException;"
            );
        }
        other => panic!("expected IllegalArgumentException on addAll(this), got {other:?}"),
    }
}

// cite: libcore ThreadPoolExecutor.java#execute
// cite: libcore AbstractExecutorService.java#AbstractExecutorService
#[test]
fn thread_pool_executor_schedules_worker_thread_and_guest_executor_is_not_hijacked() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class_descriptor: &str,
                  name: &str,
                  return_type: &str,
                  parameters: Vec<&str>,
                  args: Vec<DexValue>| {
        let mut shorty = String::new();
        shorty.push(return_type.chars().next().unwrap_or('V'));
        for p in &parameters {
            shorty.push(p.chars().next().unwrap_or('L'));
        }
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let pool = match invoke(
        "Ljava/util/concurrent/Executors;",
        "newFixedThreadPool",
        "Ljava/util/concurrent/ExecutorService;",
        vec!["I"],
        vec![DexValue::Int(2)],
    ) {
        Some(DexExecutionResult::Value(v)) => v,
        other => panic!("expected pool executor, got {other:?}"),
    };
    let runnable = program.allocate_object("Ljava/lang/Runnable;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/Executor;",
            "execute",
            "V",
            vec!["Ljava/lang/Runnable;"],
            vec![pool, runnable.clone()],
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(
        program
            .runtime
            .vm
            .borrow()
            .main_thread_tasks
            .iter()
            .any(|task| matches!(task, MainThreadTask::StartThread { .. })),
        "pool executor should schedule runnable on a background Thread, not main Handler"
    );

    let guest_executor = program.allocate_object("Lcom/example/CustomExecutor;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/Executor;",
            "execute",
            "V",
            vec!["Ljava/lang/Runnable;"],
            vec![guest_executor, runnable],
        ),
        None
    );

    let abstract_exec =
        program.allocate_object("Ljava/util/concurrent/AbstractExecutorService;".to_owned());
    assert_eq!(
        invoke(
            "Ljava/util/concurrent/AbstractExecutorService;",
            "<init>",
            "V",
            vec![],
            vec![abstract_exec],
        ),
        Some(DexExecutionResult::Void)
    );
}

fn unsafe_method(name: &str, ret: &str, params: &[&str]) -> DexMethodId {
    test_method("Lsun/misc/Unsafe;", name, ret, params)
}

fn unsafe_receiver() -> DexValue {
    DexValue::Reference(std::rc::Rc::from("Lsun/misc/Unsafe;:theUnsafe"))
}

fn class_value(descriptor: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
}

fn expect_int(result: Option<DexExecutionResult>) -> i32 {
    match result {
        Some(DexExecutionResult::Int(value)) => value,
        other => panic!("expected an int result, got {other:?}"),
    }
}

// cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale
#[test]
fn builtin_unsafe_array_base_offset_and_index_scale_follow_component_size() {
    let program = DexProgram::new(Vec::new());
    let base = unsafe_method("arrayBaseOffset", "I", &["Ljava/lang/Class;"]);
    let scale = unsafe_method("arrayIndexScale", "I", &["Ljava/lang/Class;"]);

    for (array, expected_scale) in [
        ("[Z", 1),
        ("[B", 1),
        ("[C", 2),
        ("[S", 2),
        ("[I", 4),
        ("[F", 4),
        ("[Ljava/lang/Object;", 4),
        ("[[I", 4),
        ("[J", 8),
        ("[D", 8),
    ] {
        let arguments = vec![unsafe_receiver(), class_value(array)];
        assert_eq!(
            expect_int(program.invoke_method(&scale, Some(&test_invocation(arguments.clone())))),
            expected_scale,
            "scale of {array}"
        );
        let offset = expect_int(program.invoke_method(&base, Some(&test_invocation(arguments))));
        assert!(
            offset > 0 && offset % expected_scale == 0,
            "base offset {offset} of {array}"
        );
    }

    assert_eq!(
        program.invoke_method(
            &scale,
            Some(&test_invocation(vec![
                unsafe_receiver(),
                class_value("Ljava/lang/String;")
            ]))
        ),
        None
    );
}

// cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale, getObjectVolatile, putObjectVolatile, compareAndSwapObject, getAndSetObject
#[test]
fn builtin_unsafe_object_array_slots_follow_base_offset_and_index_scale() {
    let program = DexProgram::new(Vec::new());
    let base = unsafe_method("arrayBaseOffset", "I", &["Ljava/lang/Class;"]);
    let scale = unsafe_method("arrayIndexScale", "I", &["Ljava/lang/Class;"]);
    let get = unsafe_method(
        "getObjectVolatile",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;", "J"],
    );
    let put = unsafe_method(
        "putOrderedObject",
        "V",
        &["Ljava/lang/Object;", "J", "Ljava/lang/Object;"],
    );
    let cas = unsafe_method(
        "compareAndSwapObject",
        "Z",
        &[
            "Ljava/lang/Object;",
            "J",
            "Ljava/lang/Object;",
            "Ljava/lang/Object;",
        ],
    );
    let get_and_set = unsafe_method(
        "getAndSetObject",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;", "J", "Ljava/lang/Object;"],
    );
    let array_class = class_value("[Lexample/State;");
    let base_offset = i64::from(expect_int(program.invoke_method(
        &base,
        Some(&test_invocation(vec![
            unsafe_receiver(),
            array_class.clone(),
        ])),
    )));
    let index_scale = i64::from(expect_int(program.invoke_method(
        &scale,
        Some(&test_invocation(vec![unsafe_receiver(), array_class])),
    )));
    let array = program
        .allocate_array("[Lexample/State;".to_owned(), 3)
        .expect("allocate a three element array");
    let slot = |index: i64| base_offset + index * index_scale;
    let arguments = |offset: i64, rest: Vec<DexValue>| {
        let mut values = vec![
            unsafe_receiver(),
            array.clone(),
            DexValue::Long(offset),
            DexValue::Long(offset),
        ];
        values.extend(rest);
        test_invocation(values)
    };
    let ready = DexValue::Reference(std::rc::Rc::from("Lexample/State;.ready"));
    let later = DexValue::Reference(std::rc::Rc::from("Lexample/State;.later"));
    let last = DexValue::Reference(std::rc::Rc::from("Lexample/State;.last"));

    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(1), vec![]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        expect_int(program.invoke_method(
            &cas,
            Some(&arguments(slot(1), vec![DexValue::Int(0), ready.clone()]))
        )),
        1
    );
    assert_eq!(
        expect_int(program.invoke_method(
            &cas,
            Some(&arguments(slot(1), vec![DexValue::Int(0), later.clone()]))
        )),
        0
    );
    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(1), vec![]))),
        Some(DexExecutionResult::Value(ready.clone()))
    );
    assert_eq!(
        program.invoke_method(&get_and_set, Some(&arguments(slot(1), vec![later.clone()]))),
        Some(DexExecutionResult::Value(ready))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(1), vec![]))),
        Some(DexExecutionResult::Value(later))
    );
    assert_eq!(
        program.invoke_method(&put, Some(&arguments(slot(2), vec![last.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(2), vec![]))),
        Some(DexExecutionResult::Value(last))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(0), vec![]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(3), vec![]))),
        None
    );
    assert_eq!(
        program.invoke_method(&get, Some(&arguments(slot(0) + 1, vec![]))),
        None
    );
}

// cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale, getIntVolatile, putIntVolatile, compareAndSwapInt, getAndAddInt, getLongVolatile, putLongVolatile, compareAndSwapLong, getAndAddLong
#[test]
fn builtin_unsafe_int_and_long_array_slots_follow_base_offset_and_index_scale() {
    let program = DexProgram::new(Vec::new());
    let base = unsafe_method("arrayBaseOffset", "I", &["Ljava/lang/Class;"]);
    let scale = unsafe_method("arrayIndexScale", "I", &["Ljava/lang/Class;"]);
    let get_int = unsafe_method("getIntVolatile", "I", &["Ljava/lang/Object;", "J"]);
    let put_int = unsafe_method("putIntVolatile", "V", &["Ljava/lang/Object;", "J", "I"]);
    let cas_int = unsafe_method(
        "compareAndSwapInt",
        "Z",
        &["Ljava/lang/Object;", "J", "I", "I"],
    );
    let add_int = unsafe_method("getAndAddInt", "I", &["Ljava/lang/Object;", "J", "I"]);
    let get_long = unsafe_method("getLongVolatile", "J", &["Ljava/lang/Object;", "J"]);
    let put_long = unsafe_method("putLongVolatile", "V", &["Ljava/lang/Object;", "J", "J"]);
    let cas_long = unsafe_method(
        "compareAndSwapLong",
        "Z",
        &["Ljava/lang/Object;", "J", "J", "J"],
    );
    let add_long = unsafe_method("getAndAddLong", "J", &["Ljava/lang/Object;", "J", "J"]);
    let offsets = |descriptor: &str| {
        let class = class_value(descriptor);
        (
            i64::from(expect_int(program.invoke_method(
                &base,
                Some(&test_invocation(vec![unsafe_receiver(), class.clone()])),
            ))),
            i64::from(expect_int(program.invoke_method(
                &scale,
                Some(&test_invocation(vec![unsafe_receiver(), class])),
            ))),
        )
    };

    let ints = program
        .allocate_array("[I".to_owned(), 3)
        .expect("allocate an int array");
    let (int_base, int_scale) = offsets("[I");
    let int_slot = int_base + int_scale;
    let int_args = |offset: i64, rest: Vec<DexValue>| {
        let mut values = vec![
            unsafe_receiver(),
            ints.clone(),
            DexValue::Long(offset),
            DexValue::Long(offset),
        ];
        values.extend(rest);
        test_invocation(values)
    };
    assert_eq!(
        program.invoke_method(&get_int, Some(&int_args(int_slot, vec![]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&put_int, Some(&int_args(int_slot, vec![DexValue::Int(7)]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        expect_int(program.invoke_method(
            &cas_int,
            Some(&int_args(
                int_slot,
                vec![DexValue::Int(7), DexValue::Int(9)]
            ))
        )),
        1
    );
    assert_eq!(
        expect_int(program.invoke_method(
            &cas_int,
            Some(&int_args(
                int_slot,
                vec![DexValue::Int(7), DexValue::Int(1)]
            ))
        )),
        0
    );
    assert_eq!(
        program.invoke_method(&add_int, Some(&int_args(int_slot, vec![DexValue::Int(5)]))),
        Some(DexExecutionResult::Int(9))
    );
    assert_eq!(
        program.invoke_method(&get_int, Some(&int_args(int_slot, vec![]))),
        Some(DexExecutionResult::Int(14))
    );
    assert_eq!(
        program.invoke_method(&get_int, Some(&int_args(int_base, vec![]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&get_long, Some(&int_args(int_slot, vec![]))),
        None
    );

    let longs = program
        .allocate_array("[J".to_owned(), 2)
        .expect("allocate a long array");
    let (long_base, long_scale) = offsets("[J");
    let long_slot = long_base + long_scale;
    let long_args = |offset: i64, rest: Vec<DexValue>| {
        let mut values = vec![
            unsafe_receiver(),
            longs.clone(),
            DexValue::Long(offset),
            DexValue::Long(offset),
        ];
        values.extend(rest);
        test_invocation(values)
    };
    assert_eq!(
        program.invoke_method(
            &put_long,
            Some(&long_args(
                long_slot,
                vec![DexValue::Long(5), DexValue::Long(5)]
            ))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_long, Some(&long_args(long_slot, vec![]))),
        Some(DexExecutionResult::Value(DexValue::Long(5)))
    );
    assert_eq!(
        expect_int(program.invoke_method(
            &cas_long,
            Some(&long_args(
                long_slot,
                vec![
                    DexValue::Long(5),
                    DexValue::Long(5),
                    DexValue::Long(8),
                    DexValue::Long(8)
                ]
            ))
        )),
        1
    );
    assert_eq!(
        program.invoke_method(
            &add_long,
            Some(&long_args(
                long_slot,
                vec![DexValue::Long(2), DexValue::Long(2)]
            ))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(8)))
    );
    assert_eq!(
        program.invoke_method(&get_long, Some(&long_args(long_slot, vec![]))),
        Some(DexExecutionResult::Value(DexValue::Long(10)))
    );
    assert_eq!(
        program.invoke_method(&get_int, Some(&long_args(long_slot, vec![]))),
        None
    );
}

#[test]
fn builtin_atomic_reference_field_updater_treats_dex_zero_as_null() {
    // cite: libcore AtomicReferenceFieldUpdater.java#compareAndSet, get
    let program = DexProgram::new(Vec::new());
    let holder = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("LJ1/b;"),
    });
    let field = DexFieldId {
        class_descriptor: "LJ1/b;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "_closedCause".to_owned(),
    };
    let updater = DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;:LJ1/b;:Ljava/lang/Object;:_closedCause",
    ));
    let token = DexValue::Reference(std::rc::Rc::from("Lio/ktor/utils/io/CloseToken;.x:L;"));
    assert!(program.write_stored_instance_field(&holder, &field, DexValue::Int(0)));
    let method = |name: &str, shorty: &str, return_type: &str, count: usize| DexMethodId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: shorty.to_owned(),
            return_type: return_type.to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned(); count],
        },
    };
    assert_eq!(
        program.invoke_method(
            &method("get", "LL", "Ljava/lang/Object;", 1),
            Some(&test_invocation(vec![updater.clone(), holder.clone()])),
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &method("compareAndSet", "ZLLL", "Z", 3),
            Some(&test_invocation(vec![
                updater.clone(),
                holder.clone(),
                DexValue::Int(0),
                token.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: libcore Executors.java#newScheduledThreadPool
// cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor
#[test]
fn builtin_executors_new_scheduled_thread_pool_accepts_zero_and_rejects_negative_sizes() {
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        "Ljava/util/concurrent/Executors;",
        "newScheduledThreadPool",
        "Ljava/util/concurrent/ScheduledExecutorService;",
        &["I"],
    );
    let create = |size: i32| {
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(size)])))
    };

    assert_eq!(
        create(0),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/util/concurrent/ScheduledExecutorService;.scheduled/0")
        )))
    );
    let Some(DexExecutionResult::Throw(DexValue::Object(exception))) = create(-1) else {
        panic!("a negative pool size should throw");
    };
    assert_eq!(
        exception.class_descriptor.to_string(),
        "Ljava/lang/IllegalArgumentException;"
    );
}

fn new_thread(program: &DexProgram) -> DexValue {
    program.allocate_object_descriptor("Ljava/lang/Thread;")
}

fn thread_call(
    program: &DexProgram,
    signature: &str,
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    call_builtin(program, "Ljava/lang/Thread;", signature, arguments)
}

fn thread_state(program: &DexProgram, thread: &DexValue) -> String {
    match thread_call(
        program,
        "getState()Ljava/lang/Thread$State;",
        vec![thread.clone()],
    ) {
        Some(DexExecutionResult::Value(DexValue::Reference(state))) => state
            .strip_prefix("Ljava/lang/Thread$State;.")
            .expect("a Thread.State constant")
            .to_owned(),
        other => panic!("getState returned {other:?}"),
    }
}

// cite: libcore Thread.java#Thread, getState, isAlive, getThreadGroup, getPriority, isDaemon
#[test]
fn thread_constructor_inherits_from_the_starting_thread_and_state_follows_its_life() {
    let program = DexProgram::new(Vec::new());
    let parent = new_thread(&program);
    let group = program.allocate_object_descriptor("Ljava/lang/ThreadGroup;");
    let group_init = "<init>(Ljava/lang/String;)V";
    assert_eq!(
        call_builtin(
            &program,
            "Ljava/lang/ThreadGroup;",
            group_init,
            vec![group.clone(), string_value("workers")]
        ),
        Some(DexExecutionResult::Void)
    );
    for (signature, value) in [("setPriority(I)V", 7), ("setDaemon(Z)V", 1)] {
        assert_eq!(
            thread_call(
                &program,
                signature,
                vec![parent.clone(), DexValue::Int(value)]
            ),
            Some(DexExecutionResult::Void)
        );
    }
    let thread = new_thread(&program);
    let mut arguments = vec![
        thread.clone(),
        group.clone(),
        DexValue::Null,
        string_value("reader"),
    ];
    arguments.extend(wide_arguments(&[0]));
    program.with_current_guest_thread(parent, || {
        assert_eq!(
            thread_call(
                &program,
                "<init>(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;J)V",
                arguments,
            ),
            Some(DexExecutionResult::Void)
        );
    });
    let ask = |signature: &str| thread_call(&program, signature, vec![thread.clone()]);
    assert_eq!(ask("getName()Ljava/lang/String;"), string_outcome("reader"));
    assert_eq!(ask("getPriority()I"), Some(DexExecutionResult::Int(7)));
    assert_eq!(ask("isDaemon()Z"), Some(DexExecutionResult::Int(1)));
    assert_eq!(
        ask("getThreadGroup()Ljava/lang/ThreadGroup;"),
        Some(DexExecutionResult::Value(group))
    );
    assert_eq!(thread_state(&program, &thread), "NEW");
    assert_eq!(ask("isAlive()Z"), Some(DexExecutionResult::Int(0)));

    assert_eq!(ask("start()V"), Some(DexExecutionResult::Void));
    assert_eq!(thread_state(&program, &thread), "RUNNABLE");
    assert_eq!(ask("isAlive()Z"), Some(DexExecutionResult::Int(1)));

    assert_eq!(ask("join()V"), Some(DexExecutionResult::Void));
    assert_eq!(thread_state(&program, &thread), "TERMINATED");
    assert_eq!(ask("isAlive()Z"), Some(DexExecutionResult::Int(0)));
    assert_eq!(
        ask("getThreadGroup()Ljava/lang/ThreadGroup;"),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

// cite: libcore Thread.java#join, setPriority, getId
#[test]
fn thread_rejects_bad_arguments_with_the_messages_of_libcore() {
    let program = DexProgram::new(Vec::new());
    let thread = new_thread(&program);
    let priority = thread_call(
        &program,
        "setPriority(I)V",
        vec![thread.clone(), DexValue::Int(11)],
    );
    assert_eq!(
        thrown_text(&program, priority),
        "java.lang.IllegalArgumentException: Priority out of range: 11"
    );
    let mut negative = vec![thread.clone()];
    negative.extend(wide_arguments(&[-1]));
    let mut nanos = vec![thread.clone()];
    nanos.extend(wide_arguments(&[0]));
    nanos.push(DexValue::Int(1_000_000));
    for (signature, arguments, message) in [
        ("join(J)V", negative, "timeout value is negative"),
        ("join(JI)V", nanos, "nanosecond timeout value out of range"),
    ] {
        let outcome = thread_call(&program, signature, arguments);
        assert_eq!(
            thrown_text(&program, outcome),
            format!("java.lang.IllegalArgumentException: {message}")
        );
    }
    let ids: std::collections::HashSet<i64> = [
        thread,
        new_thread(&program),
        DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:main")),
    ]
    .into_iter()
    .map(
        |thread| match thread_call(&program, "getId()J", vec![thread]) {
            Some(DexExecutionResult::Value(DexValue::Long(id))) => id,
            other => panic!("getId returned {other:?}"),
        },
    )
    .collect();
    assert_eq!(ids.len(), 3);
}

// cite: libcore Thread.java#join, interrupt, interrupted
// cite: libcore LockSupport.java#park, unpark
#[test]
fn an_interrupt_wakes_a_parked_thread_and_keeps_it_from_parking_again() {
    let program = DexProgram::new(Vec::new());
    let worker = new_thread(&program);
    let other = new_thread(&program);
    for thread in [&worker, &other] {
        thread_call(&program, "start()V", vec![thread.clone()]);
    }
    let as_worker = |class: &str, signature: &str, arguments: Vec<DexValue>| {
        program.with_current_guest_thread(worker.clone(), || {
            call_builtin(&program, class, signature, arguments)
        })
    };
    let park = || {
        as_worker(
            "Ljava/util/concurrent/locks/LockSupport;",
            "park()V",
            Vec::new(),
        )
    };
    let Some(DexExecutionResult::Parked(parked)) = park() else {
        panic!("a thread without a permit parks");
    };
    program.runtime.store_parked_thread(&worker, parked);
    assert_eq!(thread_state(&program, &worker), "WAITING");
    assert_eq!(
        thread_call(&program, "interrupt()V", vec![worker.clone()]),
        Some(DexExecutionResult::Void)
    );
    assert!(!program.runtime.is_thread_parked(&worker));
    assert_eq!(park(), Some(DexExecutionResult::Void));
    let join = as_worker("Ljava/lang/Thread;", "join()V", vec![other.clone()]);
    assert_eq!(
        thrown_text(&program, join),
        "java.lang.InterruptedException"
    );
    let interrupted = || as_worker("Ljava/lang/Thread;", "interrupted()Z", Vec::new());
    assert_eq!(interrupted(), Some(DexExecutionResult::Int(0)));
    assert!(matches!(park(), Some(DexExecutionResult::Parked(_))));

    let Some(DexExecutionResult::Parked(mut joining)) =
        as_worker("Ljava/lang/Thread;", "join()V", vec![other])
    else {
        panic!("joining a live thread parks");
    };
    assert_eq!(joining.park_timeout_nanos(), None);
    assert!(joining.take_retry_invocation());
}

// cite: libcore LockSupport.java#park, parkNanos, parkUntil, unpark, getBlocker, setCurrentBlocker, getThreadId
#[test]
fn every_lock_support_function_is_in_the_class_table_and_parks_the_caller() {
    let program = DexProgram::new(Vec::new());
    let lock_support = "Ljava/util/concurrent/locks/LockSupport;";
    let registry = crate::framework::FrameworkRegistry::global();
    for (name, proto) in [
        ("park", "()V"),
        ("park", "(Ljava/lang/Object;)V"),
        ("parkNanos", "(J)V"),
        ("parkNanos", "(Ljava/lang/Object;J)V"),
        ("parkUntil", "(J)V"),
        ("parkUntil", "(Ljava/lang/Object;J)V"),
        ("unpark", "(Ljava/lang/Thread;)V"),
        ("setCurrentBlocker", "(Ljava/lang/Object;)V"),
        ("getThreadId", "(Ljava/lang/Thread;)J"),
    ] {
        assert!(
            registry.method(lock_support, name, proto).is_some(),
            "{name}{proto}"
        );
    }
    let far = program.fw().current_wall_clock_millis() + 60_000;
    let blocker = new_thread(&program);
    let with_blocker = |blocker: DexValue, nanos: i64| {
        let mut arguments = vec![blocker];
        arguments.extend(wide_arguments(&[nanos]));
        arguments
    };
    program.with_current_guest_thread(new_thread(&program), || {
        for (signature, arguments, waits) in [
            ("park()V", Vec::new(), true),
            ("park(Ljava/lang/Object;)V", vec![blocker.clone()], true),
            ("parkNanos(J)V", wide_arguments(&[1_000]), true),
            (
                "parkNanos(Ljava/lang/Object;J)V",
                with_blocker(blocker.clone(), 1_000),
                true,
            ),
            (
                "parkNanos(Ljava/lang/Object;J)V",
                with_blocker(DexValue::Null, 0),
                false,
            ),
            ("parkNanos(J)V", wide_arguments(&[0]), false),
            ("parkUntil(J)V", wide_arguments(&[far]), true),
            ("parkUntil(J)V", wide_arguments(&[1]), false),
        ] {
            let outcome = call_builtin(&program, lock_support, signature, arguments);
            assert_eq!(
                matches!(outcome, Some(DexExecutionResult::Parked(_))),
                waits,
                "{signature}: {outcome:?}"
            );
        }
        let yielded = thread_call(&program, "yield()V", Vec::new());
        assert!(matches!(yielded, Some(DexExecutionResult::Parked(_))));
    });
}

// cite: libcore Unsafe.java#getUnsafe, getAndBitwiseAndInt, compareAndSetInt, getAndAddLong, arrayBaseOffset, arrayIndexScale
#[test]
fn jdk_unsafe_shares_the_memory_of_arrays_and_fields_with_the_program() {
    let program = DexProgram::new(Vec::new());
    let unsafe_call = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, "Ljdk/internal/misc/Unsafe;", signature, arguments)
    };
    let Some(DexExecutionResult::Value(the_unsafe)) =
        unsafe_call("getUnsafe()Ljdk/internal/misc/Unsafe;", Vec::new())
    else {
        panic!("getUnsafe returns the instance");
    };
    let static_field = |name: &str, type_descriptor: &str| {
        program.fw().bootstrap_static_field(&DexFieldId {
            class_descriptor: "Ljdk/internal/misc/Unsafe;".to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        })
    };
    assert_eq!(
        static_field("theUnsafe", "Ljdk/internal/misc/Unsafe;"),
        Some(the_unsafe.clone())
    );
    let class = |descriptor: &str| {
        DexValue::Reference(std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
    };
    let layout = |array: &str, name: &str| {
        let signature = format!("{name}(Ljava/lang/Class;)I");
        match unsafe_call(&signature, vec![the_unsafe.clone(), class(array)]) {
            Some(DexExecutionResult::Int(value)) => value,
            other => panic!("{name} returned {other:?}"),
        }
    };
    for (array, constant) in [("[J", "LONG"), ("[B", "BYTE"), ("[I", "INT")] {
        assert_eq!(
            static_field(&format!("ARRAY_{constant}_BASE_OFFSET"), "I"),
            Some(DexValue::Int(layout(array, "arrayBaseOffset")))
        );
        assert_eq!(
            static_field(&format!("ARRAY_{constant}_INDEX_SCALE"), "I"),
            Some(DexValue::Int(layout(array, "arrayIndexScale")))
        );
    }

    let ints = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(7); 2]);
    let second = i64::from(layout("[I", "arrayBaseOffset") + layout("[I", "arrayIndexScale"));
    let at = |target: &DexValue, offset: i64, rest: Vec<DexValue>| {
        let mut arguments = vec![the_unsafe.clone(), target.clone()];
        arguments.extend(wide_arguments(&[offset]));
        arguments.extend(rest);
        arguments
    };
    assert_eq!(
        unsafe_call(
            "getAndBitwiseAndInt(Ljava/lang/Object;JI)I",
            at(&ints, second, vec![DexValue::Int(3)])
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        unsafe_call(
            "compareAndSetInt(Ljava/lang/Object;JII)Z",
            at(&ints, second, vec![DexValue::Int(7), DexValue::Int(9)])
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.fw().array_to_vec(&ints),
        Some(vec![DexValue::Int(7), DexValue::Int(3)])
    );

    let longs = program.allocate_filled_array("[J".to_owned(), vec![DexValue::Long(i64::MAX)]);
    let first = i64::from(layout("[J", "arrayBaseOffset"));
    assert_eq!(
        unsafe_call(
            "getAndAddLong(Ljava/lang/Object;JJ)J",
            at(&longs, first, wide_arguments(&[1]))
        ),
        Some(DexExecutionResult::Value(DexValue::Long(i64::MAX)))
    );
    assert_eq!(
        program.fw().array_to_vec(&longs),
        Some(vec![DexValue::Long(i64::MIN)])
    );

    let offset_of = |name: DexValue| {
        unsafe_call(
            "objectFieldOffset(Ljava/lang/Class;Ljava/lang/String;)J",
            vec![the_unsafe.clone(), class("Ljava/lang/Thread;"), name],
        )
    };
    let Some(DexExecutionResult::Value(DexValue::Long(probe))) =
        offset_of(string_value("threadLocalRandomProbe"))
    else {
        panic!("Thread.threadLocalRandomProbe has an offset");
    };
    let thread = program.allocate_object_descriptor("Ljava/lang/Thread;");
    let read_probe = || {
        unsafe_call(
            "getInt(Ljava/lang/Object;J)I",
            at(&thread, probe, Vec::new()),
        )
    };
    assert_eq!(read_probe(), Some(DexExecutionResult::Int(0)));
    unsafe_call(
        "putInt(Ljava/lang/Object;JI)V",
        at(&thread, probe, vec![DexValue::Int(-5)]),
    );
    assert_eq!(read_probe(), Some(DexExecutionResult::Int(-5)));
    assert_eq!(
        thrown_text(&program, offset_of(DexValue::Null)),
        "java.lang.NullPointerException"
    );
}
