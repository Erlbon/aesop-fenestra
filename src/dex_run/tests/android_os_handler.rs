use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

const HANDLER: &str = "Landroid/os/Handler;";
const MESSAGE: &str = "Landroid/os/Message;";
const LOOPER: &str = "Landroid/os/Looper;";
const CALLBACK: &str = "Landroid/os/Handler$Callback;";
const HANDLER_THREAD: &str = "Landroid/os/HandlerThread;";
const RECORDER: &str = "Ltest/Recorder;";
const TAKING_CALLBACK: &str = "Ltest/TakingCallback;";
const PASSING_CALLBACK: &str = "Ltest/PassingCallback;";

fn recording_class(
    descriptor: &'static str,
    superclass: &'static str,
    handled: Option<i8>,
) -> Vec<u8> {
    let mut code = vec![
        Op::SputObject(3, "last"),
        Op::Sget(0, "count"),
        Op::AddLit8(0, 0, 1),
        Op::Sput(0, "count"),
    ];
    match handled {
        Some(result) => code.extend([Op::Const4(0, result), Op::Return(0)]),
        None => code.push(Op::ReturnVoid),
    }
    build_dex(&TestClass {
        descriptor,
        superclass,
        static_fields: &[("count", "I"), ("last", MESSAGE)],
        methods: vec![TestMethod {
            name: "handleMessage",
            return_type: if handled.is_some() { "Z" } else { "V" },
            parameters: &[MESSAGE],
            constructor: false,
            registers: 4,
            code,
        }],
    })
}

fn program() -> DexProgram {
    let object = "Ljava/lang/Object;";
    DexProgram::new(
        [
            recording_class(RECORDER, HANDLER, None),
            recording_class(TAKING_CALLBACK, object, Some(1)),
            recording_class(PASSING_CALLBACK, object, Some(0)),
        ]
        .into_iter()
        .map(|bytes| crate::dex::parse_dex_file("handler.dex", bytes).expect("dex"))
        .collect(),
    )
}

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexExecutionResult {
    program
        .invoke_builtin_method(
            &test_method(class, name, return_type, parameters),
            Some(&test_invocation(arguments)),
        )
        .unwrap_or_else(|| panic!("{class}.{name} is not implemented"))
}

fn started_looper(program: &DexProgram) -> DexValue {
    let thread = program.allocate_object(HANDLER_THREAD.to_owned());
    invoke(
        program,
        HANDLER_THREAD,
        "start",
        "V",
        &[],
        vec![thread.clone()],
    );
    match invoke(
        program,
        HANDLER_THREAD,
        "getLooper",
        LOOPER,
        &[],
        vec![thread],
    ) {
        DexExecutionResult::Value(looper) => looper,
        other => panic!("expected a looper, got {other:?}"),
    }
}

fn recorder(program: &DexProgram, looper: &DexValue, callback: DexValue) -> DexValue {
    let handler = program.allocate_object_descriptor(RECORDER);
    invoke(
        program,
        HANDLER,
        "<init>",
        "V",
        &[LOOPER, CALLBACK],
        vec![handler.clone(), looper.clone(), callback],
    );
    handler
}

fn send(program: &DexProgram, name: &str, handler: &DexValue) -> DexValue {
    let message = program.allocate_object(MESSAGE.to_owned());
    invoke(
        program,
        HANDLER,
        name,
        "Z",
        &[MESSAGE],
        vec![handler.clone(), message.clone()],
    );
    message
}

fn recorded(program: &DexProgram, class: &str, name: &str, type_descriptor: &str) -> DexValue {
    program
        .fw()
        .read_static_field(&DexFieldId {
            class_descriptor: class.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        })
        .unwrap_or(DexValue::Int(0))
}

// cite: frameworks-base Handler.java#dispatchMessage
#[test]
fn handler_callback_that_returns_true_keeps_the_message_from_the_handler() {
    for (callback, handler_calls) in [(TAKING_CALLBACK, 0), (PASSING_CALLBACK, 1)] {
        let program = program();
        let looper = started_looper(&program);
        let handler = recorder(
            &program,
            &looper,
            program.allocate_object_descriptor(callback),
        );
        send(&program, "sendMessage", &handler);
        program
            .run_while_looper_waits(Some(1), 0)
            .expect("dispatch");

        assert_eq!(recorded(&program, callback, "count", "I"), DexValue::Int(1));
        assert_eq!(
            recorded(&program, RECORDER, "count", "I"),
            DexValue::Int(handler_calls)
        );
    }
}

