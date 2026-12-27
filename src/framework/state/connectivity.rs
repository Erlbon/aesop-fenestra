use crate::framework::reachability::{holds, Pass};
use std::collections::HashMap;

use crate::dex_interpreter::DexValue;
use crate::host_network::{HostNetwork, HostNetworkSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NetworkBits {
    pub(crate) capabilities: u64,
    pub(crate) transports: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeliveredNetwork {
    pub(crate) interface_index: u32,
    pub(crate) capabilities: u64,
}

pub(crate) struct CallbackRegistration {
    pub(crate) callback: DexValue,
    pub(crate) callback_key: String,
    pub(crate) wanted: NetworkBits,
    pub(crate) fresh: bool,
    pub(crate) delivered: Option<DeliveredNetwork>,
}

pub(crate) struct ConnectivityState {
    pub(crate) source: Option<Box<dyn HostNetworkSource>>,
    pub(crate) registrations: Vec<CallbackRegistration>,
    pub(crate) networks: HashMap<u32, DexValue>,
    pub(crate) last_generation: Option<u64>,
    pub(crate) last_reading: Option<(u64, Option<HostNetwork>)>,
}

impl ConnectivityState {
    pub(crate) fn new() -> Self {
        Self {
            source: None,
            registrations: Vec::new(),
            networks: HashMap::new(),
            last_generation: None,
            last_reading: None,
        }
    }
}

holds!(CallbackRegistration { callback, callback_key; wanted, fresh, delivered });

impl ConnectivityState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            source: _,
            registrations,
            networks,
            last_generation: _,
            last_reading: _,
        } = self;
        pass.roots(registrations);
        for network in networks.values() {
            pass.roots(network);
        }
    }
}
