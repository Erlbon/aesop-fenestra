use crate::dex::DexFieldId;
use crate::dex_interpreter::DexValue;
use crate::error::{FenestraError, Result};
use crate::framework::state::NetworkBits;
use crate::framework::vm::FrameworkVm;
use crate::host_network::{system_source, HostNetwork};

pub(crate) const NETWORK: &str = "Landroid/net/Network;";
pub(crate) const NETWORK_CAPABILITIES: &str = "Landroid/net/NetworkCapabilities;";

pub(crate) fn field(class_descriptor: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn host_state_error(reason: &str) -> FenestraError {
    FenestraError::new(format!(
        "the host network state could not be read: {reason}\nnext missing primitive: host network state"
    ))
}

pub(crate) fn change_generation(vm: &dyn FrameworkVm) -> Result<u64> {
    let mut state = vm.framework().connectivity.borrow_mut();
    if state.source.is_none() {
        let source = system_source().map_err(|reason| host_state_error(&reason))?;
        state.source = Some(source);
    }
    Ok(state
        .source
        .as_ref()
        .map_or(0, |source| source.change_generation()))
}

pub(crate) fn default_network(vm: &dyn FrameworkVm) -> Result<Option<HostNetwork>> {
    let mut state = vm.framework().connectivity.borrow_mut();
    if state.source.is_none() {
        let source = system_source().map_err(|reason| host_state_error(&reason))?;
        state.source = Some(source);
    }
    let Some(source) = state.source.as_ref() else {
        return Ok(None);
    };
    let generation = source.change_generation();
    if let Some((read_at, network)) = &state.last_reading {
        if *read_at == generation {
            return Ok(network.clone());
        }
    }
    let network = source
        .default_network()
        .map_err(|reason| host_state_error(&reason))?;
    state.last_reading = Some((generation, network.clone()));
    Ok(network)
}

fn network_id_field() -> DexFieldId {
    field(NETWORK, "netId", "I")
}

pub(crate) fn network_object(vm: &dyn FrameworkVm, interface_index: u32) -> DexValue {
    if let Some(existing) = vm
        .framework()
        .connectivity
        .borrow()
        .networks
        .get(&interface_index)
    {
        return existing.clone();
    }
    let network = vm.allocate_object(NETWORK.to_owned());
    vm.write_stored_instance_field(
        &network,
        &network_id_field(),
        DexValue::Int(interface_index as i32),
    );
    vm.framework()
        .connectivity
        .borrow_mut()
        .networks
        .insert(interface_index, network.clone());
    network
}

pub(crate) fn interface_of(vm: &dyn FrameworkVm, network: &DexValue) -> Option<u32> {
    match vm.read_stored_instance_field(network, &network_id_field()) {
        Some(DexValue::Int(id)) => Some(id as u32),
        _ => None,
    }
}

pub(crate) fn bits_fields(class_descriptor: &str) -> (DexFieldId, DexFieldId) {
    (
        field(class_descriptor, "capabilities", "J"),
        field(class_descriptor, "transports", "J"),
    )
}

pub(crate) fn write_bits(
    vm: &dyn FrameworkVm,
    object: &DexValue,
    class_descriptor: &str,
    bits: NetworkBits,
) {
    let (capabilities, transports) = bits_fields(class_descriptor);
    vm.write_stored_instance_field(
        object,
        &capabilities,
        DexValue::Long(bits.capabilities as i64),
    );
    vm.write_stored_instance_field(object, &transports, DexValue::Long(bits.transports as i64));
}

pub(crate) fn read_bits(
    vm: &dyn FrameworkVm,
    object: &DexValue,
    class_descriptor: &str,
) -> Option<NetworkBits> {
    let (capabilities, transports) = bits_fields(class_descriptor);
    let read = |name: &DexFieldId| match vm.read_stored_instance_field(object, name) {
        Some(DexValue::Long(value)) => Some(value as u64),
        _ => None,
    };
    Some(NetworkBits {
        capabilities: read(&capabilities)?,
        transports: read(&transports)?,
    })
}

pub(crate) fn capabilities_object(vm: &dyn FrameworkVm, bits: NetworkBits) -> DexValue {
    let object = vm.allocate_object(NETWORK_CAPABILITIES.to_owned());
    write_bits(vm, &object, NETWORK_CAPABILITIES, bits);
    object
}
