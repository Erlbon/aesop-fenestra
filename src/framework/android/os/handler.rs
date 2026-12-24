use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Handler.java#Handler
// cite: frameworks-base Looper.java#Looper
// cite: frameworks-base Message.java#Message, obtain, sendToTarget
// cite: frameworks-base SystemClock.java#SystemClock
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/os/Handler;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Handler.java#Handler
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/Looper;)V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/Looper;Landroid/os/Handler$Callback;)V",
                handler: init_with_callback,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/Handler$Callback;)V",
                handler: init_with_callback,
            },
            // cite: frameworks-base Handler.java#createAsync
            MethodSpec {
                name: "createAsync",
                proto: "(Landroid/os/Looper;)Landroid/os/Handler;",
                handler: create_async,
            },
            // cite: frameworks-base Handler.java#post, postDelayed, postAtFrontOfQueue
            MethodSpec {
                name: "post",
                proto: "(Ljava/lang/Runnable;)Z",
                handler: post,
            },
            MethodSpec {
                name: "postDelayed",
                proto: "(Ljava/lang/Runnable;J)Z",
                handler: post_delayed,
            },
            MethodSpec {
                name: "postAtFrontOfQueue",
                proto: "(Ljava/lang/Runnable;)Z",
                handler: post_at_front,
            },
            // cite: frameworks-base Handler.java#removeCallbacks
            MethodSpec {
                name: "removeCallbacks",
                proto: "(Ljava/lang/Runnable;)V",
                handler: remove_callbacks,
            },
            // cite: frameworks-base Handler.java#obtainMessage, sendMessage, sendEmptyMessage, removeMessages
            MethodSpec {
                name: "obtainMessage",
                proto: "(I)Landroid/os/Message;",
                handler: obtain_message_what,
            },
            MethodSpec {
                name: "obtainMessage",
                proto: "(ILjava/lang/Object;)Landroid/os/Message;",
                handler: obtain_message,
            },
            MethodSpec {
                name: "sendMessage",
                proto: "(Landroid/os/Message;)Z",
                handler: send_message,
            },
            MethodSpec {
                name: "sendEmptyMessage",
                proto: "(I)Z",
                handler: send_empty_message,
            },
            MethodSpec {
                name: "removeMessages",
                proto: "(I)V",
                handler: remove_messages,
            },
            // cite: frameworks-base Handler.java#getLooper
            MethodSpec {
                name: "getLooper",
                proto: "()Landroid/os/Looper;",
                handler: get_looper,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/Message;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Message.java#Message
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base Message.java#obtain
            MethodSpec {
                name: "obtain",
                proto: "()Landroid/os/Message;",
                handler: message_obtain_empty,
            },
            // cite: frameworks-base Message.java#obtain
            MethodSpec {
                name: "obtain",
                proto: "(Landroid/os/Message;)Landroid/os/Message;",
                handler: message_obtain_copy,
            },
            // cite: frameworks-base Message.java#getData
            MethodSpec {
                name: "getData",
                proto: "()Landroid/os/Bundle;",
                handler: message_get_data,
            },
            // cite: frameworks-base Message.java#setData
            MethodSpec {
                name: "setData",
                proto: "(Landroid/os/Bundle;)V",
                handler: message_set_data,
            },
            // cite: frameworks-base Message.java#sendToTarget
            MethodSpec {
                name: "sendToTarget",
                proto: "()V",
                handler: message_send_to_target,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/Looper;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Looper.java#getMainLooper, myLooper, getThread
            MethodSpec {
                name: "getMainLooper",
                proto: "()Landroid/os/Looper;",
                handler: main_looper,
            },
            MethodSpec {
                name: "myLooper",
                proto: "()Landroid/os/Looper;",
                handler: my_looper,
            },
            MethodSpec {
                name: "getThread",
                proto: "()Ljava/lang/Thread;",
                handler: get_thread,
            },
            // cite: frameworks-base Looper.java#isCurrentThread
            MethodSpec {
                name: "isCurrentThread",
                proto: "()Z",
                handler: is_current_thread,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/SystemClock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SystemClock.java#elapsedRealtime, elapsedRealtimeNanos, uptimeMillis
            MethodSpec {
                name: "elapsedRealtime",
                proto: "()J",
                handler: uptime_millis,
            },
            MethodSpec {
                name: "elapsedRealtimeNanos",
                proto: "()J",
                handler: elapsed_realtime_nanos,
            },
            MethodSpec {
                name: "uptimeMillis",
                proto: "()J",
                handler: uptime_millis,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/ext/SdkExtensions;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getExtensionVersion",
            proto: "(I)I",
            handler: return_zero,
        }],
    },
    // cite: frameworks-base HandlerThread.java#HandlerThread, getLooper, quit, quitSafely
    FrameworkClassSpec {
        descriptor: "Landroid/os/HandlerThread;",
        superclass: Some("Ljava/lang/Thread;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "start",
                proto: "()V",
                handler: handler_thread_start,
            },
            MethodSpec {
                name: "getLooper",
                proto: "()Landroid/os/Looper;",
                handler: main_looper,
            },
            MethodSpec {
                name: "quit",
                proto: "()Z",
                handler: handler_thread_quit,
            },
            MethodSpec {
                name: "quitSafely",
                proto: "()Z",
                handler: handler_thread_quit,
            },
        ],
    },
    // cite: frameworks-base ConditionVariable.java#ConditionVariable, open, close, block
    FrameworkClassSpec {
        descriptor: "Landroid/os/ConditionVariable;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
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
                name: "<init>",
                proto: "(Z)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "open",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "block",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "block",
                proto: "(J)Z",
                handler: return_one,
            },
        ],
    },
    // cite: frameworks-base Messenger.java#Messenger
    FrameworkClassSpec {
        descriptor: "Landroid/os/Messenger;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/Handler;)V",
                handler: messenger_init_with_handler,
            },
            // A BinderProxy target would need Message marshalling over Binder and is not implemented.
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/IBinder;)V",
                handler: messenger_init_with_binder,
            },
            // cite: frameworks-base Messenger.java#getBinder
            MethodSpec {
                name: "getBinder",
                proto: "()Landroid/os/IBinder;",
                handler: messenger_get_binder,
            },
            // cite: frameworks-base Messenger.java#send
            MethodSpec {
                name: "send",
                proto: "(Landroid/os/Message;)V",
                handler: messenger_send,
            },
        ],
    },
    // cite: frameworks-base Handler.java#MessengerImpl
    FrameworkClassSpec {
        descriptor: MESSENGER_IMPL,
        superclass: Some("Landroid/os/Binder;"),
        interfaces: &[],
        modifiers: ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base HandlerExecutor.java#HandlerExecutor, execute
    FrameworkClassSpec {
        descriptor: HANDLER_EXECUTOR,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/util/concurrent/Executor;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/Handler;)V",
                handler: handler_executor_init,
            },
            MethodSpec {
                name: "execute",
                proto: "(Ljava/lang/Runnable;)V",
                handler: handler_executor_execute,
            },
        ],
    },
];

