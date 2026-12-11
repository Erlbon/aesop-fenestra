use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::{Result, WinedroidError};
use crate::framework::state::{DeliveredNetwork, NetworkBits};
use crate::framework::vm::FrameworkVm;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC, ACC_STATIC};

use super::capabilities::{host_network_bits, satisfies};
use super::host_state::{
    capabilities_object, change_generation, default_network, network_object, NETWORK,
    NETWORK_CAPABILITIES,
};

pub(crate) const NETWORK_CALLBACK: &str = "Landroid/net/ConnectivityManager$NetworkCallback;";

// cite: frameworks-base ConnectivityManager.java#NetworkCallback
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: NETWORK_CALLBACK,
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
            handler: init,
        },
        MethodSpec {
            name: "<init>",
            proto: "(I)V",
            handler: init,
        },
    ],
}];

fn init(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

enum Delivery {
    Available(u32, NetworkBits),
    CapabilitiesChanged(u32, NetworkBits),
    Lost(u32),
}

// cite: frameworks-base ConnectivityManager.java#CallbackHandler, CALLBACK_AVAILABLE, CALLBACK_CAP_CHANGED, CALLBACK_LOST
pub(crate) fn pump_network_callbacks(vm: &dyn FrameworkVm, depth: usize) -> Result<usize> {
    if vm
        .framework()
        .connectivity
        .borrow()
        .registrations
        .is_empty()
    {
        return Ok(0);
    }
    let generation = change_generation(vm)?;
    let needs_pass = {
        let state = vm.framework().connectivity.borrow();
        state.last_generation != Some(generation)
            || state
                .registrations
                .iter()
                .any(|registration| registration.fresh)
    };
    if !needs_pass {
        return Ok(0);
    }
    let current = default_network(vm);
    let deliveries = {
        let mut state = vm.framework().connectivity.borrow_mut();
        state.last_generation = Some(generation);
        for registration in state.registrations.iter_mut() {
            registration.fresh = false;
        }
        let Ok(current) = current else {
            return Ok(0);
        };
        let offered = current
            .as_ref()
            .map(|network| (network.interface_index, host_network_bits(network)));
        let mut deliveries: Vec<(DexValue, Delivery)> = Vec::new();
        for registration in state.registrations.iter_mut() {
            let matching = offered.filter(|(_, bits)| satisfies(registration.wanted, *bits));
            let callback = registration.callback.clone();
            match (registration.delivered, matching) {
                (None, Some((interface_index, bits))) => {
                    deliveries.push((callback, Delivery::Available(interface_index, bits)));
                    registration.delivered = Some(DeliveredNetwork {
                        interface_index,
                        capabilities: bits.capabilities,
                    });
                }
                (Some(previous), Some((interface_index, bits)))
                    if previous.interface_index != interface_index =>
                {
                    deliveries.push((callback.clone(), Delivery::Available(interface_index, bits)));
                    deliveries.push((callback, Delivery::Lost(previous.interface_index)));
                    registration.delivered = Some(DeliveredNetwork {
                        interface_index,
                        capabilities: bits.capabilities,
                    });
                }
                (Some(previous), Some((interface_index, bits)))
                    if previous.capabilities != bits.capabilities =>
                {
                    deliveries.push((
                        callback,
                        Delivery::CapabilitiesChanged(interface_index, bits),
                    ));
                    registration.delivered = Some(DeliveredNetwork {
                        interface_index,
                        capabilities: bits.capabilities,
                    });
                }
                (Some(previous), None) => {
                    deliveries.push((callback, Delivery::Lost(previous.interface_index)));
                    registration.delivered = None;
                }
                _ => {}
            }
        }
        deliveries
    };

    let count = deliveries.len();
    for (callback, delivery) in deliveries {
        deliver(vm, &callback, delivery, depth)?;
    }
    Ok(count)
}

fn deliver(
    vm: &dyn FrameworkVm,
    callback: &DexValue,
    delivery: Delivery,
    depth: usize,
) -> Result<()> {
    match delivery {
        Delivery::Available(interface_index, bits) => {
            let network = network_object(vm, interface_index);
            call_callback(
                vm,
                callback,
                "onAvailable",
                "VL",
                &[NETWORK],
                &[network.clone()],
                depth,
            )?;
            deliver_capabilities(vm, callback, &network, bits, depth)?;
            report_link_properties_gap(vm, callback)?;
            call_callback(
                vm,
                callback,
                "onBlockedStatusChanged",
                "VLZ",
                &[NETWORK, "Z"],
                &[network, DexValue::Int(0)],
                depth,
            )?;
        }
        Delivery::CapabilitiesChanged(interface_index, bits) => {
            let network = network_object(vm, interface_index);
            deliver_capabilities(vm, callback, &network, bits, depth)?;
        }
        Delivery::Lost(interface_index) => {
            let network = network_object(vm, interface_index);
            call_callback(vm, callback, "onLost", "VL", &[NETWORK], &[network], depth)?;
        }
    }
    Ok(())
}

fn deliver_capabilities(
    vm: &dyn FrameworkVm,
    callback: &DexValue,
    network: &DexValue,
    bits: NetworkBits,
    depth: usize,
) -> Result<()> {
    let capabilities = capabilities_object(vm, bits);
    call_callback(
        vm,
        callback,
        "onCapabilitiesChanged",
        "VLL",
        &[NETWORK, NETWORK_CAPABILITIES],
        &[network.clone(), capabilities],
        depth,
    )
}

fn report_link_properties_gap(vm: &dyn FrameworkVm, callback: &DexValue) -> Result<()> {
    let Some(class_descriptor) = crate::framework::helpers::value_class_descriptor(callback) else {
        return Ok(());
    };
    let method = callback_method(
        "onLinkPropertiesChanged",
        "VLL",
        &[NETWORK, "Landroid/net/LinkProperties;"],
        class_descriptor,
    );
    if vm
        .resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        .is_some()
    {
        let _ = WinedroidError::new(format!(
            "{class_descriptor}.onLinkPropertiesChanged is overridden but no LinkProperties exist yet\nnext missing primitive: class Landroid/net/LinkProperties;"
        ));
    }
    Ok(())
}

fn callback_method(
    name: &str,
    shorty: &str,
    parameters: &[&str],
    class_descriptor: &str,
) -> DexMethodId {
    DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: name.to_owned(),
        proto: DexProto {
            shorty: shorty.to_owned(),
            return_type: "V".to_owned(),
            parameters: parameters
                .iter()
                .map(|parameter| (*parameter).to_owned())
                .collect(),
        },
    }
}

fn call_callback(
    vm: &dyn FrameworkVm,
    callback: &DexValue,
    name: &str,
    shorty: &str,
    parameters: &[&str],
    arguments: &[DexValue],
    depth: usize,
) -> Result<()> {
    let Some(class_descriptor) = crate::framework::helpers::value_class_descriptor(callback) else {
        return Ok(());
    };
    let method = callback_method(name, shorty, parameters, class_descriptor);
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
    else {
        return Ok(());
    };
    let mut full_arguments = Vec::with_capacity(arguments.len() + 1);
    full_arguments.push(callback.clone());
    full_arguments.extend_from_slice(arguments);
    match vm.execute_method(None, &resolved, Some(&full_arguments), depth + 1)? {
        DexExecutionResult::Throw(_) => Err(WinedroidError::new(format!(
            "{class_descriptor}.{name} threw an uncaught guest exception"
        ))),
        _ => Ok(()),
    }
}
