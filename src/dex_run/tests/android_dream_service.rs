use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::framework::android::view::key_event::KEYCODE_A;
use crate::framework::vm::FrameworkVm;
use crate::input::{HostInputEvent, InputDispatchOutcome, PointerToolType};
use crate::input_dispatcher::{dispatch_host_input, BUTTON_PRIMARY};

const DREAM: &str = "Ltest/Dream;";
const DREAM_SERVICE: &str = "Landroid/service/dreams/DreamService;";

const ATTACHED: i8 = 1;
const STARTED: i8 = 2;
const WOKEN: i8 = 3;
const STOPPED: i8 = 4;
const DETACHED: i8 = 5;
const DESTROYED: i8 = 6;

fn recording(name: &'static str, code: i8, mut rest: Vec<Op>) -> TestMethod {
    let mut ops = vec![
        Op::Sget(0, "order"),
        Op::MulLit8(0, 0, 10),
        Op::AddLit8(0, 0, code),
        Op::Sput(0, "order"),
    ];
    ops.append(&mut rest);
    ops.push(Op::ReturnVoid);
    TestMethod {
        name,
        return_type: "V",
        parameters: &[],
        constructor: false,
        registers: 2,
        code: ops,
    }
}

fn started_dream(on_wake_up: Vec<Op>) -> (DexProgram, DexValue) {
    let class = TestClass {
        descriptor: DREAM,
        superclass: DREAM_SERVICE,
        static_fields: &[("order", "I")],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            recording("onAttachedToWindow", ATTACHED, Vec::new()),
            recording("onDreamingStarted", STARTED, Vec::new()),
            recording("onWakeUp", WOKEN, on_wake_up),
            recording("onDreamingStopped", STOPPED, Vec::new()),
            recording("onDetachedFromWindow", DETACHED, Vec::new()),
            recording("onDestroy", DESTROYED, Vec::new()),
        ],
    };
    let dex = crate::dex::parse_dex_file("dream.dex", build_dex(&class)).expect("dream dex");
    let mut program = DexProgram::new(vec![dex]);
    program.manifest_services = vec![crate::manifest::Service {
        name: "test.Dream".to_owned(),
        exported: Some(true),
        enabled: None,
        meta_data: Vec::new(),
        actions: vec!["android.service.dreams.DreamService".to_owned()],
    }];
    program.fw().start_dream(0).expect("the dream should start");
    let service = program.framework().app.borrow().services[DREAM]
        .instance
        .clone();
    (program, service)
}

fn finishing_dream() -> (DexProgram, DexValue) {
    started_dream(vec![Op::InvokeVirtual {
        owner: DREAM,
        name: "finish",
        return_type: "V",
        parameters: &[],
        registers: &[1],
    }])
}

fn order(program: &DexProgram) -> i32 {
    match program.read_static_field(&DexFieldId {
        class_descriptor: DREAM.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "order".to_owned(),
    }) {
        Some(DexValue::Int(order)) => order,
        other => panic!("the dream has no order field value: {other:?}"),
    }
}

fn send(program: &DexProgram, event: HostInputEvent) -> InputDispatchOutcome {
    dispatch_host_input(program, &event, 0).expect("input dispatch")
}

fn key_down() -> HostInputEvent {
    HostInputEvent::KeyDown {
        key_code: KEYCODE_A,
        meta_state: 0,
        repeat_count: 0,
        characters: None,
    }
}

fn pointer_down() -> HostInputEvent {
    HostInputEvent::PointerDown {
        pointer_id: 0,
        x: 20.0,
        y: 20.0,
        button_state: BUTTON_PRIMARY,
        tool_type: PointerToolType::Finger,
        modifiers: 0,
        on_projected_target: false,
    }
}

fn pointer_up() -> HostInputEvent {
    HostInputEvent::PointerUp {
        pointer_id: 0,
        x: 20.0,
        y: 20.0,
        button_state: 0,
        tool_type: PointerToolType::Finger,
        modifiers: 0,
    }
}

fn hover() -> HostInputEvent {
    HostInputEvent::PointerHover {
        x: 20.0,
        y: 20.0,
        modifiers: 0,
    }
}

fn run_main_loop(program: &DexProgram) {
    program
        .fw()
        .dispatch_pending_main_loop(100, 100, 0)
        .expect("main loop");
}

// cite: frameworks-base DreamService.java#dispatchKeyEvent, wakeUp, onWakeUp, finish, detach
// cite: frameworks-base DecorView.java#onAttachedToWindow, onDetachedFromWindow
#[test]
fn aosp_dream_service_key_wakes_the_dream_and_ends_it_in_callback_order() {
    let (program, _) = finishing_dream();
    assert_eq!(order(&program), 12);

    assert_eq!(send(&program, key_down()).handled, 1);
    send(&program, key_down());
    assert_eq!(order(&program), 123);
    assert!(!program.fw().dream_session_finished());

    run_main_loop(&program);
    assert_eq!(order(&program), 123_456);
    assert!(program.fw().dream_session_finished());
}

// cite: frameworks-base DreamService.java#dispatchTouchEvent, dispatchGenericMotionEvent
// cite: frameworks-base View.java#dispatchPointerEvent
#[test]
fn aosp_dream_service_wakes_on_touch_release_and_on_mouse_movement() {
    let (touched, _) = finishing_dream();
    send(&touched, pointer_down());
    assert_eq!(order(&touched), 12);
    send(&touched, pointer_up());
    assert_eq!(order(&touched), 123);

    let (hovered, _) = finishing_dream();
    send(&hovered, hover());
    assert_eq!(order(&hovered), 123);
}

// cite: frameworks-base DreamService.java#setInteractive, dispatchKeyEvent, dispatchTouchEvent, dispatchGenericMotionEvent
#[test]
fn aosp_dream_service_interactive_dream_only_wakes_on_back() {
    let (program, service) = finishing_dream();
    let set = call_library(
        &program,
        DREAM_SERVICE,
        "setInteractive(Z)V",
        vec![service, DexValue::Int(1)],
    );
    assert_eq!(set, Some(DexExecutionResult::Void));
    for event in [key_down(), pointer_down(), pointer_up(), hover()] {
        send(&program, event);
    }
    assert_eq!(order(&program), 12);

    assert_eq!(send(&program, HostInputEvent::Back).handled, 1);
    assert_eq!(order(&program), 123);
}

// cite: frameworks-base DreamController.java#stopDream, mStopStubbornDreamRunnable, DREAM_FINISH_TIMEOUT
#[test]
fn aosp_dream_controller_ends_a_dream_that_never_finishes_waking_after_five_seconds() {
    let (program, _) = started_dream(Vec::new());
    let woken_at = program.main_thread_uptime_millis();
    send(&program, key_down());

    program.advance_main_thread_uptime(woken_at + 4_900);
    run_main_loop(&program);
    assert_eq!(order(&program), 123);

    program.advance_main_thread_uptime(woken_at + 5_100);
    run_main_loop(&program);
    assert_eq!(order(&program), 123_456);
    assert!(program.fw().dream_session_finished());
}

// cite: frameworks-base DreamManagerService.java#validateDream
#[test]
fn aosp_dream_manager_reports_an_app_without_a_dream_service() {
    let program = DexProgram::new(Vec::new());
    let error = program.fw().start_dream(0).err().expect("no dream");
    assert!(error.to_string().contains("no screensaver"), "{error}");
}
