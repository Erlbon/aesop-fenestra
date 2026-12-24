use super::super::*;
use super::dex_builder::{build_dex, build_dex_with_instance_fields, Op, TestClass, TestMethod};
use super::helpers::*;

const ATOMIC_BOOLEAN: &str = "Ljava/util/concurrent/atomic/AtomicBoolean;";
const ATOMIC_INTEGER: &str = "Ljava/util/concurrent/atomic/AtomicInteger;";
const ATOMIC_REFERENCE: &str = "Ljava/util/concurrent/atomic/AtomicReference;";
const ATOMIC_REFERENCE_ARRAY: &str = "Ljava/util/concurrent/atomic/AtomicReferenceArray;";
const EXECUTORS: &str = "Ljava/util/concurrent/Executors;";
const EXECUTOR_SERVICE: &str = "Ljava/util/concurrent/ExecutorService;";
const FUTURE_TASK: &str = "Ljava/util/concurrent/FutureTask;";
const CALLABLE: &str = "Ljava/util/concurrent/Callable;";
const RUNNABLE: &str = "Ljava/lang/Runnable;";
const THREAD: &str = "Ljava/lang/Thread;";

fn flag(program: &DexProgram, receiver: &DexValue, name: &str) -> DexValue {
    call(program, receiver, name, &[], "Z", &[])
}

fn completed_task(program: &DexProgram, result: &str) -> DexValue {
    let runnable = construct(program, THREAD, &[], &[]);
    let callable = call_static(
        program,
        EXECUTORS,
        "callable",
        &[RUNNABLE, OBJECT],
        CALLABLE,
        &[runnable, string_value(result)],
    );
    construct(program, FUTURE_TASK, &[CALLABLE], &[callable])
}

// cite: libcore AtomicBoolean.java#AtomicBoolean, get, set, getAndSet, compareAndSet
#[test]
fn atomic_boolean_stores_and_updates_state() {
    let program = DexProgram::new(Vec::new());
    let object = construct(&program, ATOMIC_BOOLEAN, &["Z"], &[DexValue::Int(1)]);
    let compare_and_set = |expected: i32, update: i32| {
        call(
            &program,
            &object,
            "compareAndSet",
            &["Z", "Z"],
            "Z",
            &[DexValue::Int(expected), DexValue::Int(update)],
        )
    };

    assert_eq!(flag(&program, &object, "get"), DexValue::Int(1));
    call(&program, &object, "set", &["Z"], "V", &[DexValue::Int(0)]);
    assert_eq!(compare_and_set(1, 1), DexValue::Int(0));
    assert_eq!(compare_and_set(0, 1), DexValue::Int(1));
    assert_eq!(
        call(
            &program,
            &object,
            "getAndSet",
            &["Z"],
            "Z",
            &[DexValue::Int(0)]
        ),
        DexValue::Int(1)
    );
    assert_eq!(flag(&program, &object, "get"), DexValue::Int(0));
}

// cite: libcore Executors.java#newFixedThreadPool, newCachedThreadPool, defaultThreadFactory
// cite: libcore ThreadPoolExecutor.java#shutdown, isShutdown
#[test]
fn executors_make_pools_that_can_be_shut_down() {
    let program = DexProgram::new(Vec::new());
    let factory = call_static(
        &program,
        EXECUTORS,
        "defaultThreadFactory",
        &[],
        "Ljava/util/concurrent/ThreadFactory;",
        &[],
    );
    let fixed = call_static(
        &program,
        EXECUTORS,
        "newFixedThreadPool",
        &["I", "Ljava/util/concurrent/ThreadFactory;"],
        EXECUTOR_SERVICE,
        &[DexValue::Int(2), factory],
    );
    let cached = call_static(
        &program,
        EXECUTORS,
        "newCachedThreadPool",
        &[],
        EXECUTOR_SERVICE,
        &[],
    );

    for pool in [fixed, cached] {
        assert_eq!(flag(&program, &pool, "isShutdown"), DexValue::Int(0));
        call(&program, &pool, "shutdown", &[], "V", &[]);
        assert_eq!(flag(&program, &pool, "isShutdown"), DexValue::Int(1));
    }
}