// cite: frameworks-base Handler.java#sendMessage, sendMessageAtFrontOfQueue
#[test]
fn message_sent_to_the_front_of_the_queue_is_dispatched_first() {
    let program = program();
    let handler = recorder(&program, &started_looper(&program), DexValue::Null);
    let first_sent = send(&program, "sendMessage", &handler);
    send(&program, "sendMessageAtFrontOfQueue", &handler);
    assert_eq!(recorded(&program, RECORDER, "count", "I"), DexValue::Int(0));

    program
        .run_while_looper_waits(Some(1), 0)
        .expect("dispatch");

    assert_eq!(recorded(&program, RECORDER, "count", "I"), DexValue::Int(2));
    assert_eq!(recorded(&program, RECORDER, "last", MESSAGE), first_sent);
}

// cite: frameworks-base Handler.java#sendEmptyMessageAtTime
#[test]
fn empty_message_at_a_time_waits_until_that_uptime() {
    let program = program();
    let handler = recorder(&program, &started_looper(&program), DexValue::Null);
    let now = program.runtime.vm.borrow().main_thread_uptime_millis;
    invoke(
        &program,
        HANDLER,
        "sendEmptyMessageAtTime",
        "Z",
        &["I", "J"],
        vec![handler, DexValue::Int(7), DexValue::Long(now + 3)],
    );

    program.run_while_looper_waits(Some(1), 0).expect("wait");
    assert_eq!(recorded(&program, RECORDER, "count", "I"), DexValue::Int(0));

    program.run_while_looper_waits(None, 0).expect("wait");
    program
        .run_while_looper_waits(Some(1), 0)
        .expect("dispatch");
    assert_eq!(recorded(&program, RECORDER, "count", "I"), DexValue::Int(1));
}

// cite: libcore Object.java#wait
// cite: frameworks-base Looper.java#loop
#[test]
fn waiting_looper_thread_lets_other_loopers_run_but_not_its_own_messages() {
    let program = program();
    let main_looper = match invoke(&program, LOOPER, "getMainLooper", LOOPER, &[], Vec::new()) {
        DexExecutionResult::Value(looper) => looper,
        other => panic!("expected a looper, got {other:?}"),
    };
    let own = recorder(&program, &main_looper, DexValue::Null);
    let other = recorder(&program, &started_looper(&program), DexValue::Null);
    send(&program, "sendMessage", &own);
    let for_other_thread = send(&program, "sendMessage", &other);

    program.run_while_looper_waits(Some(1), 0).expect("wait");

    assert_eq!(recorded(&program, RECORDER, "count", "I"), DexValue::Int(1));
    assert_eq!(
        recorded(&program, RECORDER, "last", MESSAGE),
        for_other_thread
    );
}

// cite: libcore Object.java#wait
// cite: libcore LockSupport.java#park, unpark
#[test]
fn waiting_looper_thread_lets_an_unparked_thread_run() {
    let program = program();
    let worker = DexValue::Object(DexObjectRef {
        id: 45,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });
    program
        .runtime
        .store_parked_thread(&worker, DexParkedExecution::empty())
        .expect("parked");
    program.runtime.unpark_thread(&worker);
    assert!(program.runtime.thread_is_waiting(&worker));

    program.run_while_looper_waits(None, 0).expect("wait");

    assert!(!program.runtime.thread_is_waiting(&worker));
}

// cite: frameworks-base Message.java#obtain, recycleUnchecked
// cite: frameworks-base Looper.java#loopOnce
// cite: frameworks-base MessageQueue.java#removeMessages
#[test]
fn dispatched_and_removed_messages_are_reused_without_their_old_contents() {
    let program = program();
    let handler = recorder(&program, &started_looper(&program), DexValue::Null);
    let call = |name: &str, return_type: &str, what: i32| {
        invoke(
            &program,
            HANDLER,
            name,
            return_type,
            &["I"],
            vec![handler.clone(), DexValue::Int(what)],
        )
    };
    let next_object_id = || program.runtime.heap.borrow().numbers.peek_object();
    let before = next_object_id();
    for _ in 0..100 {
        call("sendEmptyMessage", "Z", 1);
        call("removeMessages", "V", 1);
        call("sendEmptyMessage", "Z", 2);
        program
            .run_while_looper_waits(Some(1), 0)
            .expect("dispatch");
    }
    assert_eq!(
        recorded(&program, RECORDER, "count", "I"),
        DexValue::Int(100)
    );
    assert_eq!(next_object_id(), before + 1);

    let DexExecutionResult::Value(reused) =
        invoke(&program, MESSAGE, "obtain", MESSAGE, &[], Vec::new())
    else {
        panic!("obtain returned no message");
    };
    assert_eq!(reused, recorded(&program, RECORDER, "last", MESSAGE));
    let fields = |message: &DexValue| program.fw().raw_fields_of_value(message);
    assert_eq!(
        fields(&reused).unwrap_or_default(),
        fields(&program.allocate_object(MESSAGE.to_owned())).unwrap_or_default()
    );
}