const MESSENGER_IMPL: &str = "Landroid/os/Handler$MessengerImpl;";
const HANDLER_EXECUTOR: &str = "Landroid/os/HandlerExecutor;";

fn handler_executor_field() -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: HANDLER_EXECUTOR.to_owned(),
        name: "mHandler".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
    }
}

fn handler_executor_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([executor, handler]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(handler) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    call.write_field(executor, &handler_executor_field(), handler.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn handler_executor_execute(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([executor, command]) = call.args() else {
        return Ok(None);
    };
    let Some(handler) = call.read_field(executor, &handler_executor_field()) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let posted = export!(vm.try_java_method(
        &handler,
        "post",
        &["Ljava/lang/Runnable;"],
        "Z",
        &[command.clone()],
        depth
    ));
    if matches!(posted, DexValue::Int(0)) {
        let handler_text = export!(vm.try_java_method(
            &handler,
            "toString",
            &[],
            "Ljava/lang/String;",
            &[],
            depth
        ));
        let message = format!(
            "{} is shutting down",
            vm.string_text(&handler_text).unwrap_or_default()
        );
        let exception = vm.new_java_object(
            "Ljava/util/concurrent/RejectedExecutionException;",
            &["Ljava/lang/String;"],
            &[DexValue::String(message.into())],
            depth,
        )?;
        return Ok(Some(DexExecutionResult::Throw(exception)));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn messenger_field(name: &str, type_descriptor: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Landroid/os/Messenger;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

fn messenger_impl_handler_field() -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: MESSENGER_IMPL.to_owned(),
        name: "mHandler".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
    }
}

// cite: frameworks-base Messenger.java#Messenger(Handler)
fn messenger_init_with_handler(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([messenger, handler]) = call.args() else {
        return Ok(None);
    };
    let (messenger, handler) = (messenger.clone(), handler.clone());
    let target = call.alloc_object(MESSENGER_IMPL);
    call.write_field(&target, &messenger_impl_handler_field(), handler);
    call.write_field(
        &messenger,
        &messenger_field("mTarget", "Landroid/os/IBinder;"),
        target,
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Messenger.java#Messenger(IBinder)
fn messenger_init_with_binder(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([messenger, target]) = call.args() else {
        return Ok(None);
    };
    let (messenger, target) = (messenger.clone(), target.clone());
    if call.value_class_descriptor(&target) != Some(MESSENGER_IMPL) {
        return Ok(None);
    }
    call.write_field(
        &messenger,
        &messenger_field("mTarget", "Landroid/os/IBinder;"),
        target,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn messenger_get_binder(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([messenger]) = call.args() else {
        return Ok(None);
    };
    let target = call.read_field(
        messenger,
        &messenger_field("mTarget", "Landroid/os/IBinder;"),
    );
    Ok(target.map(DexExecutionResult::Value))
}

// cite: frameworks-base Handler.java#MessengerImpl.send
fn messenger_send(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([messenger, message]) = call.args() else {
        return Ok(None);
    };
    let message = message.clone();
    let Some(target) = call.read_field(
        messenger,
        &messenger_field("mTarget", "Landroid/os/IBinder;"),
    ) else {
        return Ok(None);
    };
    let Some(handler) = call.read_field(&target, &messenger_impl_handler_field()) else {
        return Ok(None);
    };
    dispatch_message(call, handler, message)?;
    Ok(Some(DexExecutionResult::Void))
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Thread.java#start
fn handler_thread_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .invocation()
        .and_then(|invocation| call.vm().thread_start(invocation))
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base HandlerThread.java#quit, quitSafely
fn handler_thread_quit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(thread) = call.arg(0) else {
        return Ok(None);
    };
    call.vm().mark_thread_terminated(thread);
    Ok(Some(DexExecutionResult::Int(1)))
}

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_handler(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_with_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let looper = if args.len() == 3 {
        args[1].clone()
    } else {
        DexValue::Reference(Rc::from("Landroid/os/Looper;:main"))
    };
    let key = call.value_identity_key(receiver);
    call.vm().set_handler_looper(key, looper);
    Ok(Some(DexExecutionResult::Void))
}

fn create_async(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .create_async_handler(invocation)
        .map(DexExecutionResult::Value))
}

fn post(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_handler_runnable(invocation)
        .map(|()| DexExecutionResult::Int(1)))
}

fn post_delayed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_delayed_handler_runnable(invocation)
        .map(|()| DexExecutionResult::Int(1)))
}

fn post_at_front(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .post_handler_runnable_at_front(invocation)
        .map(|()| DexExecutionResult::Int(1)))
}

fn remove_callbacks(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .remove_handler_callbacks(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn obtain_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .handler_obtain_message(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Handler.java#obtainMessage
fn obtain_message_what(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([handler, DexValue::Int(what)]) = call.args() else {
        return Ok(None);
    };
    let handler = handler.clone();
    let what = *what;
    let message = call.alloc_object("Landroid/os/Message;");
    call.write_field(
        &message,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/os/Message;".to_owned(),
            name: "what".to_owned(),
            type_descriptor: "I".to_owned(),
        },
        DexValue::Int(what),
    );
    call.write_field(
        &message,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/os/Message;".to_owned(),
            name: "target".to_owned(),
            type_descriptor: "Landroid/os/Handler;".to_owned(),
        },
        handler,
    );
    Ok(Some(DexExecutionResult::Value(message)))
}

// cite: frameworks-base Message.java#obtain
fn message_obtain_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let message = call.alloc_object("Landroid/os/Message;");
    Ok(Some(DexExecutionResult::Value(message)))
}

// cite: frameworks-base Message.java#obtain
fn message_obtain_copy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([orig]) = call.args() else {
        return Ok(None);
    };
    let orig = orig.clone();
    if matches!(orig, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let copy = call.alloc_object("Landroid/os/Message;");
    for (name, ty) in [
        ("what", "I"),
        ("arg1", "I"),
        ("arg2", "I"),
        ("obj", "Ljava/lang/Object;"),
        ("target", "Landroid/os/Handler;"),
        ("callback", "Ljava/lang/Runnable;"),
        ("data", "Landroid/os/Bundle;"),
    ] {
        let field = crate::dex::DexFieldId {
            class_descriptor: "Landroid/os/Message;".to_owned(),
            name: name.to_owned(),
            type_descriptor: ty.to_owned(),
        };
        if let Some(value) = call.read_field(&orig, &field) {
            call.write_field(&copy, &field, value);
        }
    }
    Ok(Some(DexExecutionResult::Value(copy)))
}

fn message_set_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([message, data]) = call.args() else {
        return Ok(None);
    };
    let (message, data) = (message.clone(), data.clone());
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        name: "data".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
    };
    call.write_field(&message, &field, data);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Message.java#sendToTarget
// cite: frameworks-base Handler.java#sendMessage, dispatchMessage, handleMessage
fn message_get_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([message]) = call.args() else {
        return Ok(None);
    };
    let message = message.clone();
    let field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        name: "data".to_owned(),
        type_descriptor: "Landroid/os/Bundle;".to_owned(),
    };
    if let Some(existing) = call.read_field(&message, &field) {
        if !matches!(existing, DexValue::Null | DexValue::Int(0)) {
            return Ok(Some(DexExecutionResult::Value(existing)));
        }
    }
    let data = call.alloc_object("Landroid/os/Bundle;");
    call.write_field(&message, &field, data.clone());
    Ok(Some(DexExecutionResult::Value(data)))
}

