use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_PUBLIC,
};

const DIGEST_INPUT_STREAM: &str = "Ljava/security/DigestInputStream;";
const FILTER_INPUT_STREAM: &str = "Ljava/io/FilterInputStream;";

// cite: libcore DigestInputStream.java#DigestInputStream, read, on, getMessageDigest, setMessageDigest
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: DIGEST_INPUT_STREAM,
    superclass: Some(FILTER_INPUT_STREAM),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[
        InstanceFieldSpec {
            name: "digest",
            type_descriptor: "Ljava/security/MessageDigest;",
            default: default_null,
            writable: true,
        },
        InstanceFieldSpec {
            name: "on",
            type_descriptor: "Z",
            default: default_true,
            writable: true,
        },
    ],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/io/InputStream;Ljava/security/MessageDigest;)V",
            handler: init,
        },
        MethodSpec {
            name: "read",
            proto: "()I",
            handler: read_byte,
        },
        MethodSpec {
            name: "read",
            proto: "([BII)I",
            handler: read_range,
        },
        MethodSpec {
            name: "on",
            proto: "(Z)V",
            handler: set_on,
        },
        MethodSpec {
            name: "getMessageDigest",
            proto: "()Ljava/security/MessageDigest;",
            handler: get_message_digest,
        },
        MethodSpec {
            name: "setMessageDigest",
            proto: "(Ljava/security/MessageDigest;)V",
            handler: set_message_digest,
        },
    ],
}];

fn default_null(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn default_true(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(1))
}

fn stream_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: FILTER_INPUT_STREAM.to_owned(),
        type_descriptor: "Ljava/io/InputStream;".to_owned(),
        name: "in".to_owned(),
    }
}

fn digest_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: DIGEST_INPUT_STREAM.to_owned(),
        type_descriptor: "Ljava/security/MessageDigest;".to_owned(),
        name: "digest".to_owned(),
    }
}

fn on_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: DIGEST_INPUT_STREAM.to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "on".to_owned(),
    }
}

fn proto(shorty: &str, return_type: &str, parameters: &[&str]) -> DexProto {
    DexProto {
        shorty: shorty.to_owned(),
        return_type: return_type.to_owned(),
        parameters: parameters.iter().map(|p| (*p).to_owned()).collect(),
    }
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, stream, digest]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &stream_field(), stream.clone());
    call.write_field(receiver, &digest_field(), digest.clone());
    call.write_field(receiver, &on_field(), DexValue::Int(1));
    Ok(Some(DexExecutionResult::Void))
}

fn digest_is_on(call: &FrameworkCall<'_>, receiver: &DexValue) -> Option<DexValue> {
    let on = matches!(
        call.read_field(receiver, &on_field()),
        Some(DexValue::Int(value)) if value != 0
    );
    let digest = call.read_field(receiver, &digest_field())?;
    (on && call.value_is_object_like(&digest)).then_some(digest)
}

// cite: libcore DigestInputStream.java#read
fn read_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    read_through(call, &receiver, proto("I", "I", &[]), Vec::new(), None)
}

// cite: libcore DigestInputStream.java#read
fn read_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, buffer, offset, length]) = call.args() else {
        return Ok(None);
    };
    let (receiver, buffer, offset, length) = (
        receiver.clone(),
        buffer.clone(),
        offset.clone(),
        length.clone(),
    );
    read_through(
        call,
        &receiver,
        proto("ILII", "I", &["[B", "I", "I"]),
        vec![buffer.clone(), offset.clone(), length],
        Some((buffer, offset)),
    )
}

fn read_through(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    read_proto: DexProto,
    arguments: Vec<DexValue>,
    range: Option<(DexValue, DexValue)>,
) -> Result<Option<DexExecutionResult>> {
    let Some(stream) = call.read_field(receiver, &stream_field()) else {
        return Ok(None);
    };
    let depth = call.depth();
    let result = call.vm().dispatch_object_method(
        &stream,
        "read",
        read_proto,
        arguments,
        "DigestInputStream.read",
        depth,
    )?;
    let digest = digest_is_on(call, receiver);
    match (result, digest) {
        (DexExecutionResult::Parked(mut execution), Some(digest)) => {
            call.vm()
                .append_parked_digest_update(&mut execution, digest, range);
            Ok(Some(DexExecutionResult::Parked(execution)))
        }
        (DexExecutionResult::Int(count), Some(digest)) => {
            update_digest(call, &digest, range.as_ref(), count)?;
            Ok(Some(DexExecutionResult::Int(count)))
        }
        (result, _) => Ok(Some(result)),
    }
}

fn update_digest(
    call: &mut FrameworkCall<'_>,
    digest: &DexValue,
    range: Option<&(DexValue, DexValue)>,
    count: i32,
) -> Result<()> {
    let depth = call.depth() + 1;
    match range {
        Some((buffer, offset)) if count > 0 => {
            call.vm().dispatch_object_value_method(
                digest,
                "update",
                proto("VLII", "V", &["[B", "I", "I"]),
                vec![buffer.clone(), offset.clone(), DexValue::Int(count)],
                "DigestInputStream.read",
                depth,
            )?;
        }
        None if count != -1 => {
            call.vm().dispatch_object_value_method(
                digest,
                "update",
                proto("VB", "V", &["B"]),
                vec![DexValue::Int(i32::from(count as u8 as i8))],
                "DigestInputStream.read",
                depth,
            )?;
        }
        _ => {}
    }
    Ok(())
}

// cite: libcore DigestInputStream.java#on
fn set_on(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(on)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &on_field(), DexValue::Int(*on));
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore DigestInputStream.java#getMessageDigest
fn get_message_digest(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let Some(digest) = call.read_field(receiver, &digest_field()) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(digest)))
}

// cite: libcore DigestInputStream.java#setMessageDigest
fn set_message_digest(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, digest]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &digest_field(), digest.clone());
    Ok(Some(DexExecutionResult::Void))
}
