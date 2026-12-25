use crate::framework::android::app::service::{
    destroy_service_if_present, ensure_service_instance, ServiceCreateResult,
};
use crate::framework::android::view::key_event::{read_key_event_data, KEYCODE_BACK};
use crate::framework::java_calls::{export, guest, GuestFlow};
use crate::framework::prelude::*;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};
use crate::input_dispatcher::{read_motion_event_data, ACTION_MASK, ACTION_UP};
use crate::window_manager::{
    FLAG_ALLOW_LOCK_WHILE_SCREEN_ON, FLAG_DISMISS_KEYGUARD, FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS,
    FLAG_FULLSCREEN, FLAG_HARDWARE_ACCELERATED, FLAG_KEEP_SCREEN_ON, FLAG_LAYOUT_INSET_DECOR,
    FLAG_LAYOUT_IN_SCREEN, FLAG_SHOW_WHEN_LOCKED,
};

// cite: frameworks-base DreamService.java#SERVICE_INTERFACE
const SERVICE_INTERFACE: &str = "android.service.dreams.DreamService";
const DREAM_SERVICE: &str = "Landroid/service/dreams/DreamService;";
pub(crate) const DREAM_ACTIVITY: &str = "Landroid/service/dreams/DreamActivity;";
const DREAM_RECORD: &str = "Lcom/android/server/dreams/DreamController$DreamRecord;";
const HANDLER_KEY: &str = "dream-controller";
const WINDOW: &str = "Landroid/view/Window;";
const KEY_EVENT: &str = "Landroid/view/KeyEvent;";
const MOTION_EVENT: &str = "Landroid/view/MotionEvent;";

// cite: frameworks-base DreamController.java#DREAM_FINISH_TIMEOUT
const DREAM_FINISH_TIMEOUT: i64 = 5_000;

// cite: frameworks-base DreamService.java#DreamService
// cite: frameworks-base DreamActivity.java#DreamActivity
// cite: frameworks-base DreamController.java#DreamRecord, mStopStubbornDreamRunnable
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: DREAM_SERVICE,
        superclass: Some("Landroid/app/Service;"),
        interfaces: &["Landroid/view/Window$Callback;"],
        modifiers: ACC_PUBLIC,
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
                name: "dispatchKeyEvent",
                proto: "(Landroid/view/KeyEvent;)Z",
                handler: dispatch_key_event,
            },
            MethodSpec {
                name: "dispatchTouchEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_touch_event,
            },
            MethodSpec {
                name: "dispatchGenericMotionEvent",
                proto: "(Landroid/view/MotionEvent;)Z",
                handler: dispatch_generic_motion_event,
            },
            MethodSpec {
                name: "onWindowFocusChanged",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onAttachedToWindow",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onDetachedFromWindow",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "getWindow",
                proto: "()Landroid/view/Window;",
                handler: get_window,
            },
            MethodSpec {
                name: "setContentView",
                proto: "(Landroid/view/View;)V",
                handler: set_content_view,
            },
            MethodSpec {
                name: "setInteractive",
                proto: "(Z)V",
                handler: set_interactive,
            },
            MethodSpec {
                name: "setFullscreen",
                proto: "(Z)V",
                handler: set_fullscreen,
            },
            MethodSpec {
                name: "onDreamingStarted",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onDreamingStopped",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onWakeUp",
                proto: "()V",
                handler: finish,
            },
            MethodSpec {
                name: "wakeUp",
                proto: "()V",
                handler: wake_up,
            },
            MethodSpec {
                name: "finish",
                proto: "()V",
                handler: finish,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: DREAM_ACTIVITY,
        superclass: Some("Landroid/app/Activity;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: DREAM_RECORD,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Runnable;"],
        modifiers: ACC_FINAL | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "run",
            proto: "()V",
            handler: stop_dream_record,
        }],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: DREAM_SERVICE.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn flag(vm: &dyn FrameworkVm, service: &DexValue, name: &str) -> bool {
    matches!(
        vm.read_stored_instance_field(service, &field(name, "Z")),
        Some(DexValue::Int(1))
    )
}

