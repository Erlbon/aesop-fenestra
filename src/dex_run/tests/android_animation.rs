use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::{test_invocation, test_method};

const ANIMATOR: &str = "Landroid/animation/Animator;";
const VALUE_ANIMATOR: &str = "Landroid/animation/ValueAnimator;";
const VIEW_ANIMATOR: &str = "Landroid/view/ViewPropertyAnimator;";

fn object(id: u64, class_descriptor: &str) -> DexValue {
    DexValue::Object(DexObjectRef {
        id,
        class_descriptor: std::rc::Rc::from(class_descriptor),
    })
}

fn call(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexExecutionResult {
    let method = test_method(class, name, return_type, parameters);
    program
        .invoke_method(&method, Some(&test_invocation(arguments)))
        .unwrap_or_else(|| panic!("missing builtin {class}->{name}"))
}

fn frame(program: &DexProgram, class: &str, animator: &DexValue, millis: i64) {
    let nanos = DexValue::Long(millis * 1_000_000);
    call(
        program,
        class,
        "doFrame",
        "V",
        &["J"],
        vec![animator.clone(), nanos.clone(), nanos],
    );
}

fn float_animator(program: &DexProgram) -> DexValue {
    let values = program.fw().allocate_filled_array(
        "[F".to_owned(),
        vec![DexValue::Float(0.0), DexValue::Float(10.0)],
    );
    let DexExecutionResult::Value(animator) = call(
        program,
        VALUE_ANIMATOR,
        "ofFloat",
        VALUE_ANIMATOR,
        &["[F"],
        vec![values],
    ) else {
        panic!("ofFloat returned no animator");
    };
    animator
}

fn animated_value(program: &DexProgram, animator: &DexValue) -> DexExecutionResult {
    call(
        program,
        VALUE_ANIMATOR,
        "getAnimatedValue",
        "Ljava/lang/Object;",
        &[],
        vec![animator.clone()],
    )
}

fn boxed_float(value: f32) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/lang/Float;:{:08x}",
        value.to_bits()
    ))))
}

fn is_running(program: &DexProgram, animator: &DexValue) -> DexExecutionResult {
    call(
        program,
        ANIMATOR,
        "isRunning",
        "Z",
        &[],
        vec![animator.clone()],
    )
}

// cite: frameworks-base ValueAnimator.java#animateBasedOnTime, animateValue, endAnimation
// cite: frameworks-base DecelerateInterpolator.java#getInterpolation
#[test]
fn value_animator_follows_frame_time_from_start_to_end() {
    let program = DexProgram::new(Vec::new());
    let animator = float_animator(&program);
    let decelerate = object(90, "Landroid/view/animation/DecelerateInterpolator;");
    call(
        &program,
        ANIMATOR,
        "setInterpolator",
        "V",
        &["Landroid/animation/TimeInterpolator;"],
        vec![animator.clone(), decelerate],
    );
    call(
        &program,
        ANIMATOR,
        "start",
        "V",
        &[],
        vec![animator.clone()],
    );

    frame(&program, ANIMATOR, &animator, 1000);
    assert_eq!(animated_value(&program, &animator), boxed_float(0.0));
    frame(&program, ANIMATOR, &animator, 1150);
    assert_eq!(animated_value(&program, &animator), boxed_float(7.5));
    assert_eq!(is_running(&program, &animator), DexExecutionResult::Int(1));
    frame(&program, ANIMATOR, &animator, 1400);
    assert_eq!(animated_value(&program, &animator), boxed_float(10.0));
    assert_eq!(is_running(&program, &animator), DexExecutionResult::Int(0));
}

// cite: frameworks-base ValueAnimator.java#start, doAnimationFrame
// cite: frameworks-base Choreographer.java#postFrameCallback
#[test]
fn main_loop_drives_a_started_animator_to_its_end() {
    let program = DexProgram::new(Vec::new());
    let animator = float_animator(&program);
    call(
        &program,
        ANIMATOR,
        "start",
        "V",
        &[],
        vec![animator.clone()],
    );

    for _ in 0..60 {
        program
            .dispatch_pending_main_loop_with_budget(100, 100, 0, 1, None)
            .expect("main loop");
    }

    assert_eq!(animated_value(&program, &animator), boxed_float(10.0));
    assert_eq!(is_running(&program, &animator), DexExecutionResult::Int(0));
}

