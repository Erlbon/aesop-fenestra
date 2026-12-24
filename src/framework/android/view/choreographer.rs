use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

// cite: frameworks-base Choreographer.java#Choreographer, FrameCallback
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/view/Choreographer;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Choreographer.java#getInstance
            MethodSpec {
                name: "getInstance",
                proto: "()Landroid/view/Choreographer;",
                handler: get_instance,
            },
            // cite: frameworks-base Choreographer.java#postFrameCallback
            MethodSpec {
                name: "postFrameCallback",
                proto: "(Landroid/view/Choreographer$FrameCallback;)V",
                handler: post_frame_callback,
            },
            // cite: frameworks-base Choreographer.java#removeFrameCallback
            MethodSpec {
                name: "removeFrameCallback",
                proto: "(Landroid/view/Choreographer$FrameCallback;)V",
                handler: remove_frame_callback,
            },
            // cite: frameworks-base Choreographer.java#postVsyncCallback, removeVsyncCallback
            MethodSpec {
                name: "postVsyncCallback",
                proto: "(Landroid/view/Choreographer$VsyncCallback;)V",
                handler: post_vsync_callback,
            },
            MethodSpec {
                name: "removeVsyncCallback",
                proto: "(Landroid/view/Choreographer$VsyncCallback;)V",
                handler: remove_vsync_callback,
            },
            // cite: frameworks-base Choreographer.java#postFrameCallbackDelayed
            MethodSpec {
                name: "postFrameCallbackDelayed",
                proto: "(Landroid/view/Choreographer$FrameCallback;J)V",
                handler: post_frame_callback_delayed,
            },
            // cite: frameworks-base Choreographer.java#postCallback
            MethodSpec {
                name: "postCallback",
                proto: "(ILjava/lang/Runnable;Ljava/lang/Object;)V",
                handler: post_callback,
            },
            // cite: frameworks-base Choreographer.java#postCallbackDelayed
            MethodSpec {
                name: "postCallbackDelayed",
                proto: "(ILjava/lang/Runnable;Ljava/lang/Object;J)V",
                handler: post_callback_delayed,
            },
            // cite: frameworks-base Choreographer.java#removeCallbacks
            MethodSpec {
                name: "removeCallbacks",
                proto: "(ILjava/lang/Runnable;Ljava/lang/Object;)V",
                handler: remove_callbacks,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/Choreographer$FrameCallback;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base Choreographer.java#VsyncCallback, FrameData, FrameTimeline
    FrameworkClassSpec {
        descriptor: "Landroid/view/Choreographer$VsyncCallback;",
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
        descriptor: "Landroid/view/Choreographer$FrameData;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getFrameTimeNanos",
                proto: "()J",
                handler: frame_data_time,
            },
            MethodSpec {
                name: "getFrameTimelines",
                proto: "()[Landroid/view/Choreographer$FrameTimeline;",
                handler: frame_data_timelines,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/view/Choreographer$FrameTimeline;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getExpectedPresentationTimeNanos",
            proto: "()J",
            handler: frame_timeline_presentation_time,
        }],
    },
];

// cite: frameworks-base DisplayEventReceiver.java#FRAME_TIMELINES_CAPACITY
const FRAME_TIMELINES: i64 = 7;
const FRAME_TIMELINE_PREFIX: &str = "Landroid/view/Choreographer$FrameTimeline;:";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VsyncCallbackFrame {
    pub(crate) frame_time_nanos: i64,
    pub(crate) frame_interval_nanos: i64,
}

// cite: frameworks-base Choreographer.java#checkInCallback
fn outside_callback(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/IllegalStateException;"))
}

fn frame_data_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(frame) = call.vm().vsync_callback_frame() else {
        return Ok(Some(outside_callback(call)));
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        frame.frame_time_nanos,
    ))))
}

fn frame_data_timelines(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if call.vm().vsync_callback_frame().is_none() {
        return Ok(Some(outside_callback(call)));
    }
    let timelines = (0..FRAME_TIMELINES)
        .map(|index| DexValue::Reference(format!("{FRAME_TIMELINE_PREFIX}{index}").into()))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.vm().allocate_filled_array(
            "[Landroid/view/Choreographer$FrameTimeline;".to_owned(),
            timelines,
        ),
    )))
}

fn frame_timeline_presentation_time(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(index) = (match call.arg(0) {
        Some(DexValue::Reference(reference)) => reference
            .strip_prefix(FRAME_TIMELINE_PREFIX)
            .and_then(|index| index.parse::<i64>().ok()),
        _ => None,
    }) else {
        return Ok(None);
    };
    let Some(frame) = call.vm().vsync_callback_frame() else {
        return Ok(Some(outside_callback(call)));
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        frame.frame_time_nanos + (index + 1) * frame.frame_interval_nanos,
    ))))
}

fn vsync_callback_argument(call: &FrameworkCall<'_>) -> Option<DexValue> {
    match call.arg(1) {
        Some(callback @ (DexValue::Object(_) | DexValue::Reference(_))) => Some(callback.clone()),
        _ => None,
    }
}

fn post_vsync_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(callback) = vsync_callback_argument(call) else {
        return Ok(None);
    };
    call.vm().vm_post_choreographer_vsync_callback(callback);
    Ok(Some(DexExecutionResult::Void))
}

fn remove_vsync_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(callback) = vsync_callback_argument(call) else {
        return Ok(None);
    };
    call.vm().vm_remove_choreographer_vsync_callback(&callback);
    Ok(Some(DexExecutionResult::Void))
}

fn get_instance(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/view/Choreographer;:main"),
    ))))
}

fn post_frame_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_choreographer_frame_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn remove_frame_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_choreographer_frame_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn post_frame_callback_delayed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_delayed_choreographer_frame_callback(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn post_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_choreographer_callback(invocation, false)
        .map(|()| DexExecutionResult::Void))
}

fn post_callback_delayed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_choreographer_callback(invocation, true)
        .map(|()| DexExecutionResult::Void))
}

fn remove_callbacks(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_choreographer_callbacks(invocation)
        .map(|()| DexExecutionResult::Void))
}