fn message_send_to_target(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([message]) = call.args() else {
        return Ok(None);
    };
    let message = message.clone();
    let target_field = crate::dex::DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        name: "target".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
    };
    let target = call
        .read_field(&message, &target_field)
        .unwrap_or(DexValue::Null);
    if matches!(target, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    if let Some(handler_class) = call.value_class_descriptor(&target).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: handler_class.clone(),
            name: "handleMessage".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/os/Message;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&handler_class, &method)?
        {
            let result = call.vm().execute_method(
                None,
                &resolved,
                Some(&[target, message]),
                call.depth() + 1,
            )?;
            match result {
                DexExecutionResult::Throw(ex) => return Ok(Some(DexExecutionResult::Throw(ex))),
                DexExecutionResult::Parked(execution) => {
                    return Ok(Some(DexExecutionResult::Parked(execution)));
                }
                _ => {}
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Handler.java#sendMessage, dispatchMessage, handleMessage
fn send_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([handler, message]) = call.args() else {
        return Ok(None);
    };
    let handler = handler.clone();
    let message = message.clone();
    dispatch_message(call, handler, message)?;
    Ok(Some(DexExecutionResult::Int(1)))
}

fn dispatch_message(
    call: &mut FrameworkCall<'_>,
    handler: DexValue,
    message: DexValue,
) -> Result<()> {
    if let Some(handler_class) = call.value_class_descriptor(&handler).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: handler_class.clone(),
            name: "handleMessage".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/os/Message;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&handler_class, &method)?
        {
            let _ = call.vm().execute_method(
                None,
                &resolved,
                Some(&[handler, message]),
                call.depth() + 1,
            )?;
        }
    }
    Ok(())
}

