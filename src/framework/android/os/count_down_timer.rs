use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const TIMER: &str = "Landroid/os/CountDownTimer;";
const TICK_RUNNABLE: &str = "Landroid/os/CountDownTimer$1;";

// cite: frameworks-base CountDownTimer.java#CountDownTimer, mHandler
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: TIMER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base CountDownTimer.java#CountDownTimer
            MethodSpec {
                name: "<init>",
                proto: "(JJ)V",
                handler: init,
            },
            // cite: frameworks-base CountDownTimer.java#start
            MethodSpec {
                name: "start",
                proto: "()Landroid/os/CountDownTimer;",
                handler: start,
            },
            // cite: frameworks-base CountDownTimer.java#cancel
            MethodSpec {
                name: "cancel",
                proto: "()V",
                handler: cancel,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: TICK_RUNNABLE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Runnable;"],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base CountDownTimer.java#handleMessage
            MethodSpec {
                name: "run",
                proto: "()V",
                handler: tick,
            },
        ],
    },
];

fn field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: TIMER.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn read_long(call: &FrameworkCall<'_>, timer: &DexValue, name: &str) -> Option<i64> {
    match call.read_field(timer, &field(name, "J"))? {
        DexValue::Long(value) => Some(value),
        _ => None,
    }
}

fn cancelled(call: &FrameworkCall<'_>, timer: &DexValue) -> bool {
    matches!(
        call.read_field(timer, &field("mCancelled", "Z")),
        Some(DexValue::Int(1))
    )
}

fn handler_key(timer: &DexValue) -> String {
    format!("timer:{timer}")
}

fn notify(
    call: &FrameworkCall<'_>,
    timer: &DexValue,
    method: &str,
    millis_left: Option<i64>,
) -> Result<()> {
    let (shorty, parameters, arguments) = match millis_left {
        Some(left) => (
            "VJ",
            vec!["J".to_owned()],
            vec![DexValue::Long(left), DexValue::Long(left)],
        ),
        None => ("V", Vec::new(), Vec::new()),
    };
    call.vm().dispatch_optional_object_void_method(
        timer,
        method,
        DexProto {
            shorty: shorty.to_owned(),
            return_type: "V".to_owned(),
            parameters,
        },
        arguments,
        call.depth(),
    )
}

fn post_tick(call: &FrameworkCall<'_>, timer: &DexValue, delay_millis: i64) {
    let runnable = call.alloc_object(TICK_RUNNABLE);
    call.write_field(&runnable, &field("this$0", TIMER), timer.clone());
    call.vm()
        .vm_post_handler_runnable(handler_key(timer), runnable, delay_millis, false);
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([timer, DexValue::Long(millis), _, DexValue::Long(interval), _]) = call.args() else {
        return Ok(None);
    };
    let (timer, millis, interval) = (timer.clone(), *millis, *interval);
    call.write_field(
        &timer,
        &field("mMillisInFuture", "J"),
        DexValue::Long(millis),
    );
    call.write_field(
        &timer,
        &field("mCountdownInterval", "J"),
        DexValue::Long(interval),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(timer) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(millis) = read_long(call, &timer, "mMillisInFuture") else {
        return Ok(None);
    };
    call.write_field(&timer, &field("mCancelled", "Z"), DexValue::Int(0));
    if millis <= 0 {
        notify(call, &timer, "onFinish", None)?;
    } else {
        let stop = call.vm().main_thread_uptime_millis().saturating_add(millis);
        call.write_field(
            &timer,
            &field("mStopTimeInFuture", "J"),
            DexValue::Long(stop),
        );
        post_tick(call, &timer, 0);
    }
    Ok(Some(DexExecutionResult::Value(timer)))
}

fn cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(timer) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(&timer, &field("mCancelled", "Z"), DexValue::Int(1));
    call.vm()
        .remove_handler_runnables(&handler_key(&timer), None);
    Ok(Some(DexExecutionResult::Void))
}

fn tick(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(runnable) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(timer) = call.read_field(&runnable, &field("this$0", TIMER)) else {
        return Ok(None);
    };
    if cancelled(call, &timer) {
        return Ok(Some(DexExecutionResult::Void));
    }
    let (Some(stop), Some(interval)) = (
        read_long(call, &timer, "mStopTimeInFuture"),
        read_long(call, &timer, "mCountdownInterval"),
    ) else {
        return Ok(None);
    };
    let started = call.vm().main_thread_uptime_millis();
    let left = stop.saturating_sub(started);
    if left <= 0 {
        notify(call, &timer, "onFinish", None)?;
        return Ok(Some(DexExecutionResult::Void));
    }
    notify(call, &timer, "onTick", Some(left))?;
    let spent = call.vm().main_thread_uptime_millis() - started;
    let mut delay = left.min(interval) - spent;
    if left < interval {
        delay = delay.max(0);
    } else {
        while delay < 0 && interval > 0 {
            delay += interval;
        }
    }
    if !cancelled(call, &timer) {
        post_tick(call, &timer, delay);
    }
    Ok(Some(DexExecutionResult::Void))
}
