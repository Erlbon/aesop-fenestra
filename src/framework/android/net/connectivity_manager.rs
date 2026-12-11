use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{CallbackRegistration, NetworkBits};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

use super::capabilities::{default_network_request, host_network_bits, is_metered, satisfies};
use super::host_state::{
    capabilities_object, change_generation, default_network, interface_of, network_object,
};
use super::network_info::connected_network_info;
use super::network_request::request_bits;

// cite: frameworks-base Context.java#CONNECTIVITY_SERVICE
// cite: frameworks-base ConnectivityManager.java#getActiveNetwork, getActiveNetworkInfo, getNetworkCapabilities, isActiveNetworkMetered, registerDefaultNetworkCallback, registerNetworkCallback, unregisterNetworkCallback
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/net/ConnectivityManager;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "getActiveNetworkInfo",
            proto: "()Landroid/net/NetworkInfo;",
            handler: get_active_network_info,
        },
        MethodSpec {
            name: "getActiveNetwork",
            proto: "()Landroid/net/Network;",
            handler: get_active_network,
        },
        MethodSpec {
            name: "getNetworkCapabilities",
            proto: "(Landroid/net/Network;)Landroid/net/NetworkCapabilities;",
            handler: get_network_capabilities,
        },
        MethodSpec {
            name: "isActiveNetworkMetered",
            proto: "()Z",
            handler: is_active_network_metered,
        },
        MethodSpec {
            name: "registerDefaultNetworkCallback",
            proto: "(Landroid/net/ConnectivityManager$NetworkCallback;)V",
            handler: register_default_network_callback,
        },
        MethodSpec {
            name: "registerDefaultNetworkCallback",
            proto: "(Landroid/net/ConnectivityManager$NetworkCallback;Landroid/os/Handler;)V",
            handler: register_default_network_callback,
        },
        MethodSpec {
            name: "registerNetworkCallback",
            proto: "(Landroid/net/NetworkRequest;Landroid/net/ConnectivityManager$NetworkCallback;)V",
            handler: register_network_callback,
        },
        MethodSpec {
            name: "registerNetworkCallback",
            proto: "(Landroid/net/NetworkRequest;Landroid/net/ConnectivityManager$NetworkCallback;Landroid/os/Handler;)V",
            handler: register_network_callback,
        },
        MethodSpec {
            name: "unregisterNetworkCallback",
            proto: "(Landroid/net/ConnectivityManager$NetworkCallback;)V",
            handler: unregister_network_callback,
        },
    ],
}];

fn active_network_interface(call: &FrameworkCall<'_>) -> Result<Option<u32>> {
    let Some(network) = default_network(call.vm())? else {
        return Ok(None);
    };
    let offered = host_network_bits(&network);
    Ok(satisfies(default_network_request(), offered).then_some(network.interface_index))
}

fn get_active_network(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = match active_network_interface(call)? {
        Some(interface_index) => network_object(call.vm(), interface_index),
        None => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

fn get_active_network_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if active_network_interface(call)?.is_none() {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    Ok(connected_network_info(call.vm()).map(DexExecutionResult::Value))
}

fn get_network_capabilities(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(network) = call.arg(1) else {
        return Ok(None);
    };
    let Some(asked) = interface_of(call.vm(), network) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let value = match default_network(call.vm())? {
        Some(current) if current.interface_index == asked => {
            capabilities_object(call.vm(), host_network_bits(&current))
        }
        _ => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

fn is_active_network_metered(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let offered = match default_network(call.vm())? {
        Some(current) => {
            let bits = host_network_bits(&current);
            satisfies(default_network_request(), bits).then_some(bits)
        }
        None => None,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(is_metered(
        offered,
    )))))
}

fn register(
    call: &mut FrameworkCall<'_>,
    callback: &DexValue,
    wanted: NetworkBits,
) -> Result<Option<DexExecutionResult>> {
    if matches!(callback, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    change_generation(call.vm())?;
    let key = call.value_identity_key(callback);
    let mut state = call.vm().framework().connectivity.borrow_mut();
    if state
        .registrations
        .iter()
        .any(|registration| registration.callback_key == key)
    {
        drop(state);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    state.registrations.push(CallbackRegistration {
        callback: callback.clone(),
        callback_key: key,
        wanted,
        fresh: true,
        delivered: None,
    });
    Ok(Some(DexExecutionResult::Void))
}

fn register_default_network_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(callback) = call.arg(1).cloned() else {
        return Ok(None);
    };
    register(call, &callback, default_network_request())
}

fn register_network_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(request), Some(callback)) = (call.arg(1).cloned(), call.arg(2).cloned()) else {
        return Ok(None);
    };
    let Some(wanted) = request_bits(call, &request) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    register(call, &callback, wanted)
}

fn unregister_network_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(callback) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let key = call.value_identity_key(&callback);
    let mut state = call.vm().framework().connectivity.borrow_mut();
    let before = state.registrations.len();
    state
        .registrations
        .retain(|registration| registration.callback_key != key);
    let removed = state.registrations.len() != before;
    drop(state);
    if removed {
        Ok(Some(DexExecutionResult::Void))
    } else {
        Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )))
    }
}
