use crate::framework::state::NetworkBits;
use crate::framework::StaticFieldSpec;
use crate::host_network::{ConnectivityLevel, CostHint, HostNetwork, LinkKind};

// cite: frameworks-base NetworkCapabilities.java#NET_CAPABILITY_NOT_METERED, NET_CAPABILITY_INTERNET, NET_CAPABILITY_NOT_RESTRICTED, NET_CAPABILITY_TRUSTED, NET_CAPABILITY_NOT_VPN, NET_CAPABILITY_VALIDATED, NET_CAPABILITY_CAPTIVE_PORTAL, NET_CAPABILITY_NOT_ROAMING, NET_CAPABILITY_FOREGROUND, NET_CAPABILITY_NOT_CONGESTED, NET_CAPABILITY_NOT_SUSPENDED
pub(crate) const NET_CAPABILITY_NOT_METERED: i32 = 11;
pub(crate) const NET_CAPABILITY_INTERNET: i32 = 12;
pub(crate) const NET_CAPABILITY_NOT_RESTRICTED: i32 = 13;
pub(crate) const NET_CAPABILITY_TRUSTED: i32 = 14;
pub(crate) const NET_CAPABILITY_NOT_VPN: i32 = 15;
pub(crate) const NET_CAPABILITY_VALIDATED: i32 = 16;
pub(crate) const NET_CAPABILITY_CAPTIVE_PORTAL: i32 = 17;
pub(crate) const NET_CAPABILITY_NOT_ROAMING: i32 = 18;
pub(crate) const NET_CAPABILITY_FOREGROUND: i32 = 19;
pub(crate) const NET_CAPABILITY_NOT_CONGESTED: i32 = 20;
pub(crate) const NET_CAPABILITY_NOT_SUSPENDED: i32 = 21;

// cite: frameworks-base NetworkCapabilities.java#TRANSPORT_CELLULAR, TRANSPORT_WIFI, TRANSPORT_BLUETOOTH, TRANSPORT_ETHERNET, TRANSPORT_VPN
pub(crate) const TRANSPORT_CELLULAR: i32 = 0;
pub(crate) const TRANSPORT_WIFI: i32 = 1;
pub(crate) const TRANSPORT_BLUETOOTH: i32 = 2;
pub(crate) const TRANSPORT_ETHERNET: i32 = 3;
pub(crate) const TRANSPORT_VPN: i32 = 4;

// cite: frameworks-base NetworkCapabilities.java#DEFAULT_CAPABILITIES
pub(crate) const DEFAULT_REQUEST_CAPABILITIES: [i32; 3] = [
    NET_CAPABILITY_NOT_RESTRICTED,
    NET_CAPABILITY_TRUSTED,
    NET_CAPABILITY_NOT_VPN,
];

// cite: frameworks-base ConnectivityService.java#createDefaultNetworkCapabilitiesForUid, createDefaultInternetRequestForTransport
pub(crate) const DEFAULT_NETWORK_CAPABILITIES: [i32; 3] = [
    NET_CAPABILITY_INTERNET,
    NET_CAPABILITY_NOT_RESTRICTED,
    NET_CAPABILITY_TRUSTED,
];

pub(crate) fn default_network_request() -> NetworkBits {
    NetworkBits {
        capabilities: bits_of(&DEFAULT_NETWORK_CAPABILITIES),
        transports: 0,
    }
}