fn set_flag(vm: &dyn FrameworkVm, service: &DexValue, name: &str, value: bool) {
    vm.write_stored_instance_field(service, &field(name, "Z"), DexValue::Int(i32::from(value)));
}

fn window(vm: &dyn FrameworkVm, service: &DexValue) -> DexValue {
    vm.read_stored_instance_field(service, &field("mWindow", WINDOW))
        .unwrap_or(DexValue::Null)
}

// cite: frameworks-base DreamService.java#finish
// cite: frameworks-base DreamController.java#stopDream, mStopStubbornDreamRunnable
fn post_stop(vm: &dyn FrameworkVm, delay_millis: i64) {
    let record = vm.allocate_object(DREAM_RECORD.to_owned());
    vm.vm_post_handler_runnable(HANDLER_KEY.to_owned(), record, delay_millis, false);
}

// cite: frameworks-base DreamService.java#wakeUp
fn wake(vm: &dyn FrameworkVm, service: &DexValue, depth: usize) -> Result<GuestFlow<()>> {
    if flag(vm, service, "mWaking") || flag(vm, service, "mFinished") {
        return Ok(Ok(()));
    }
    set_flag(vm, service, "mWaking", true);
    guest!(vm.try_java_method(service, "onWakeUp", &[], "V", &[], depth));
    if vm.framework().app.borrow().dream.is_some() {
        post_stop(vm, DREAM_FINISH_TIMEOUT);
    }
    Ok(Ok(()))
}

fn wake_up(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service]) = call.args() else {
        return Ok(None);
    };
    export!(wake(call.vm(), service, call.depth()));
    Ok(Some(DexExecutionResult::Void))
}

fn finish(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service]) = call.args() else {
        return Ok(None);
    };
    let was_finishing = call
        .vm()
        .framework()
        .app
        .borrow_mut()
        .dream
        .as_mut()
        .map(|dream| std::mem::replace(&mut dream.finishing, true));
    match was_finishing {
        Some(true) => {}
        Some(false) => post_stop(call.vm(), 0),
        None => set_flag(call.vm(), service, "mFinished", true),
    }
    Ok(Some(DexExecutionResult::Void))
}

fn stop_dream_record(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    export!(call.vm().stop_dream(call.depth()));
    Ok(Some(DexExecutionResult::Void))
}

fn get_window(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(window(call.vm(), service))))
}

// cite: frameworks-base DreamService.java#setContentView
fn set_content_view(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service, view]) = call.args() else {
        return Ok(None);
    };
    export!(call.vm().try_java_method(
        &window(call.vm(), service),
        "setContentView",
        &["Landroid/view/View;"],
        "V",
        std::slice::from_ref(view),
        call.depth(),
    ));
    Ok(Some(DexExecutionResult::Void))
}

fn set_interactive(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service, DexValue::Int(interactive)]) = call.args() else {
        return Ok(None);
    };
    set_flag(call.vm(), service, "mInteractive", *interactive != 0);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base DreamService.java#setFullscreen, applyWindowFlags
fn set_fullscreen(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service, DexValue::Int(fullscreen)]) = call.args() else {
        return Ok(None);
    };
    let fullscreen = *fullscreen != 0;
    set_flag(call.vm(), service, "mFullscreen", fullscreen);
    let window = window(call.vm(), service);
    if !matches!(window, DexValue::Null) {
        let name = if fullscreen { "addFlags" } else { "clearFlags" };
        change_window_flags(call.vm(), &window, name, FLAG_FULLSCREEN, call.depth())?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn change_window_flags(
    vm: &dyn FrameworkVm,
    window: &DexValue,
    method: &str,
    flags: i32,
    depth: usize,
) -> Result<()> {
    vm.call_java_method(window, method, &["I"], "V", &[DexValue::Int(flags)], depth)?;
    Ok(())
}

fn super_dispatch(
    call: &FrameworkCall<'_>,
    service: &DexValue,
    method: &str,
    event_type: &str,
    event: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    let handled = export!(call.vm().try_java_method(
        &window(call.vm(), service),
        method,
        &[event_type],
        "Z",
        std::slice::from_ref(event),
        call.depth(),
    ));
    Ok(Some(DexExecutionResult::Value(handled)))
}

// cite: frameworks-base DreamService.java#dispatchKeyEvent
fn dispatch_key_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service, event]) = call.args() else {
        return Ok(None);
    };
    let back =
        read_key_event_data(call.vm(), event).is_some_and(|data| data.key_code == KEYCODE_BACK);
    if back || !flag(call.vm(), service, "mInteractive") {
        export!(wake(call.vm(), service, call.depth()));
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    super_dispatch(call, service, "superDispatchKeyEvent", KEY_EVENT, event)
}