// cite: libcore FutureTask.java#cancel, isCancelled, isDone
#[test]
fn future_task_cancel_marks_incomplete_task_cancelled_and_done() {
    let program = DexProgram::new(Vec::new());
    let task = completed_task(&program, "result");

    assert_eq!(flag(&program, &task, "isCancelled"), DexValue::Int(0));
    assert_eq!(flag(&program, &task, "isDone"), DexValue::Int(0));
    assert_eq!(
        call(&program, &task, "cancel", &["Z"], "Z", &[DexValue::Int(1)]),
        DexValue::Int(1)
    );
    assert_eq!(flag(&program, &task, "isCancelled"), DexValue::Int(1));
    assert_eq!(flag(&program, &task, "isDone"), DexValue::Int(1));
}

// cite: libcore FutureTask.java#cancel, run, get, report
#[test]
fn future_task_that_has_run_returns_its_result_and_refuses_cancel() {
    let program = DexProgram::new(Vec::new());
    let task = completed_task(&program, "result");

    call(&program, &task, "run", &[], "V", &[]);
    assert_eq!(flag(&program, &task, "isDone"), DexValue::Int(1));
    assert_eq!(
        call(&program, &task, "get", &[], OBJECT, &[]),
        string_value("result")
    );
    assert_eq!(
        call(&program, &task, "cancel", &["Z"], "Z", &[DexValue::Int(0)]),
        DexValue::Int(0)
    );
    assert_eq!(flag(&program, &task, "isCancelled"), DexValue::Int(0));
}