// cite: frameworks-base View.java#animate
// cite: frameworks-base ViewPropertyAnimator.java#alpha, startAnimation
#[test]
fn view_animate_alpha_runs_from_the_current_alpha() {
    let program = DexProgram::new(Vec::new());
    let view = object(91, "Landroid/view/View;");
    let DexExecutionResult::Value(animator) = call(
        &program,
        "Landroid/view/View;",
        "animate",
        VIEW_ANIMATOR,
        &[],
        vec![view.clone()],
    ) else {
        panic!("animate returned no animator");
    };
    call(
        &program,
        VIEW_ANIMATOR,
        "alpha",
        VIEW_ANIMATOR,
        &["F"],
        vec![animator.clone(), DexValue::Float(0.0)],
    );
    let alpha = |program: &DexProgram| {
        call(
            program,
            "Landroid/view/View;",
            "getAlpha",
            "F",
            &[],
            vec![view.clone()],
        )
    };

    frame(&program, VIEW_ANIMATOR, &animator, 0);
    assert_eq!(
        alpha(&program),
        DexExecutionResult::Value(DexValue::Float(1.0))
    );
    frame(&program, VIEW_ANIMATOR, &animator, 150);
    assert_eq!(
        alpha(&program),
        DexExecutionResult::Value(DexValue::Float(0.5))
    );
    frame(&program, VIEW_ANIMATOR, &animator, 300);
    assert_eq!(
        alpha(&program),
        DexExecutionResult::Value(DexValue::Float(0.0))
    );
}

// cite: frameworks-base View.java#getAccessibilityDelegate, setAccessibilityDelegate, onCheckIsTextEditor
#[test]
fn view_returns_the_delegate_it_was_given_and_is_not_a_text_editor() {
    let program = DexProgram::new(Vec::new());
    let view = object(92, "Landroid/view/View;");
    let delegate = object(93, "Landroid/view/View$AccessibilityDelegate;");
    call(
        &program,
        "Landroid/view/View;",
        "setAccessibilityDelegate",
        "V",
        &["Landroid/view/View$AccessibilityDelegate;"],
        vec![view.clone(), delegate.clone()],
    );
    assert_eq!(
        call(
            &program,
            "Landroid/view/View;",
            "getAccessibilityDelegate",
            "Landroid/view/View$AccessibilityDelegate;",
            &[],
            vec![view.clone()],
        ),
        DexExecutionResult::Value(delegate)
    );
    assert_eq!(
        call(
            &program,
            "Landroid/view/View;",
            "onCheckIsTextEditor",
            "Z",
            &[],
            vec![view],
        ),
        DexExecutionResult::Int(0)
    );
}

// cite: frameworks-base ViewPropertyAnimator.java#alpha, startAnimation
#[test]
fn main_loop_drives_a_view_property_animator() {
    let program = DexProgram::new(Vec::new());
    let view = object(94, "Landroid/view/View;");
    let DexExecutionResult::Value(animator) = call(
        &program,
        "Landroid/view/View;",
        "animate",
        VIEW_ANIMATOR,
        &[],
        vec![view.clone()],
    ) else {
        panic!("animate returned no animator");
    };
    call(
        &program,
        VIEW_ANIMATOR,
        "alpha",
        VIEW_ANIMATOR,
        &["F"],
        vec![animator, DexValue::Float(0.0)],
    );

    for _ in 0..60 {
        program
            .dispatch_pending_main_loop_with_budget(100, 100, 0, 1, None)
            .expect("main loop");
    }

    assert_eq!(
        call(
            &program,
            "Landroid/view/View;",
            "getAlpha",
            "F",
            &[],
            vec![view]
        ),
        DexExecutionResult::Value(DexValue::Float(0.0))
    );
}

