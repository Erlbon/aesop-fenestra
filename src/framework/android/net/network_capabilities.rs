use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

use super::capabilities::{bit, CAPABILITY_FIELDS};
use super::host_state::{read_bits, NETWORK_CAPABILITIES};

// cite: frameworks-base NetworkCapabilities.java#hasCapability, hasTransport, mNetworkCapabilities, mTransportTypes
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: NETWORK_CAPABILITIES,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: CAPABILITY_FIELDS,
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "hasCapability",
            proto: "(I)Z",
            handler: has_capability,
        },
        MethodSpec {
            name: "hasTransport",
            proto: "(I)Z",
            handler: has_transport,
        },
    ],
}];

fn has_capability(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(index))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(bits) = read_bits(call.vm(), receiver, NETWORK_CAPABILITIES) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        bits.capabilities & bit(*index) != 0,
    ))))
}

fn has_transport(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(index))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(bits) = read_bits(call.vm(), receiver, NETWORK_CAPABILITIES) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        bits.transports & bit(*index) != 0,
    ))))
}