// cite: frameworks-base DreamService.java#dispatchTouchEvent
fn dispatch_touch_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([service, event]) = call.args() else {
        return Ok(None);
    };
    let up = read_motion_event_data(call.vm(), event)
        .is_some_and(|data| data.action & ACTION_MASK == ACTION_UP);
    if up && !flag(call.vm(), service, "mInteractive") {
        export!(wake(call.vm(), service, call.depth()));
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    super_dispatch(
        call,
        service,
        "superDispatchTouchEvent",
        MOTION_EVENT,
        event,
    )
}

// cite: frameworks-base DreamService.java#dispatchGenericMotionEvent
fn dispatch_generic_motion_event(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([service, event]) = call.args() else {
        return Ok(None);
    };
    if !flag(call.vm(), service, "mInteractive") {
        export!(wake(call.vm(), service, call.depth()));
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    super_dispatch(
        call,
        service,
        "superDispatchGenericMotionEvent",
        MOTION_EVENT,
        event,
    )
}

// cite: frameworks-base DecorView.java#dispatchTouchEvent, dispatchKeyEvent, dispatchGenericMotionEvent
pub(crate) fn active_dream(vm: &dyn FrameworkVm) -> Option<DexValue> {
    let app = vm.framework().app.borrow();
    let dream = app.dream.as_ref()?;
    let active = app.activity_stack.last()?;
    (active.receiver == dream.activity).then(|| dream.service.clone())
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base DreamManagerService.java#validateDream
    // cite: frameworks-base DreamController.java#startDream
    // cite: frameworks-base DreamService.java#attach, onActivityCreated
    pub(crate) fn start_dream(&self, depth: usize) -> Result<RuntimeActivityStart> {
        let service_class = self
            .manifest_services()
            .iter()
            .find(|service| {
                service.enabled != Some(false)
                    && service
                        .actions
                        .iter()
                        .any(|action| action == SERVICE_INTERFACE)
            })
            .map(|service| normalize_class_name(&service.name))
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "the app has no screensaver: no service in its manifest handles {SERVICE_INTERFACE}"
                ))
            })?;
        self.ensure_application_initialized(depth)?;
        let context = self.application_value();
        let service = match ensure_service_instance(self, &context, &service_class, depth)? {
            ServiceCreateResult::Ready(service) => service,
            ServiceCreateResult::NotFound => {
                return Err(FenestraError::new(format!(
                    "the screensaver service {service_class} is not in the app's code"
                )))
            }
            ServiceCreateResult::Thrown(exception) => {
                return Err(FenestraError::new(format!(
                    "the screensaver service {service_class} threw {} while it was created",
                    self.describe_uncaught_throw(&exception)
                )))
            }
        };

        // cite: frameworks-base DreamService.java#attach
        if flag(self, &service, "mFinished") || flag(self, &service, "mWaking") {
            return Err(FenestraError::new(format!(
                "the screensaver service {service_class} finished before it was shown"
            )));
        }

        let activity = self.allocate_object(DREAM_ACTIVITY.to_owned());
        self.push_activity(
            DREAM_ACTIVITY.to_owned(),
            activity.clone(),
            "onCreate(Landroid/os/Bundle;)V".to_owned(),
        );
        self.framework().app.borrow_mut().dream = Some(RuntimeDream {
            service: service.clone(),
            activity: activity.clone(),
            finishing: false,
        });
        self.apply_manifest_activity_theme(DREAM_ACTIVITY, &activity);
        self.create_dream_window(&service, &activity, depth)?;

        // cite: frameworks-base DecorView.java#onAttachedToWindow
        // cite: frameworks-base DreamService.java#onViewAttachedToWindow, mDispatchAfterOnAttachedToWindow
        self.call_java_method(&service, "onAttachedToWindow", &[], "V", &[], depth)?;
        self.call_java_method(&service, "onDreamingStarted", &[], "V", &[], depth)?;

        self.auto_focus_default_view()?;
        self.finish_active_activity(DexExecutionResult::Void.to_string());
        self.active_activity_start()
            .ok_or_else(|| FenestraError::new("the screensaver has no window activity"))
    }

    // cite: frameworks-base DreamService.java#onWindowCreated
    fn create_dream_window(
        &self,
        service: &DexValue,
        activity: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let window = self.ensure_activity_window_attached(activity);
        self.write_stored_instance_field(service, &field("mWindow", WINDOW), window.clone());
        self.write_stored_instance_field(&window, &window_callback_field(), service.clone());
        let fullscreen = if flag(self, service, "mFullscreen") {
            FLAG_FULLSCREEN
        } else {
            0
        };
        let flags = FLAG_LAYOUT_IN_SCREEN
            | FLAG_LAYOUT_INSET_DECOR
            | FLAG_SHOW_WHEN_LOCKED
            | FLAG_DISMISS_KEYGUARD
            | FLAG_ALLOW_LOCK_WHILE_SCREEN_ON
            | FLAG_HARDWARE_ACCELERATED
            | FLAG_KEEP_SCREEN_ON
            | fullscreen;
        change_window_flags(self, &window, "addFlags", flags, depth)?;
        change_window_flags(
            self,
            &window,
            "clearFlags",
            FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS,
            depth,
        )?;
        let decor_fits = [DexValue::Int(0)];
        self.call_java_method(
            &window,
            "setDecorFitsSystemWindows",
            &["Z"],
            "V",
            &decor_fits,
            depth,
        )?;
        Ok(())
    }

    // cite: frameworks-base DreamController.java#stopDreamInstance
    // cite: frameworks-base DreamService.java#onActivityDestroyed, detach
    // cite: frameworks-base ActivityThread.java#handleDestroyActivity, performDestroyActivity
    pub(crate) fn stop_dream(&self, depth: usize) -> Result<GuestFlow<()>> {
        let Some(dream) = self.framework().app.borrow_mut().dream.take() else {
            return Ok(Ok(()));
        };
        let RuntimeDream {
            service, activity, ..
        } = dream;
        self.remove_handler_runnables(HANDLER_KEY, None);
        self.write_stored_instance_field(&service, &field("mWindow", WINDOW), DexValue::Null);
        guest!(self.try_java_method(&service, "onDreamingStopped", &[], "V", &[], depth));
        set_flag(self, &service, "mFinished", true);
        let invocation = DexInvocation {
            kind: DexInvokeKind::Virtual,
            range: false,
            method_index: 0,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![activity],
        };
        self.finish_activity(&invocation, depth)?;
        guest!(self.try_java_method(&service, "onDetachedFromWindow", &[], "V", &[], depth));
        let service_class = value_class_descriptor(&service).unwrap_or(DREAM_SERVICE);
        if let Some(exception) = destroy_service_if_present(self, service_class, depth)? {
            return Ok(Err(DexExecutionResult::Throw(exception)));
        }
        self.framework().app.borrow_mut().dream_ended = true;
        Ok(Ok(()))
    }

    pub(crate) fn dream_session_finished(&self) -> bool {
        let app = self.framework().app.borrow();
        app.dream_ended && app.activity_stack.is_empty()
    }
}