// cite: frameworks-base ObjectAnimator.java#ofFloat, setAutoCancel, start
// cite: frameworks-base PropertyValuesHolder.java#setupSetterAndGetter, setAnimatedValue
#[test]
fn object_animator_moves_a_property_from_its_current_value_and_replaces_the_previous_one() {
    const PROGRESS: &str = "Lexample/Progress;";
    const OBJECT: &str = "Ljava/lang/Object;";
    const OBJECT_ANIMATOR: &str = "Landroid/animation/ObjectAnimator;";
    let dex = build_dex(&TestClass {
        descriptor: PROGRESS,
        superclass: "Landroid/util/Property;",
        static_fields: &[("position", OBJECT)],
        methods: vec![
            TestMethod {
                name: "get",
                return_type: OBJECT,
                parameters: &[OBJECT],
                constructor: false,
                registers: 3,
                code: vec![
                    Op::ConstString(0, "0.25"),
                    Op::InvokeStatic {
                        owner: "Ljava/lang/Float;",
                        name: "valueOf",
                        return_type: "Ljava/lang/Float;",
                        parameters: &["Ljava/lang/String;"],
                        registers: &[0],
                    },
                    Op::MoveResultObject(0),
                    Op::ReturnObject(0),
                ],
            },
            TestMethod {
                name: "set",
                return_type: "V",
                parameters: &[OBJECT, OBJECT],
                constructor: false,
                registers: 3,
                code: vec![Op::SputObject(2, "position"), Op::ReturnVoid],
            },
        ],
    });
    let dex_file = crate::dex::parse_dex_file("classes.dex", dex).expect("property DEX");
    let program = DexProgram::new(vec![dex_file]);
    let target = object(96, "Landroid/view/View;");
    let property = program.fw().allocate_object(PROGRESS.to_owned());
    let animate = |end: f32| {
        let values = program
            .fw()
            .allocate_filled_array("[F".to_owned(), vec![DexValue::Float(end)]);
        let DexExecutionResult::Value(animator) = call(
            &program,
            OBJECT_ANIMATOR,
            "ofFloat",
            OBJECT_ANIMATOR,
            &[OBJECT, "Landroid/util/Property;", "[F"],
            vec![target.clone(), property.clone(), values],
        ) else {
            panic!("ofFloat returned no animator");
        };
        call(
            &program,
            OBJECT_ANIMATOR,
            "setAutoCancel",
            "V",
            &["Z"],
            vec![animator.clone(), DexValue::Int(1)],
        );
        call(
            &program,
            ANIMATOR,
            "start",
            "V",
            &[],
            vec![animator.clone()],
        );
        animator
    };
    let position = || {
        program
            .fw()
            .read_static_field(&DexFieldId {
                class_descriptor: PROGRESS.to_owned(),
                type_descriptor: OBJECT.to_owned(),
                name: "position".to_owned(),
            })
            .map(DexExecutionResult::Value)
    };

    let replaced = animate(0.5);
    frame(&program, VALUE_ANIMATOR, &replaced, 1000);
    assert_eq!(position(), Some(boxed_float(0.25)));

    let animator = animate(1.0);
    assert_eq!(is_running(&program, &replaced), DexExecutionResult::Int(0));
    frame(&program, VALUE_ANIMATOR, &animator, 1000);
    frame(&program, VALUE_ANIMATOR, &animator, 1300);
    assert_eq!(position(), Some(boxed_float(1.0)));
}

