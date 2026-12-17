use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, InstanceFieldSpec, MethodSpec, ACC_PUBLIC,
};

use crate::framework::FrameworkFieldContext;

const SIGNATURE: &str = "Landroid/content/pm/Signature;";

// cite: frameworks-base Signature.java#Signature, mSignature, toByteArray, equals
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: SIGNATURE,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[InstanceFieldSpec {
        name: "mSignature",
        type_descriptor: "[B",
        default: default_null,
        writable: true,
    }],
    methods: &[
        // cite: frameworks-base Signature.java#Signature
        MethodSpec {
            name: "<init>",
            proto: "([B)V",
            handler: init,
        },
        // cite: frameworks-base Signature.java#toByteArray
        MethodSpec {
            name: "toByteArray",
            proto: "()[B",
            handler: to_byte_array,
        },
        // cite: frameworks-base Signature.java#equals
        MethodSpec {
            name: "equals",
            proto: "(Ljava/lang/Object;)Z",
            handler: equals,
        },
    ],
}];

fn default_null(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn signature_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: SIGNATURE.to_owned(),
        name: "mSignature".to_owned(),
        type_descriptor: "[B".to_owned(),
    }
}

fn copy_of(call: &FrameworkCall<'_>, bytes: &DexValue) -> Option<DexValue> {
    let values = call.vm().array_to_vec(bytes)?;
    Some(call.alloc_filled_array("[B", values))
}

pub(crate) fn new_signature(call: &FrameworkCall<'_>, certificate: &[u8]) -> DexValue {
    let bytes = call.alloc_filled_array(
        "[B",
        certificate
            .iter()
            .map(|byte| DexValue::Int(i32::from(*byte as i8)))
            .collect(),
    );
    let signature = call.alloc_object(SIGNATURE);
    call.write_field(&signature, &signature_field(), bytes);
    signature
}

// cite: frameworks-base Signature.java#Signature
fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(bytes)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let Some(copy) = copy_of(call, &bytes) else {
        return Ok(None);
    };
    call.write_field(&receiver, &signature_field(), copy);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Signature.java#toByteArray
fn to_byte_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(bytes) = call.read_field(&receiver, &signature_field()) else {
        return Ok(None);
    };
    Ok(copy_of(call, &bytes).map(DexExecutionResult::Value))
}

// cite: frameworks-base Signature.java#equals
fn equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(other)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    if call.value_class_descriptor(&other) != Some(SIGNATURE) {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let (Some(left), Some(right)) = (
        call.read_field(&receiver, &signature_field()),
        call.read_field(&other, &signature_field()),
    ) else {
        return Ok(None);
    };
    let Some(same) = call.vm().array_equals(&left, &right) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(same))))
}
