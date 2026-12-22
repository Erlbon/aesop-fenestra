use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const RECEIVER: &str = "Landroid/os/ResultReceiver;";

// cite: frameworks-base ResultReceiver.java#ResultReceiver, send, onReceiveResult, describeContents
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: RECEIVER,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Landroid/os/Handler;)V",
            handler: init,
        },
        MethodSpec {
            name: "send",
            proto: "(ILandroid/os/Bundle;)V",
            handler: send,
        },
        MethodSpec {
            name: "onReceiveResult",
            proto: "(ILandroid/os/Bundle;)V",
            handler: on_receive_result,
        },
        MethodSpec {
            name: "describeContents",
            proto: "()I",
            handler: describe_contents,
        },
    ],
}];

fn handler_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: RECEIVER.to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "mHandler".to_owned(),
    }
}

// cite: frameworks-base ResultReceiver.java#ResultReceiver
fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(handler)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    call.write_field(receiver, &handler_field(), handler.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ResultReceiver.java#send
fn send(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(code), Some(data)) = (call.arg(0), call.arg(1), call.arg(2)) else {
        return Ok(None);
    };
    let handler = call.read_field(receiver, &handler_field());
    if !matches!(handler, None | Some(DexValue::Null | DexValue::Int(0))) {
        return Ok(None);
    }
    let result = call.vm().dispatch_object_method(
        receiver,
        "onReceiveResult",
        DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/os/Bundle;".to_owned()],
        },
        vec![code.clone(), data.clone()],
        "ResultReceiver.send",
        call.depth(),
    )?;
    Ok(Some(result))
}

// cite: frameworks-base ResultReceiver.java#onReceiveResult
fn on_receive_result(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ResultReceiver.java#describeContents
fn describe_contents(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}