// cite: frameworks-base AnimatorSet.java#start, play, updateAnimatorsDuration
#[test]
fn animator_set_runs_its_animators_together_for_its_own_duration() {
    let program = DexProgram::new(Vec::new());
    let set = object(95, "Landroid/animation/AnimatorSet;");
    let animator = float_animator(&program);
    let class = "Landroid/animation/AnimatorSet;";
    call(&program, class, "<init>", "V", &[], vec![set.clone()]);
    call(
        &program,
        class,
        "play",
        "Landroid/animation/AnimatorSet$Builder;",
        &[ANIMATOR],
        vec![set.clone(), animator.clone()],
    );
    call(
        &program,
        class,
        "setDuration",
        class,
        &["J"],
        vec![set.clone(), DexValue::Long(100), DexValue::Long(100)],
    );
    call(&program, ANIMATOR, "start", "V", &[], vec![set.clone()]);
    assert_eq!(is_running(&program, &animator), DexExecutionResult::Int(1));

    frame(&program, ANIMATOR, &animator, 1000);
    frame(&program, ANIMATOR, &animator, 1100);
    assert_eq!(animated_value(&program, &animator), boxed_float(10.0));
    frame(&program, ANIMATOR, &set, 1100);
    assert_eq!(is_running(&program, &set), DexExecutionResult::Int(0));
}

// cite: frameworks-base ViewPropertyAnimator.java#withStartAction, onAnimationStart, cancel
#[test]
fn view_start_action_runs_once_when_the_start_delay_has_passed() {
    let action_class = build_dex(&TestClass {
        descriptor: "Ltest/Action;",
        superclass: "Ljava/lang/Object;",
        static_fields: &[("count", "I")],
        methods: vec![TestMethod {
            name: "run",
            return_type: "V",
            parameters: &[],
            constructor: false,
            registers: 2,
            code: vec![
                Op::Sget(0, "count"),
                Op::AddLit8(0, 0, 1),
                Op::Sput(0, "count"),
                Op::ReturnVoid,
            ],
        }],
    });
    let program = DexProgram::new(vec![
        crate::dex::parse_dex_file("action.dex", action_class).expect("dex")
    ]);
    let runs = || {
        program.fw().read_static_field(&DexFieldId {
            class_descriptor: "Ltest/Action;".to_owned(),
            type_descriptor: "I".to_owned(),
            name: "count".to_owned(),
        })
    };
    let DexExecutionResult::Value(animator) = call(
        &program,
        "Landroid/view/View;",
        "animate",
        VIEW_ANIMATOR,
        &[],
        vec![object(95, "Landroid/view/View;")],
    ) else {
        panic!("animate returned no animator");
    };
    let set = |name: &str, parameter: &str, values: Vec<DexValue>| {
        let arguments = [vec![animator.clone()], values].concat();
        call(
            &program,
            VIEW_ANIMATOR,
            name,
            VIEW_ANIMATOR,
            &[parameter],
            arguments,
        );
    };
    let action = program.allocate_object_descriptor("Ltest/Action;");
    let with_start_action = || {
        set(
            "withStartAction",
            "Ljava/lang/Runnable;",
            vec![action.clone()],
        )
    };
    let animate_alpha = |alpha| set("alpha", "F", vec![DexValue::Float(alpha)]);

    set(
        "setStartDelay",
        "J",
        vec![DexValue::Long(100), DexValue::Long(100)],
    );
    with_start_action();
    animate_alpha(0.0);
    frame(&program, VIEW_ANIMATOR, &animator, 0);
    frame(&program, VIEW_ANIMATOR, &animator, 50);
    assert_ne!(runs(), Some(DexValue::Int(1)));
    frame(&program, VIEW_ANIMATOR, &animator, 100);
    assert_eq!(runs(), Some(DexValue::Int(1)));

    frame(&program, VIEW_ANIMATOR, &animator, 400);
    animate_alpha(1.0);
    frame(&program, VIEW_ANIMATOR, &animator, 500);
    frame(&program, VIEW_ANIMATOR, &animator, 700);
    assert_eq!(runs(), Some(DexValue::Int(1)));

    with_start_action();
    call(
        &program,
        VIEW_ANIMATOR,
        "cancel",
        "V",
        &[],
        vec![animator.clone()],
    );
    animate_alpha(0.0);
    frame(&program, VIEW_ANIMATOR, &animator, 800);
    frame(&program, VIEW_ANIMATOR, &animator, 1000);
    assert_eq!(runs(), Some(DexValue::Int(1)));
}
