use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

use super::capabilities::{bit, bits_of, DEFAULT_REQUEST_CAPABILITIES};
use super::host_state::{read_bits, write_bits};
use crate::framework::state::NetworkBits;

pub(crate) const NETWORK_REQUEST: &str = "Landroid/net/NetworkRequest;";
const NETWORK_REQUEST_BUILDER: &str = "Landroid/net/NetworkRequest$Builder;";

// cite: frameworks-base NetworkRequest.java#Builder, addCapability, removeCapability, addTransport, removeTransport, build
// cite: frameworks-base NetworkCapabilities.java#DEFAULT_CAPABILITIES
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: NETWORK_REQUEST,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: NETWORK_REQUEST_BUILDER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: builder_init,
            },
            MethodSpec {
                name: "addCapability",
                proto: "(I)Landroid/net/NetworkRequest$Builder;",
                handler: add_capability,
            },
            MethodSpec {
                name: "removeCapability",
                proto: "(I)Landroid/net/NetworkRequest$Builder;",
                handler: remove_capability,
            },
            MethodSpec {
                name: "addTransport",
                proto: "(I)Landroid/net/NetworkRequest$Builder;",
                handler: add_transport,
            },
            MethodSpec {
                name: "removeTransport",
                proto: "(I)Landroid/net/NetworkRequest$Builder;",
                handler: remove_transport,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/net/NetworkRequest;",
                handler: build,
            },
        ],
    },
];

pub(crate) fn request_bits(call: &FrameworkCall<'_>, request: &DexValue) -> Option<NetworkBits> {
    read_bits(call.vm(), request, NETWORK_REQUEST)
}

fn builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let bits = NetworkBits {
        capabilities: bits_of(&DEFAULT_REQUEST_CAPABILITIES),
        transports: 0,
    };
    write_bits(call.vm(), receiver, NETWORK_REQUEST_BUILDER, bits);
    Ok(Some(DexExecutionResult::Void))
}

fn edit_builder(
    call: &mut FrameworkCall<'_>,
    edit: fn(&mut NetworkBits, u64),
) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(index))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if !(0..64).contains(index) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let Some(mut bits) = read_bits(call.vm(), receiver, NETWORK_REQUEST_BUILDER) else {
        return Ok(None);
    };
    edit(&mut bits, bit(*index));
    write_bits(call.vm(), receiver, NETWORK_REQUEST_BUILDER, bits);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn add_capability(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    edit_builder(call, |bits, mask| bits.capabilities |= mask)
}

fn remove_capability(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    edit_builder(call, |bits, mask| bits.capabilities &= !mask)
}

fn add_transport(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    edit_builder(call, |bits, mask| bits.transports |= mask)
}

fn remove_transport(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    edit_builder(call, |bits, mask| bits.transports &= !mask)
}

fn build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(bits) = read_bits(call.vm(), receiver, NETWORK_REQUEST_BUILDER) else {
        return Ok(None);
    };
    let request = call.alloc_object(NETWORK_REQUEST);
    write_bits(call.vm(), &request, NETWORK_REQUEST, bits);
    Ok(Some(DexExecutionResult::Value(request)))
}
