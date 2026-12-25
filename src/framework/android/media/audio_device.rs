use std::rc::Rc;

use super::codec_events::{field, is_null};
use super::noop_void;
use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::os::message_pool;
use crate::framework::helpers::map_identity_key;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_ABSTRACT, ACC_FINAL,
    ACC_PUBLIC,
};

const CALLBACK: &str = "Landroid/media/AudioDeviceCallback;";
const DEVICE_INFO: &str = "Landroid/media/AudioDeviceInfo;";
const DEVICE_INFOS: &str = "[Landroid/media/AudioDeviceInfo;";
const EVENT_HANDLER: &str = "Landroid/media/AudioManager$NativeEventHandlerDelegate$1;";
const MESSAGE: &str = "Landroid/os/Message;";

// cite: frameworks-base AudioDeviceInfo.java#TYPE_BUILTIN_SPEAKER, TYPE_BUILTIN_MIC
const TYPE_BUILTIN_SPEAKER: i32 = 2;
const TYPE_BUILTIN_MIC: i32 = 15;
const SPEAKER: &str = "Landroid/media/AudioDeviceInfo;:speaker";
const MICROPHONE: &str = "Landroid/media/AudioDeviceInfo;:microphone";

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    // cite: frameworks-base AudioDeviceCallback.java#onAudioDevicesAdded, onAudioDevicesRemoved
    FrameworkClassSpec {
        descriptor: CALLBACK,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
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
                name: "onAudioDevicesAdded",
                proto: "([Landroid/media/AudioDeviceInfo;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onAudioDevicesRemoved",
                proto: "([Landroid/media/AudioDeviceInfo;)V",
                handler: noop_void,
            },
        ],
    },
    // cite: frameworks-base AudioDeviceInfo.java#getType
    FrameworkClassSpec {
        descriptor: DEVICE_INFO,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec::int("TYPE_BUILTIN_SPEAKER", TYPE_BUILTIN_SPEAKER),
            StaticFieldSpec::int("TYPE_BUILTIN_MIC", TYPE_BUILTIN_MIC),
        ],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getType",
            proto: "()I",
            handler: device_type,
        }],
    },
    // cite: frameworks-base AudioManager.java#NativeEventHandlerDelegate, handleMessage
    FrameworkClassSpec {
        descriptor: EVENT_HANDLER,
        superclass: Some("Landroid/os/Handler;"),
        interfaces: &[],
        modifiers: 0,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "handleMessage",
            proto: "(Landroid/os/Message;)V",
            handler: deliver_devices,
        }],
    },
];

fn callback_field() -> DexFieldId {
    field(EVENT_HANDLER, "val$callback", CALLBACK)
}

fn device(name: &str) -> DexValue {
    DexValue::Reference(Rc::from(name))
}

// cite: frameworks-base AudioDeviceInfo.java#getType
fn device_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Reference(name)]) = call.args() else {
        return Ok(None);
    };
    Ok(match name.as_ref() {
        SPEAKER => Some(DexExecutionResult::Int(TYPE_BUILTIN_SPEAKER)),
        MICROPHONE => Some(DexExecutionResult::Int(TYPE_BUILTIN_MIC)),
        _ => None,
    })
}

// cite: frameworks-base AudioManager.java#getAudioDevicesForAttributes
pub(super) fn devices_for_attributes(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, attributes]) = call.args() else {
        return Ok(None);
    };
    let devices = if is_null(attributes) {
        Vec::new()
    } else {
        vec![device(SPEAKER)]
    };
    let list = call.vm().new_array_list(devices, call.depth())?;
    let unmodifiable = call.vm().call_java_static(
        "Ljava/util/Collections;",
        "unmodifiableList",
        &["Ljava/util/List;"],
        "Ljava/util/List;",
        &[list],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(unmodifiable)))
}

// cite: frameworks-base AudioManager.java#registerAudioDeviceCallback, broadcastDeviceListChange_sync, MSG_DEVICES_CALLBACK_REGISTERED
pub(super) fn register_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, callback, handler]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let registered = vm
        .framework()
        .audio
        .borrow()
        .device_callbacks
        .contains(callback);
    if is_null(callback) || registered {
        return Ok(Some(DexExecutionResult::Void));
    }
    vm.framework()
        .audio
        .borrow_mut()
        .device_callbacks
        .push(callback.clone());

    let event_handler = vm.allocate_object(EVENT_HANDLER.to_owned());
    let key = map_identity_key(&event_handler);
    if let Some(looper) = vm.vm_handler_looper(&map_identity_key(handler)) {
        vm.set_handler_looper(key.clone(), looper);
    }
    vm.write_stored_instance_field(&event_handler, &callback_field(), callback.clone());
    let devices = vm.allocate_filled_array(
        DEVICE_INFOS.to_owned(),
        vec![device(SPEAKER), device(MICROPHONE)],
    );
    let message = message_pool::obtain(vm);
    vm.write_stored_instance_field(
        &message,
        &field(MESSAGE, "obj", "Ljava/lang/Object;"),
        devices,
    );
    vm.write_stored_instance_field(
        &message,
        &field(MESSAGE, "target", "Landroid/os/Handler;"),
        event_handler,
    );
    vm.vm_post_handler_runnable(key, message, 0, false);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioManager.java#unregisterAudioDeviceCallback
pub(super) fn unregister_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, callback]) = call.args() else {
        return Ok(None);
    };
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .device_callbacks
        .retain(|registered| registered != callback);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioManager.java#MSG_DEVICES_CALLBACK_REGISTERED, handleMessage
fn deliver_devices(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([handler, message]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let (Some(callback), Some(devices)) = (
        vm.read_stored_instance_field(handler, &callback_field()),
        vm.read_stored_instance_field(message, &field(MESSAGE, "obj", "Ljava/lang/Object;")),
    ) else {
        return Ok(None);
    };
    let delivered = vm.try_java_method(
        &callback,
        "onAudioDevicesAdded",
        &[DEVICE_INFOS],
        "V",
        &[devices],
        call.depth(),
    )?;
    Ok(Some(match delivered {
        Ok(_) => DexExecutionResult::Void,
        Err(thrown) => thrown,
    }))
}
