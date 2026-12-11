use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ENUM, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

use super::host_state::field;

pub(crate) const NETWORK_INFO: &str = "Landroid/net/NetworkInfo;";
const NETWORK_INFO_STATE: &str = "Landroid/net/NetworkInfo$State;";

// cite: frameworks-base NetworkInfo.java#State, getState, isConnected, isConnectedOrConnecting
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: NETWORK_INFO,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getState",
                proto: "()Landroid/net/NetworkInfo$State;",
                handler: get_state,
            },
            MethodSpec {
                name: "isConnected",
                proto: "()Z",
                handler: is_connected,
            },
            MethodSpec {
                name: "isConnectedOrConnecting",
                proto: "()Z",
                handler: is_connected_or_connecting,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: NETWORK_INFO_STATE,
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_STATIC | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "CONNECTED",
            "CONNECTING",
            "DISCONNECTED",
            "DISCONNECTING",
            "SUSPENDED",
            "UNKNOWN",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

pub(crate) fn connected_network_info(vm: &dyn FrameworkVm) -> Option<DexValue> {
    let info = vm.allocate_object(NETWORK_INFO.to_owned());
    let state =
        vm.bootstrap_static_field(&field(NETWORK_INFO_STATE, "CONNECTED", NETWORK_INFO_STATE))?;
    vm.write_stored_instance_field(&info, &state_field(), state);
    vm.write_stored_instance_field(
        &info,
        &state_name_field(),
        DexValue::String(Rc::from("CONNECTED")),
    );
    Some(info)
}

fn state_field() -> DexFieldId {
    field(NETWORK_INFO, "mState", NETWORK_INFO_STATE)
}

fn state_name_field() -> DexFieldId {
    field(NETWORK_INFO, "mStateName", "Ljava/lang/String;")
}

fn get_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &state_field())
        .map(DexExecutionResult::Value))
}

fn state_is(call: &FrameworkCall<'_>, names: &[&str]) -> Option<bool> {
    let receiver = call.arg(0)?;
    match call.read_field(receiver, &state_name_field())? {
        DexValue::String(name) => Some(names.contains(&name.as_ref())),
        _ => None,
    }
}

fn is_connected(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(state_is(call, &["CONNECTED"]).map(|value| DexExecutionResult::Int(i32::from(value))))
}

fn is_connected_or_connecting(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(state_is(call, &["CONNECTED", "CONNECTING"])
        .map(|value| DexExecutionResult::Int(i32::from(value))))
}