// cite: libcore FutureTask.java#get, report
#[test]
fn future_task_get_throws_cancellation_exception_for_a_cancelled_task() {
    let program = DexProgram::new(Vec::new());
    let task = completed_task(&program, "result");

    assert_eq!(
        call(&program, &task, "cancel", &["Z"], "Z", &[DexValue::Int(0)]),
        DexValue::Int(1)
    );
    let outcome = program.invoke_method(
        &test_method(FUTURE_TASK, "get", OBJECT, &[]),
        Some(&test_invocation(vec![task])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/util/concurrent/CancellationException;"
    );
}

#[test]
fn thread_start_runs_future_task_target_and_marks_done() {
    // cite: libcore Thread.java#run
    // cite: libcore FutureTask.java#run, isDone, get
    let program = DexProgram::new(Vec::new());
    let fixed_result = string_value("completed");
    let runnable = construct(&program, THREAD, &[], &[]);
    let task = construct(
        &program,
        FUTURE_TASK,
        &[RUNNABLE, OBJECT],
        &[runnable, fixed_result.clone()],
    );
    let thread = program.allocate_object(THREAD.to_owned());
    program.write_stored_instance_field(
        &thread,
        &DexFieldId {
            class_descriptor: THREAD.to_owned(),
            name: "target".to_owned(),
            type_descriptor: RUNNABLE.to_owned(),
        },
        task.clone(),
    );
    program
        .run_started_thread(&thread, 0)
        .expect("Thread.start should run FutureTask target");

    assert_eq!(flag(&program, &task, "isDone"), DexValue::Int(1));
    assert_eq!(call(&program, &task, "get", &[], OBJECT, &[]), fixed_result);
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

// cite: libcore ReentrantLock.java#lock, tryLock, unlock, isLocked, getHoldCount
#[test]
fn reentrant_lock_supports_single_threaded_lock_flow() {
    let program = DexProgram::new(Vec::new());
    let lock = construct(
        &program,
        "Ljava/util/concurrent/locks/ReentrantLock;",
        &[],
        &[],
    );

    call(&program, &lock, "lock", &[], "V", &[]);
    assert_eq!(flag(&program, &lock, "tryLock"), DexValue::Int(1));
    assert_eq!(
        call(&program, &lock, "getHoldCount", &[], "I", &[]),
        DexValue::Int(2)
    );
    call(&program, &lock, "unlock", &[], "V", &[]);
    assert_eq!(flag(&program, &lock, "isLocked"), DexValue::Int(1));
    call(&program, &lock, "unlock", &[], "V", &[]);
    assert_eq!(flag(&program, &lock, "isLocked"), DexValue::Int(0));
}

// cite: libcore AtomicInteger.java#incrementAndGet, getAndIncrement, decrementAndGet, set, addAndGet, getAndAdd, compareAndSet
#[test]
fn atomic_integer_counts_and_compares() {
    let program = DexProgram::new(Vec::new());
    let counter = construct(&program, ATOMIC_INTEGER, &[], &[]);
    let step = |name: &str, arguments: &[DexValue]| {
        let parameters: &[&str] = if arguments.is_empty() { &[] } else { &["I"] };
        call(&program, &counter, name, parameters, "I", arguments)
    };

    assert_eq!(step("incrementAndGet", &[]), DexValue::Int(1));
    assert_eq!(step("incrementAndGet", &[]), DexValue::Int(2));
    assert_eq!(step("getAndIncrement", &[]), DexValue::Int(2));
    assert_eq!(step("decrementAndGet", &[]), DexValue::Int(2));
    call(&program, &counter, "set", &["I"], "V", &[DexValue::Int(10)]);
    assert_eq!(step("get", &[]), DexValue::Int(10));
    assert_eq!(step("addAndGet", &[DexValue::Int(3)]), DexValue::Int(13));
    assert_eq!(step("getAndAdd", &[DexValue::Int(2)]), DexValue::Int(13));
    assert_eq!(
        call(
            &program,
            &counter,
            "compareAndSet",
            &["I", "I"],
            "Z",
            &[DexValue::Int(15), DexValue::Int(20)]
        ),
        DexValue::Int(1)
    );
    assert_eq!(step("get", &[]), DexValue::Int(20));

    let started = construct(&program, ATOMIC_INTEGER, &["I"], &[DexValue::Int(41)]);
    assert_eq!(
        call(&program, &started, "incrementAndGet", &[], "I", &[]),
        DexValue::Int(42)
    );
}

// cite: libcore AtomicReference.java#AtomicReference, get, set, getAndSet, compareAndSet
#[test]
fn atomic_reference_round_trips_values() {
    let program = DexProgram::new(Vec::new());
    let object = || program.allocate_object("Ljava/lang/Object;".to_owned());
    let (initial, updated, next_value, final_value) = (object(), object(), object(), object());

    let holding = construct(
        &program,
        ATOMIC_REFERENCE,
        &[OBJECT],
        std::slice::from_ref(&initial),
    );
    assert_eq!(call(&program, &holding, "get", &[], OBJECT, &[]), initial);
    let empty = construct(&program, ATOMIC_REFERENCE, &[OBJECT], &[DexValue::Null]);
    assert_eq!(
        call(&program, &empty, "get", &[], OBJECT, &[]),
        DexValue::Null
    );

    let reference = construct(&program, ATOMIC_REFERENCE, &[], &[]);
    let get = || call(&program, &reference, "get", &[], OBJECT, &[]);
    let compare_and_set = |expected: &DexValue, update: &DexValue| {
        call(
            &program,
            &reference,
            "compareAndSet",
            &[OBJECT, OBJECT],
            "Z",
            &[expected.clone(), update.clone()],
        )
    };
    assert_eq!(get(), DexValue::Null);
    call(
        &program,
        &reference,
        "set",
        &[OBJECT],
        "V",
        std::slice::from_ref(&updated),
    );
    assert_eq!(get(), updated);
    assert_eq!(
        compare_and_set(&DexValue::Null, &next_value),
        DexValue::Int(0)
    );
    assert_eq!(compare_and_set(&updated, &next_value), DexValue::Int(1));
    assert_eq!(get(), next_value);
    assert_eq!(
        call(
            &program,
            &reference,
            "getAndSet",
            &[OBJECT],
            OBJECT,
            std::slice::from_ref(&final_value)
        ),
        next_value
    );
    assert_eq!(get(), final_value);
}

// cite: libcore AtomicReferenceArray.java#AtomicReferenceArray, length, get, set, getAndSet, compareAndSet
#[test]
fn atomic_reference_array_stores_slots() {
    let program = DexProgram::new(Vec::new());
    let object = || program.allocate_object("Ljava/lang/Object;".to_owned());
    let (value, next_value, final_value) = (object(), object(), object());
    let array = construct(
        &program,
        ATOMIC_REFERENCE_ARRAY,
        &["I"],
        &[DexValue::Int(2)],
    );
    let get = || call(&program, &array, "get", &["I"], OBJECT, &[DexValue::Int(1)]);
    let compare_and_set = |expected: &DexValue, update: &DexValue| {
        call(
            &program,
            &array,
            "compareAndSet",
            &["I", OBJECT, OBJECT],
            "Z",
            &[DexValue::Int(1), expected.clone(), update.clone()],
        )
    };

    assert_eq!(
        call(&program, &array, "length", &[], "I", &[]),
        DexValue::Int(2)
    );
    assert_eq!(get(), DexValue::Null);
    call(
        &program,
        &array,
        "set",
        &["I", OBJECT],
        "V",
        &[DexValue::Int(1), value.clone()],
    );
    assert_eq!(get(), value);
    assert_eq!(
        compare_and_set(&DexValue::Null, &next_value),
        DexValue::Int(0)
    );
    assert_eq!(compare_and_set(&value, &next_value), DexValue::Int(1));
    assert_eq!(get(), next_value);
    assert_eq!(
        call(
            &program,
            &array,
            "getAndSet",
            &["I", OBJECT],
            OBJECT,
            &[DexValue::Int(1), final_value.clone()]
        ),
        next_value
    );
    assert_eq!(get(), final_value);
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
            Some(&test_invocation(vec![
                weak_reference.clone(),
                referent.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let refers_to = |object: &DexValue| {
        call(
            &program,
            &weak_reference,
            "refersTo",
            &["Ljava/lang/Object;"],
            "Z",
            std::slice::from_ref(object),
        )
    };
    assert_eq!(refers_to(&referent), DexValue::Int(1));
    assert_eq!(refers_to(&DexValue::Null), DexValue::Int(0));
    assert_eq!(
        program.invoke_method(&clear, Some(&test_invocation(vec![weak_reference.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(refers_to(&referent), DexValue::Int(0));
    assert_eq!(refers_to(&DexValue::Null), DexValue::Int(1));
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

// cite: libcore ConcurrentLinkedQueue.java#ConcurrentLinkedQueue, offer, add, poll, peek, isEmpty, size, contains, remove, addAll
#[test]
fn concurrent_linked_queue_fifo_null_checks_and_collection_ops_match_libcore() {
    const QUEUE: &str = "Ljava/util/concurrent/ConcurrentLinkedQueue;";
    let program = DexProgram::new(Vec::new());
    let queue = construct(&program, QUEUE, &[], &[]);
    let offer = |value: &DexValue| {
        call(
            &program,
            &queue,
            "offer",
            &[OBJECT],
            "Z",
            std::slice::from_ref(value),
        )
    };
    let poll = || call(&program, &queue, "poll", &[], OBJECT, &[]);
    let (a, b, c) = (
        string_value("alpha"),
        string_value("beta"),
        string_value("gamma"),
    );

    assert_eq!(flag(&program, &queue, "isEmpty"), DexValue::Int(1));
    assert_eq!(poll(), DexValue::Null);
    let outcome = program.invoke_method(
        &test_method(QUEUE, "offer", "Z", &[OBJECT]),
        Some(&test_invocation(vec![queue.clone(), DexValue::Null])),
    );
    assert_eq!(thrown_class(outcome), "Ljava/lang/NullPointerException;");

    assert_eq!(offer(&a), DexValue::Int(1));
    assert_eq!(
        call(
            &program,
            &queue,
            "add",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&b)
        ),
        DexValue::Int(1)
    );
    assert_eq!(offer(&c), DexValue::Int(1));
    assert_eq!(
        call(&program, &queue, "size", &[], "I", &[]),
        DexValue::Int(3)
    );
    assert_eq!(
        call(
            &program,
            &queue,
            "contains",
            &[OBJECT],
            "Z",
            &[DexValue::Null]
        ),
        DexValue::Int(0)
    );
    assert_eq!(
        call(
            &program,
            &queue,
            "contains",
            &[OBJECT],
            "Z",
            std::slice::from_ref(&b)
        ),
        DexValue::Int(1)
    );
    assert_eq!(
        call(&program, &queue, "remove", &[OBJECT], "Z", &[b]),
        DexValue::Int(1)
    );
    assert_eq!(call(&program, &queue, "peek", &[], OBJECT, &[]), a);
    assert_eq!(poll(), a);
    assert_eq!(poll(), c);
    assert_eq!(flag(&program, &queue, "isEmpty"), DexValue::Int(1));

    let outcome = program.invoke_method(
        &test_method(QUEUE, "addAll", "Z", &["Ljava/util/Collection;"]),
        Some(&test_invocation(vec![queue.clone(), queue])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: libcore ThreadPoolExecutor.java#execute, addWorker
#[test]
fn thread_pool_executor_schedules_worker_thread() {
    let program = DexProgram::new(Vec::new());
    let pool = call_static(
        &program,
        EXECUTORS,
        "newFixedThreadPool",
        &["I"],
        EXECUTOR_SERVICE,
        &[DexValue::Int(2)],
    );
    let runnable = construct(&program, THREAD, &[], &[]);

    call(&program, &pool, "execute", &[RUNNABLE], "V", &[runnable]);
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

// cite: libcore Executors.java#newScheduledThreadPool
// cite: libcore ThreadPoolExecutor.java#ThreadPoolExecutor
#[test]
fn executors_new_scheduled_thread_pool_accepts_zero_and_rejects_negative_sizes() {
    let program = DexProgram::new(Vec::new());
    let method = test_method(
        EXECUTORS,
        "newScheduledThreadPool",
        "Ljava/util/concurrent/ScheduledExecutorService;",
        &["I"],
    );
    let create = |size: i32| {
        program.invoke_method(&method, Some(&test_invocation(vec![DexValue::Int(size)])))
    };

    let Some(DexExecutionResult::Value(pool)) = create(0) else {
        panic!("a pool of size zero should be created");
    };
    assert_eq!(flag(&program, &pool, "isShutdown"), DexValue::Int(0));
    assert_eq!(
        thrown_class(create(-1)),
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

const HOLDER: &str = "Ltest/Holder;";
const CLASS: &str = "Ljava/lang/Class;";
const INTEGER_UPDATER: &str = "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;";
const LONG_UPDATER: &str = "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;";
const REFERENCE_UPDATER: &str = "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;";

fn holder_program() -> DexProgram {
    let holder = TestClass {
        descriptor: HOLDER,
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![TestMethod {
            name: "<init>",
            return_type: "V",
            parameters: &[],
            constructor: true,
            registers: 1,
            code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
        }],
    };
    let fields = [
        ("state", "I", true),
        ("counter", "J", true),
        ("reference", OBJECT, true),
        ("plain", "I", false),
    ];
    let dex_file = crate::dex::parse_dex_file(
        "holder.dex",
        build_dex_with_instance_fields(&holder, &fields),
    )
    .expect("holder dex should parse");
    DexProgram::new(vec![dex_file])
}

fn on_holder(
    program: &DexProgram,
    updater: &DexValue,
    holder: &DexValue,
    name: &str,
    parameters: &[&str],
    return_type: &str,
    extra: &[DexValue],
) -> DexValue {
    let mut arguments = vec![holder.clone()];
    arguments.extend_from_slice(extra);
    call(program, updater, name, parameters, return_type, &arguments)
}

// cite: libcore AtomicIntegerFieldUpdater.java#newUpdater, AtomicIntegerFieldUpdaterImpl, get, set, compareAndSet, getAndIncrement, getAndDecrement, incrementAndGet, decrementAndGet, addAndGet
#[test]
fn atomic_integer_field_updater_reads_writes_and_compares_a_volatile_int_field() {
    let program = holder_program();
    let holder = construct(&program, HOLDER, &[], &[]);
    let updater = call_static(
        &program,
        INTEGER_UPDATER,
        "newUpdater",
        &[CLASS, STRING],
        INTEGER_UPDATER,
        &[class_value(HOLDER), string_value("state")],
    );
    let step = |name: &str, parameters: &[&str], return_type: &str, extra: &[DexValue]| {
        on_holder(
            &program,
            &updater,
            &holder,
            name,
            parameters,
            return_type,
            extra,
        )
    };
    let count = |name: &str| step(name, &[OBJECT], "I", &[]);
    let compare_and_set = |expected: i32, update: i32| {
        step(
            "compareAndSet",
            &[OBJECT, "I", "I"],
            "Z",
            &[DexValue::Int(expected), DexValue::Int(update)],
        )
    };

    assert_eq!(count("get"), DexValue::Int(0));
    step("set", &[OBJECT, "I"], "V", &[DexValue::Int(5)]);
    assert_eq!(
        program.read_stored_instance_field(
            &holder,
            &DexFieldId {
                class_descriptor: HOLDER.to_owned(),
                type_descriptor: "I".to_owned(),
                name: "state".to_owned(),
            }
        ),
        Some(DexValue::Int(5))
    );
    assert_eq!(compare_and_set(4, 7), DexValue::Int(0));
    assert_eq!(compare_and_set(5, 7), DexValue::Int(1));
    assert_eq!(count("incrementAndGet"), DexValue::Int(8));
    assert_eq!(count("getAndIncrement"), DexValue::Int(8));
    assert_eq!(count("getAndDecrement"), DexValue::Int(9));
    assert_eq!(count("decrementAndGet"), DexValue::Int(7));
    assert_eq!(
        step("addAndGet", &[OBJECT, "I"], "I", &[DexValue::Int(4)]),
        DexValue::Int(11)
    );
    assert_eq!(count("get"), DexValue::Int(11));

    let outcome = program.invoke_method(
        &test_method(
            INTEGER_UPDATER,
            "newUpdater",
            INTEGER_UPDATER,
            &[CLASS, STRING],
        ),
        Some(&test_invocation(vec![
            class_value(HOLDER),
            string_value("plain"),
        ])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: libcore AtomicLongFieldUpdater.java#newUpdater, CASUpdater, get, set, compareAndSet, getAndIncrement, incrementAndGet, addAndGet
#[test]
fn atomic_long_field_updater_reads_writes_and_compares_a_volatile_long_field() {
    let program = holder_program();
    let holder = construct(&program, HOLDER, &[], &[]);
    let updater = call_static(
        &program,
        LONG_UPDATER,
        "newUpdater",
        &[CLASS, STRING],
        LONG_UPDATER,
        &[class_value(HOLDER), string_value("counter")],
    );
    let step = |name: &str, parameters: &[&str], return_type: &str, extra: &[DexValue]| {
        on_holder(
            &program,
            &updater,
            &holder,
            name,
            parameters,
            return_type,
            extra,
        )
    };
    let count = |name: &str| step(name, &[OBJECT], "J", &[]);

    assert_eq!(count("get"), DexValue::Long(0));
    step("set", &[OBJECT, "J"], "V", &[DexValue::Long(5)]);
    assert_eq!(
        step(
            "compareAndSet",
            &[OBJECT, "J", "J"],
            "Z",
            &[DexValue::Long(5), DexValue::Long(8)]
        ),
        DexValue::Int(1)
    );
    assert_eq!(
        step(
            "compareAndSet",
            &[OBJECT, "J", "J"],
            "Z",
            &[DexValue::Long(5), DexValue::Long(9)]
        ),
        DexValue::Int(0)
    );
    assert_eq!(count("getAndIncrement"), DexValue::Long(8));
    assert_eq!(count("get"), DexValue::Long(9));
    assert_eq!(count("incrementAndGet"), DexValue::Long(10));
    assert_eq!(
        step("addAndGet", &[OBJECT, "J"], "J", &[DexValue::Long(4)]),
        DexValue::Long(14)
    );
    assert_eq!(count("get"), DexValue::Long(14));
}

// cite: libcore AtomicReferenceFieldUpdater.java#newUpdater, AtomicReferenceFieldUpdaterImpl, get, set, lazySet, getAndSet, compareAndSet
#[test]
fn atomic_reference_field_updater_swaps_a_volatile_object_field_and_reads_dex_zero_as_null() {
    let program = holder_program();
    let holder = construct(&program, HOLDER, &[], &[]);
    let updater = call_static(
        &program,
        REFERENCE_UPDATER,
        "newUpdater",
        &[CLASS, CLASS, STRING],
        REFERENCE_UPDATER,
        &[
            class_value(HOLDER),
            class_value(OBJECT),
            string_value("reference"),
        ],
    );
    let step = |target: &DexValue,
                name: &str,
                parameters: &[&str],
                return_type: &str,
                extra: &[DexValue]| {
        on_holder(
            &program,
            &updater,
            target,
            name,
            parameters,
            return_type,
            extra,
        )
    };
    let get = |target: &DexValue| step(target, "get", &[OBJECT], OBJECT, &[]);
    let compare_and_set = |target: &DexValue, expected: &DexValue, update: &DexValue| {
        step(
            target,
            "compareAndSet",
            &[OBJECT, OBJECT, OBJECT],
            "Z",
            &[expected.clone(), update.clone()],
        )
    };
    let object = || program.allocate_object("Ljava/lang/Object;".to_owned());
    let (first, second, third) = (object(), object(), object());

    assert_eq!(get(&holder), DexValue::Null);
    step(
        &holder,
        "set",
        &[OBJECT, OBJECT],
        "V",
        std::slice::from_ref(&first),
    );
    assert_eq!(get(&holder), first);
    assert_eq!(
        compare_and_set(&holder, &DexValue::Null, &second),
        DexValue::Int(0)
    );
    assert_eq!(compare_and_set(&holder, &first, &second), DexValue::Int(1));
    assert_eq!(get(&holder), second);
    assert_eq!(
        step(
            &holder,
            "getAndSet",
            &[OBJECT, OBJECT],
            OBJECT,
            std::slice::from_ref(&third)
        ),
        second
    );
    step(
        &holder,
        "lazySet",
        &[OBJECT, OBJECT],
        "V",
        std::slice::from_ref(&first),
    );
    assert_eq!(get(&holder), first);

    let zeroed = construct(&program, HOLDER, &[], &[]);
    assert!(program.write_stored_instance_field(
        &zeroed,
        &DexFieldId {
            class_descriptor: HOLDER.to_owned(),
            type_descriptor: OBJECT.to_owned(),
            name: "reference".to_owned(),
        },
        DexValue::Int(0)
    ));
    assert_eq!(get(&zeroed), DexValue::Null);
    assert_eq!(
        compare_and_set(&zeroed, &DexValue::Int(0), &third),
        DexValue::Int(1)
    );
    assert_eq!(get(&zeroed), third);
}

// cite: libcore AtomicReference.java#AtomicReference, compareAndSet, get
#[test]
fn atomic_reference_built_from_a_dex_null_constant_holds_null() {
    let program = DexProgram::new(Vec::new());
    let value = program.allocate_object("Ljava/lang/Object;".to_owned());
    let reference = construct(&program, ATOMIC_REFERENCE, &[OBJECT], &[DexValue::Int(0)]);

    assert_eq!(
        call(
            &program,
            &reference,
            "compareAndSet",
            &[OBJECT, OBJECT],
            "Z",
            &[DexValue::Null, value.clone()]
        ),
        DexValue::Int(1)
    );
    assert_eq!(call(&program, &reference, "get", &[], OBJECT, &[]), value);
}

// cite: libcore FutureTask.java#run, setException, get, report
#[test]
fn future_task_get_throws_execution_exception_wrapping_what_the_callable_threw() {
    let failing = TestClass {
        descriptor: "Ltest/Failing;",
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "call",
                return_type: OBJECT,
                parameters: &[],
                constructor: false,
                registers: 2,
                code: vec![
                    Op::Const4(0, 0),
                    Op::InvokeStatic {
                        owner: "Ljava/util/Objects;",
                        name: "requireNonNull",
                        return_type: OBJECT,
                        parameters: &[OBJECT],
                        registers: &[0],
                    },
                    Op::MoveResultObject(0),
                    Op::ReturnObject(0),
                ],
            },
        ],
    };
    let dex_file = crate::dex::parse_dex_file("failing.dex", build_dex(&failing))
        .expect("failing callable dex should parse");
    let program = DexProgram::new(vec![dex_file]);
    let callable = construct(&program, "Ltest/Failing;", &[], &[]);
    let task = construct(&program, FUTURE_TASK, &[CALLABLE], &[callable]);

    call(&program, &task, "run", &[], "V", &[]);
    assert_eq!(flag(&program, &task, "isDone"), DexValue::Int(1));
    assert_eq!(flag(&program, &task, "isCancelled"), DexValue::Int(0));
    let Some(DexExecutionResult::Throw(exception)) =
        call_library(&program, FUTURE_TASK, "get()Ljava/lang/Object;", vec![task])
    else {
        panic!("get should throw what the callable threw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/util/concurrent/ExecutionException;")
    );
    let cause = call(
        &program,
        &exception,
        "getCause",
        &[],
        "Ljava/lang/Throwable;",
        &[],
    );
    assert_eq!(
        value_class_descriptor(&cause),
        Some("Ljava/lang/NullPointerException;")
    );
}

// cite: libcore Class.java#isInstance
#[test]
fn concurrent_linked_queue_is_a_queue_and_an_abstract_queue() {
    let program = DexProgram::new(Vec::new());
    let queue = construct(
        &program,
        "Ljava/util/concurrent/ConcurrentLinkedQueue;",
        &[],
        &[],
    );

    for class in ["Ljava/util/Queue;", "Ljava/util/AbstractQueue;"] {
        assert_eq!(
            call_builtin(
                &program,
                CLASS,
                "isInstance(Ljava/lang/Object;)Z",
                vec![class_value(class), queue.clone()]
            ),
            Some(DexExecutionResult::Int(1)),
            "{class}"
        );
    }
}
