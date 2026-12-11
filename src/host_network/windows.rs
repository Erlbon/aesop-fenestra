use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{
    ERROR_CAN_NOT_COMPLETE, ERROR_HOST_UNREACHABLE, ERROR_NETWORK_UNREACHABLE, ERROR_NOT_FOUND,
    HANDLE, NO_ERROR,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetBestRoute2, GetIfEntry2, GetNetworkConnectivityHintForInterface, NotifyIpInterfaceChange,
    NotifyNetworkConnectivityHintChange, NotifyRouteChange2, IF_TYPE_ETHERNET_CSMACD,
    IF_TYPE_IEEE80211, IF_TYPE_WWANPP, IF_TYPE_WWANPP2, MIB_IF_ROW2, MIB_IPFORWARD_ROW2,
    MIB_IPINTERFACE_ROW,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{
    NetworkConnectivityCostHintFixed, NetworkConnectivityCostHintUnrestricted,
    NetworkConnectivityCostHintVariable, NetworkConnectivityLevelHintConstrainedInternetAccess,
    NetworkConnectivityLevelHintHidden, NetworkConnectivityLevelHintInternetAccess,
    NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintNone, AF_INET, AF_INET6,
    AF_UNSPEC, NL_NETWORK_CONNECTIVITY_HINT, SOCKADDR_INET,
};

use super::{ConnectivityLevel, CostHint, HostNetwork, HostNetworkSource, LinkKind};

static GENERATION: AtomicU64 = AtomicU64::new(0);
static SUBSCRIPTIONS: OnceLock<Result<(), String>> = OnceLock::new();

pub(super) struct WindowsHostNetwork;

impl WindowsHostNetwork {
    pub(super) fn new() -> Result<Self, String> {
        SUBSCRIPTIONS.get_or_init(subscribe).clone()?;
        Ok(Self)
    }
}

impl HostNetworkSource for WindowsHostNetwork {
    fn default_network(&self) -> Result<Option<HostNetwork>, String> {
        let Some(interface_index) = default_route_interface()? else {
            return Ok(None);
        };
        let interface = read_interface(interface_index)?;
        if interface.OperStatus != IfOperStatusUp {
            return Ok(None);
        }
        let hint = read_hint(interface_index)?;
        Ok(Some(HostNetwork {
            interface_index,
            link: link_kind(interface.Type),
            level: connectivity_level(hint.ConnectivityLevel),
            cost: cost_hint(hint.ConnectivityCost),
            roaming: hint.Roaming,
        }))
    }

    fn change_generation(&self) -> u64 {
        GENERATION.load(Ordering::Acquire)
    }
}

fn subscribe() -> Result<(), String> {
    let mut hint_handle: HANDLE = std::ptr::null_mut();
    let mut route_handle: HANDLE = std::ptr::null_mut();
    let mut interface_handle: HANDLE = std::ptr::null_mut();
    let hint_status = unsafe {
        NotifyNetworkConnectivityHintChange(
            Some(hint_changed),
            std::ptr::null(),
            false,
            &mut hint_handle,
        )
    };
    if hint_status != NO_ERROR {
        return Err(format!(
            "NotifyNetworkConnectivityHintChange failed with Windows error {hint_status}"
        ));
    }
    let route_status = unsafe {
        NotifyRouteChange2(
            AF_UNSPEC,
            Some(route_changed),
            std::ptr::null(),
            false,
            &mut route_handle,
        )
    };
    if route_status != NO_ERROR {
        return Err(format!(
            "NotifyRouteChange2 failed with Windows error {route_status}"
        ));
    }
    let interface_status = unsafe {
        NotifyIpInterfaceChange(
            AF_UNSPEC,
            Some(interface_changed),
            std::ptr::null(),
            false,
            &mut interface_handle,
        )
    };
    if interface_status != NO_ERROR {
        return Err(format!(
            "NotifyIpInterfaceChange failed with Windows error {interface_status}"
        ));
    }
    Ok(())
}

unsafe extern "system" fn hint_changed(
    _context: *const c_void,
    _hint: NL_NETWORK_CONNECTIVITY_HINT,
) {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

unsafe extern "system" fn route_changed(
    _context: *const c_void,
    _row: *const MIB_IPFORWARD_ROW2,
    _notification: i32,
) {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

unsafe extern "system" fn interface_changed(
    _context: *const c_void,
    _row: *const MIB_IPINTERFACE_ROW,
    _notification: i32,
) {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

fn documentation_destination(family: u16) -> SOCKADDR_INET {
    let mut destination = SOCKADDR_INET::default();
    if family == AF_INET {
        destination.Ipv4.sin_family = AF_INET;
        destination.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes([192, 0, 2, 1]);
    } else {
        destination.Ipv6.sin6_family = AF_INET6;
        destination.Ipv6.sin6_addr.u.Byte =
            [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    }
    destination
}

fn route_to(family: u16) -> Result<Option<u32>, String> {
    let destination = documentation_destination(family);
    let mut route = MIB_IPFORWARD_ROW2::default();
    let mut source = SOCKADDR_INET::default();
    let status = unsafe {
        GetBestRoute2(
            std::ptr::null(),
            0,
            std::ptr::null(),
            &destination,
            0,
            &mut route,
            &mut source,
        )
    };
    match status {
        NO_ERROR => Ok(Some(route.InterfaceIndex)),
        ERROR_NETWORK_UNREACHABLE
        | ERROR_HOST_UNREACHABLE
        | ERROR_NOT_FOUND
        | ERROR_CAN_NOT_COMPLETE => Ok(None),
        other => Err(format!("GetBestRoute2 failed with Windows error {other}")),
    }
}

fn default_route_interface() -> Result<Option<u32>, String> {
    if let Some(index) = route_to(AF_INET)? {
        return Ok(Some(index));
    }
    route_to(AF_INET6)
}

fn read_interface(interface_index: u32) -> Result<MIB_IF_ROW2, String> {
    let mut row = MIB_IF_ROW2::default();
    row.InterfaceIndex = interface_index;
    let status = unsafe { GetIfEntry2(&mut row) };
    if status != NO_ERROR {
        return Err(format!(
            "GetIfEntry2 for interface {interface_index} failed with Windows error {status}"
        ));
    }
    Ok(row)
}

fn read_hint(interface_index: u32) -> Result<NL_NETWORK_CONNECTIVITY_HINT, String> {
    let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
    let status = unsafe { GetNetworkConnectivityHintForInterface(interface_index, &mut hint) };
    if status != NO_ERROR {
        return Err(format!(
            "GetNetworkConnectivityHintForInterface for interface {interface_index} failed with Windows error {status}"
        ));
    }
    Ok(hint)
}

fn link_kind(interface_type: u32) -> LinkKind {
    match interface_type {
        IF_TYPE_IEEE80211 => LinkKind::Wifi,
        IF_TYPE_ETHERNET_CSMACD => LinkKind::Ethernet,
        IF_TYPE_WWANPP | IF_TYPE_WWANPP2 => LinkKind::Cellular,
        _ => LinkKind::Unclassified,
    }
}

fn connectivity_level(level: i32) -> ConnectivityLevel {
    let known = [
        (NetworkConnectivityLevelHintNone, ConnectivityLevel::None),
        (
            NetworkConnectivityLevelHintLocalAccess,
            ConnectivityLevel::LocalAccess,
        ),
        (
            NetworkConnectivityLevelHintInternetAccess,
            ConnectivityLevel::InternetAccess,
        ),
        (
            NetworkConnectivityLevelHintConstrainedInternetAccess,
            ConnectivityLevel::ConstrainedInternetAccess,
        ),
        (
            NetworkConnectivityLevelHintHidden,
            ConnectivityLevel::Hidden,
        ),
    ];
    known
        .iter()
        .find(|(value, _)| *value == level)
        .map_or(ConnectivityLevel::Unknown, |(_, mapped)| *mapped)
}

fn cost_hint(cost: i32) -> CostHint {
    let known = [
        (
            NetworkConnectivityCostHintUnrestricted,
            CostHint::Unrestricted,
        ),
        (NetworkConnectivityCostHintFixed, CostHint::Fixed),
        (NetworkConnectivityCostHintVariable, CostHint::Variable),
    ];
    known
        .iter()
        .find(|(value, _)| *value == cost)
        .map_or(CostHint::Unknown, |(_, mapped)| *mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads this machine's real routing table and connectivity hints; run by hand"]
    fn real_host_default_network_is_readable() {
        let source = WindowsHostNetwork::new().expect("subscriptions");
        let network = source.default_network().expect("host network state");
        eprintln!("host default network: {network:?}");
    }

    #[test]
    fn interface_type_values_map_to_link_kinds() {
        assert_eq!(link_kind(71), LinkKind::Wifi);
        assert_eq!(link_kind(6), LinkKind::Ethernet);
        assert_eq!(link_kind(243), LinkKind::Cellular);
        assert_eq!(link_kind(244), LinkKind::Cellular);
        assert_eq!(link_kind(53), LinkKind::Unclassified);
    }

    #[test]
    fn connectivity_hint_values_map_to_levels_and_costs() {
        assert_eq!(connectivity_level(0), ConnectivityLevel::Unknown);
        assert_eq!(connectivity_level(1), ConnectivityLevel::None);
        assert_eq!(connectivity_level(2), ConnectivityLevel::LocalAccess);
        assert_eq!(connectivity_level(3), ConnectivityLevel::InternetAccess);
        assert_eq!(
            connectivity_level(4),
            ConnectivityLevel::ConstrainedInternetAccess
        );
        assert_eq!(connectivity_level(5), ConnectivityLevel::Hidden);
        assert_eq!(cost_hint(0), CostHint::Unknown);
        assert_eq!(cost_hint(1), CostHint::Unrestricted);
        assert_eq!(cost_hint(2), CostHint::Fixed);
        assert_eq!(cost_hint(3), CostHint::Variable);
    }
}
