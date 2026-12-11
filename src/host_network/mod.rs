#[cfg(windows)]
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectivityLevel {
    Unknown,
    None,
    LocalAccess,
    InternetAccess,
    ConstrainedInternetAccess,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CostHint {
    Unknown,
    Unrestricted,
    Fixed,
    Variable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkKind {
    Ethernet,
    Wifi,
    Cellular,
    Unclassified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HostNetwork {
    pub(crate) interface_index: u32,
    pub(crate) link: LinkKind,
    pub(crate) level: ConnectivityLevel,
    pub(crate) cost: CostHint,
    pub(crate) roaming: bool,
}

pub(crate) trait HostNetworkSource {
    fn default_network(&self) -> Result<Option<HostNetwork>, String>;
    fn change_generation(&self) -> u64;
}

#[cfg(windows)]
pub(crate) fn system_source() -> Result<Box<dyn HostNetworkSource>, String> {
    let source = windows::WindowsHostNetwork::new()?;
    Ok(Box::new(source))
}

#[cfg(not(windows))]
pub(crate) fn system_source() -> Result<Box<dyn HostNetworkSource>, String> {
    Err("no host network source exists for this platform".to_owned())
}