// cite: frameworks-base Handler.java#sendEmptyMessage
fn send_empty_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([handler, DexValue::Int(what)]) = call.args() else {
        return Ok(None);
    };
    let handler = handler.clone();
    let what = *what;
    let message = call.alloc_object("Landroid/os/Message;");
    call.write_field(
        &message,
        &crate::dex::DexFieldId {
            class_descriptor: "Landroid/os/Message;".to_owned(),
            name: "what".to_owned(),
            type_descriptor: "I".to_owned(),
        },
        DexValue::Int(what),
    );
    if let Some(handler_class) = call.value_class_descriptor(&handler).map(str::to_owned) {
        let method = crate::dex::DexMethodId {
            class_descriptor: handler_class.clone(),
            name: "handleMessage".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/os/Message;".to_owned()],
            },
        };
        if let Some(resolved) = call
            .vm()
            .resolve_exact_method_in_class_hierarchy(&handler_class, &method)?
        {
            let _ = call.vm().execute_method(
                None,
                &resolved,
                Some(&[handler, message]),
                call.depth() + 1,
            )?;
        }
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base Handler.java#removeMessages
fn remove_messages(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn get_looper(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .handler_looper(invocation)
        .map(DexExecutionResult::Value))
}

fn main_looper(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/os/Looper;:main"),
    ))))
}

fn my_looper(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: frameworks-base Looper.java#myLooper, sThreadLocal
    let main_thread = DexValue::Reference(Rc::from("Ljava/lang/Thread;:main"));
    if call.vm().current_guest_thread() != main_thread {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    main_looper(call)
}

fn is_current_thread(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let main_thread = DexValue::Reference(Rc::from("Ljava/lang/Thread;:main"));
    Ok(Some(DexExecutionResult::Int(i32::from(
        call.vm().current_guest_thread() == main_thread,
    ))))
}

fn get_thread(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljava/lang/Thread;:main"),
    ))))
}

fn uptime_millis(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        call.vm().main_thread_uptime_millis(),
    ))))
}

// cite: frameworks-base SystemClock.java#elapsedRealtimeNanos
fn elapsed_realtime_nanos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        call.vm()
            .main_thread_uptime_millis()
            .saturating_mul(1_000_000),
    ))))
}