pub(crate) const CAPABILITY_FIELDS: &[StaticFieldSpec] = &[
    StaticFieldSpec::int("NET_CAPABILITY_NOT_METERED", NET_CAPABILITY_NOT_METERED),
    StaticFieldSpec::int("NET_CAPABILITY_INTERNET", NET_CAPABILITY_INTERNET),
    StaticFieldSpec::int(
        "NET_CAPABILITY_NOT_RESTRICTED",
        NET_CAPABILITY_NOT_RESTRICTED,
    ),
    StaticFieldSpec::int("NET_CAPABILITY_TRUSTED", NET_CAPABILITY_TRUSTED),
    StaticFieldSpec::int("NET_CAPABILITY_NOT_VPN", NET_CAPABILITY_NOT_VPN),
    StaticFieldSpec::int("NET_CAPABILITY_VALIDATED", NET_CAPABILITY_VALIDATED),
    StaticFieldSpec::int(
        "NET_CAPABILITY_CAPTIVE_PORTAL",
        NET_CAPABILITY_CAPTIVE_PORTAL,
    ),
    StaticFieldSpec::int("NET_CAPABILITY_NOT_ROAMING", NET_CAPABILITY_NOT_ROAMING),
    StaticFieldSpec::int("NET_CAPABILITY_FOREGROUND", NET_CAPABILITY_FOREGROUND),
    StaticFieldSpec::int("NET_CAPABILITY_NOT_CONGESTED", NET_CAPABILITY_NOT_CONGESTED),
    StaticFieldSpec::int("NET_CAPABILITY_NOT_SUSPENDED", NET_CAPABILITY_NOT_SUSPENDED),
    StaticFieldSpec::int("TRANSPORT_CELLULAR", TRANSPORT_CELLULAR),
    StaticFieldSpec::int("TRANSPORT_WIFI", TRANSPORT_WIFI),
    StaticFieldSpec::int("TRANSPORT_BLUETOOTH", TRANSPORT_BLUETOOTH),
    StaticFieldSpec::int("TRANSPORT_ETHERNET", TRANSPORT_ETHERNET),
    StaticFieldSpec::int("TRANSPORT_VPN", TRANSPORT_VPN),
];

pub(crate) fn bit(index: i32) -> u64 {
    if (0..64).contains(&index) {
        1u64 << index
    } else {
        0
    }
}

pub(crate) fn bits_of(indices: &[i32]) -> u64 {
    indices.iter().fold(0, |mask, index| mask | bit(*index))
}

pub(crate) fn host_network_bits(network: &HostNetwork) -> NetworkBits {
    let mut capabilities = bit(NET_CAPABILITY_NOT_SUSPENDED);
    let internet = matches!(
        network.level,
        ConnectivityLevel::InternetAccess | ConnectivityLevel::ConstrainedInternetAccess
    );
    if internet {
        capabilities |= bit(NET_CAPABILITY_INTERNET);
    }
    if network.level == ConnectivityLevel::InternetAccess {
        capabilities |= bit(NET_CAPABILITY_VALIDATED);
    }
    if network.cost == CostHint::Unrestricted {
        capabilities |= bit(NET_CAPABILITY_NOT_METERED);
    }
    if !network.roaming {
        capabilities |= bit(NET_CAPABILITY_NOT_ROAMING);
    }
    let transports = match network.link {
        LinkKind::Wifi => bit(TRANSPORT_WIFI),
        LinkKind::Ethernet => bit(TRANSPORT_ETHERNET),
        LinkKind::Cellular => bit(TRANSPORT_CELLULAR),
        LinkKind::Unclassified => 0,
    };
    capabilities |= bit(NET_CAPABILITY_NOT_RESTRICTED) | bit(NET_CAPABILITY_TRUSTED);
    if network.link != LinkKind::Unclassified {
        capabilities |= bit(NET_CAPABILITY_NOT_VPN);
    }
    NetworkBits {
        capabilities,
        transports,
    }
}

// cite: frameworks-base NetworkCapabilities.java#satisfiedByNetworkCapabilities, satisfiedByNetCapabilities, satisfiedByTransportTypes
pub(crate) fn satisfies(wanted: NetworkBits, offered: NetworkBits) -> bool {
    let capabilities_met = wanted.capabilities & !offered.capabilities == 0;
    let transports_met = wanted.transports == 0 || wanted.transports & offered.transports != 0;
    capabilities_met && transports_met
}

pub(crate) fn is_metered(offered: Option<NetworkBits>) -> bool {
    match offered {
        Some(bits) => bits.capabilities & bit(NET_CAPABILITY_NOT_METERED) == 0,
        None => true,
    }
}
