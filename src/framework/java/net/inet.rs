use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::PendingOp;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

use super::errors::{self, ILLEGAL_ARGUMENT_EXCEPTION, UNKNOWN_HOST_EXCEPTION};
use super::host_wait::{current_thread_key, drive, Attempt, Driven};

const INET_ADDRESS: &str = "Ljava/net/InetAddress;";
const INET_SOCKET_ADDRESS: &str = "Ljava/net/InetSocketAddress;";

// cite: libcore InetAddress.java#getByName, getAllByName, getByAddress, getHostAddress, getHostName, getAddress, isLoopbackAddress, isAnyLocalAddress, equals, hashCode, toString
// cite: libcore SocketAddress.java#SocketAddress
// cite: libcore InetSocketAddress.java#InetSocketAddress, createUnresolved, getPort, getAddress, getHostName, getHostString, isUnresolved, equals, hashCode, toString
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: INET_ADDRESS,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getByName",
                proto: "(Ljava/lang/String;)Ljava/net/InetAddress;",
                handler: inet_address_get_by_name,
            },
            MethodSpec {
                name: "getAllByName",
                proto: "(Ljava/lang/String;)[Ljava/net/InetAddress;",
                handler: inet_address_get_all_by_name,
            },
            MethodSpec {
                name: "getByAddress",
                proto: "([B)Ljava/net/InetAddress;",
                handler: inet_address_get_by_address,
            },
            MethodSpec {
                name: "getByAddress",
                proto: "(Ljava/lang/String;[B)Ljava/net/InetAddress;",
                handler: inet_address_get_by_address_named,
            },
            MethodSpec {
                name: "getLoopbackAddress",
                proto: "()Ljava/net/InetAddress;",
                handler: inet_address_get_loopback_address,
            },
            MethodSpec {
                name: "getHostAddress",
                proto: "()Ljava/lang/String;",
                handler: inet_address_get_host_address,
            },
            MethodSpec {
                name: "getHostName",
                proto: "()Ljava/lang/String;",
                handler: inet_address_get_host_name,
            },
            MethodSpec {
                name: "getAddress",
                proto: "()[B",
                handler: inet_address_get_address,
            },
            MethodSpec {
                name: "isLoopbackAddress",
                proto: "()Z",
                handler: inet_address_is_loopback,
            },
            MethodSpec {
                name: "isAnyLocalAddress",
                proto: "()Z",
                handler: inet_address_is_any_local,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: inet_address_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: inet_address_hash_code,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: inet_address_to_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/SocketAddress;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: INET_SOCKET_ADDRESS,
        superclass: Some("Ljava/net/SocketAddress;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: socket_address_init_wildcard,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/net/InetAddress;I)V",
                handler: socket_address_init_address,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;I)V",
                handler: socket_address_init_host,
            },
            MethodSpec {
                name: "createUnresolved",
                proto: "(Ljava/lang/String;I)Ljava/net/InetSocketAddress;",
                handler: socket_address_create_unresolved,
            },
            MethodSpec {
                name: "getPort",
                proto: "()I",
                handler: socket_address_get_port,
            },
            MethodSpec {
                name: "getAddress",
                proto: "()Ljava/net/InetAddress;",
                handler: socket_address_get_address,
            },
            MethodSpec {
                name: "getHostName",
                proto: "()Ljava/lang/String;",
                handler: socket_address_get_host_name,
            },
            MethodSpec {
                name: "getHostString",
                proto: "()Ljava/lang/String;",
                handler: socket_address_get_host_string,
            },
            MethodSpec {
                name: "isUnresolved",
                proto: "()Z",
                handler: socket_address_is_unresolved,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: socket_address_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: socket_address_hash_code,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: socket_address_to_string,
            },
        ],
    },
];

fn host_address_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: INET_ADDRESS.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "hostAddress".to_owned(),
    }
}

fn host_name_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: INET_ADDRESS.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "hostName".to_owned(),
    }
}

fn socket_address_host_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: INET_SOCKET_ADDRESS.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "hostname".to_owned(),
    }
}

fn socket_address_addr_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: INET_SOCKET_ADDRESS.to_owned(),
        type_descriptor: INET_ADDRESS.to_owned(),
        name: "addr".to_owned(),
    }
}

fn socket_address_port_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: INET_SOCKET_ADDRESS.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "port".to_owned(),
    }
}

pub(crate) fn new_inet_address(
    call: &FrameworkCall<'_>,
    ip: IpAddr,
    host_name: Option<&str>,
) -> DexValue {
    let address = call.alloc_object(INET_ADDRESS);
    call.write_field(
        &address,
        &host_address_field(),
        DexValue::String(Rc::from(ip.to_string())),
    );
    let name = host_name.map_or(DexValue::Null, |name| DexValue::String(Rc::from(name)));
    call.write_field(&address, &host_name_field(), name);
    address
}

pub(crate) fn new_socket_address(call: &FrameworkCall<'_>, ip: IpAddr, port: u16) -> DexValue {
    let created = call.alloc_object(INET_SOCKET_ADDRESS);
    let address = new_inet_address(call, ip, None);
    store_socket_address(call, &created, None, address, i32::from(port));
    created
}

pub(crate) fn inet_address_ip(call: &FrameworkCall<'_>, address: &DexValue) -> Option<IpAddr> {
    match call.read_field(address, &host_address_field())? {
        DexValue::String(text) => text.parse().ok(),
        _ => None,
    }
}

pub(crate) struct SocketAddressParts {
    pub(crate) host_name: Option<String>,
    pub(crate) ip: Option<IpAddr>,
    pub(crate) port: u16,
}

pub(crate) fn socket_address_parts(
    call: &FrameworkCall<'_>,
    socket_address: &DexValue,
) -> Option<SocketAddressParts> {
    if call.value_class_descriptor(socket_address)? != INET_SOCKET_ADDRESS {
        return None;
    }
    let host_name = match call.read_field(socket_address, &socket_address_host_field()) {
        Some(DexValue::String(name)) => Some(name.to_string()),
        _ => None,
    };
    let ip = match call.read_field(socket_address, &socket_address_addr_field()) {
        Some(address) if call.value_is_object_like(&address) => inet_address_ip(call, &address),
        _ => None,
    };
    let port = match call.read_field(socket_address, &socket_address_port_field()) {
        Some(DexValue::Int(port)) => u16::try_from(port).ok()?,
        _ => return None,
    };
    Some(SocketAddressParts {
        host_name,
        ip,
        port,
    })
}

pub(crate) enum Resolved {
    Addresses(Vec<IpAddr>),
    Exit(DexExecutionResult),
}

// cite: libcore InetAddress.java#getAllByName, getAllByNameImpl, parseNumericAddress
pub(crate) fn resolve_host(call: &FrameworkCall<'_>, host: &str) -> Result<Resolved> {
    let literal = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(host);
    if literal.is_empty() || literal.eq_ignore_ascii_case("localhost") {
        return Ok(Resolved::Addresses(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]));
    }
    if let Ok(ip) = literal.parse::<IpAddr>() {
        return Ok(Resolved::Addresses(vec![ip]));
    }
    let key = format!("resolve:{host}:{}", current_thread_key(call));
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let Some(PendingOp::Resolve { outcome }) = io_net.pending_ops.get(&key) else {
            let (sender, receiver) = mpsc::channel();
            let name = host.to_owned();
            std::thread::spawn(move || {
                let result = (name.as_str(), 0u16)
                    .to_socket_addrs()
                    .map(|found| found.map(|address| address.ip()).collect::<Vec<_>>());
                let _ = sender.send(result);
            });
            io_net
                .pending_ops
                .insert(key.clone(), PendingOp::Resolve { outcome: receiver });
            return Ok(Attempt::WouldBlock);
        };
        match outcome.recv_timeout(Duration::ZERO) {
            Ok(result) => {
                io_net.pending_ops.remove(&key);
                Ok(Attempt::Ready(result.map_err(|error| error.to_string())))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(Attempt::WouldBlock),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                io_net.pending_ops.remove(&key);
                Ok(Attempt::Ready(Err("resolver thread ended".to_owned())))
            }
        }
    })?;
    Ok(match driven {
        Driven::Parked(parked) => Resolved::Exit(parked),
        Driven::Ready(Ok(found)) if !found.is_empty() => {
            let mut unique: Vec<IpAddr> = Vec::with_capacity(found.len());
            for ip in found {
                if !unique.contains(&ip) {
                    unique.push(ip);
                }
            }
            Resolved::Addresses(unique)
        }
        Driven::Ready(_) => Resolved::Exit(unknown_host(call, host)),
    })
}

pub(crate) fn unknown_host(call: &FrameworkCall<'_>, host: &str) -> DexExecutionResult {
    errors::throw(
        call,
        UNKNOWN_HOST_EXCEPTION,
        &format!("Unable to resolve host \"{host}\": No address associated with hostname"),
    )
}

fn host_argument(call: &FrameworkCall<'_>) -> Option<Option<String>> {
    match call.arg(0) {
        Some(DexValue::String(host)) => Some(Some(host.to_string())),
        Some(DexValue::Null) => Some(None),
        _ => None,
    }
}

fn inet_address_get_all_by_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(host) = host_argument(call) else {
        return Ok(None);
    };
    let name = host.unwrap_or_default();
    let addresses = match resolve_host(call, &name)? {
        Resolved::Addresses(addresses) => addresses,
        Resolved::Exit(exit) => return Ok(Some(exit)),
    };
    let label = (!name.is_empty()).then_some(name.as_str());
    let values = addresses
        .into_iter()
        .map(|ip| new_inet_address(call, ip, label))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[Ljava/net/InetAddress;", values),
    )))
}

fn inet_address_get_by_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(host) = host_argument(call) else {
        return Ok(None);
    };
    let name = host.unwrap_or_default();
    let addresses = match resolve_host(call, &name)? {
        Resolved::Addresses(addresses) => addresses,
        Resolved::Exit(exit) => return Ok(Some(exit)),
    };
    let label = (!name.is_empty()).then_some(name.as_str());
    Ok(Some(DexExecutionResult::Value(new_inet_address(
        call,
        addresses[0],
        label,
    ))))
}

fn bytes_to_ip(call: &FrameworkCall<'_>, array: &DexValue) -> Option<IpAddr> {
    let length = call.vm().array_len(array)?;
    let mut bytes = Vec::with_capacity(length);
    for index in 0..length {
        match call.vm().array_get(array, index)? {
            DexValue::Int(value) => bytes.push(value as u8),
            _ => return None,
        }
    }
    match bytes.len() {
        4 => Some(IpAddr::V4(Ipv4Addr::new(
            bytes[0], bytes[1], bytes[2], bytes[3],
        ))),
        16 => {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&bytes);
            Some(IpAddr::V6(Ipv6Addr::from(octets)))
        }
        _ => None,
    }
}

fn inet_address_get_by_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(match bytes_to_ip(call, array) {
        Some(ip) => DexExecutionResult::Value(new_inet_address(call, ip, None)),
        None => errors::throw(call, UNKNOWN_HOST_EXCEPTION, "addr is of illegal length"),
    }))
}

fn inet_address_get_by_address_named(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(name), Some(array)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let name = match name {
        DexValue::String(name) => Some(name.to_string()),
        DexValue::Null => None,
        _ => return Ok(None),
    };
    Ok(Some(match bytes_to_ip(call, array) {
        Some(ip) => DexExecutionResult::Value(new_inet_address(call, ip, name.as_deref())),
        None => errors::throw(call, UNKNOWN_HOST_EXCEPTION, "addr is of illegal length"),
    }))
}

fn inet_address_get_loopback_address(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(new_inet_address(
        call,
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        Some("localhost"),
    ))))
}

fn inet_address_get_host_address(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(match call.read_field(receiver, &host_address_field()) {
        Some(DexValue::String(text)) => Some(DexExecutionResult::Value(DexValue::String(text))),
        _ => None,
    })
}

fn inet_address_get_host_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(match call.read_field(receiver, &host_name_field()) {
        Some(DexValue::String(name)) => Some(DexExecutionResult::Value(DexValue::String(name))),
        _ => None,
    })
}

fn inet_address_get_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(ip) = inet_address_ip(call, receiver) else {
        return Ok(None);
    };
    let octets: Vec<u8> = match ip {
        IpAddr::V4(v4) => v4.octets().to_vec(),
        IpAddr::V6(v6) => v6.octets().to_vec(),
    };
    let values = octets
        .into_iter()
        .map(|byte| DexValue::Int(i32::from(byte as i8)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[B", values),
    )))
}

fn boolean(value: bool) -> Option<DexExecutionResult> {
    Some(DexExecutionResult::Int(i32::from(value)))
}

fn inet_address_is_loopback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(inet_address_ip(call, receiver).and_then(|ip| boolean(ip.is_loopback())))
}

fn inet_address_is_any_local(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(inet_address_ip(call, receiver).and_then(|ip| boolean(ip.is_unspecified())))
}

fn inet_address_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(other)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if call.value_class_descriptor(other) != Some(INET_ADDRESS) {
        return Ok(boolean(false));
    }
    let (Some(left), Some(right)) = (
        inet_address_ip(call, receiver),
        inet_address_ip(call, other),
    ) else {
        return Ok(None);
    };
    Ok(boolean(left == right))
}

fn ip_hash(ip: IpAddr) -> i32 {
    match ip {
        IpAddr::V4(v4) => i32::from_be_bytes(v4.octets()),
        IpAddr::V6(v6) => v6.octets().iter().fold(1i32, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(i32::from(*byte as i8))
        }),
    }
}

fn inet_address_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(inet_address_ip(call, receiver).map(|ip| DexExecutionResult::Int(ip_hash(ip))))
}

fn inet_address_text(call: &FrameworkCall<'_>, address: &DexValue) -> Option<String> {
    let ip = inet_address_ip(call, address)?;
    let name = match call.read_field(address, &host_name_field()) {
        Some(DexValue::String(name)) => name.to_string(),
        _ => String::new(),
    };
    Some(format!("{name}/{ip}"))
}

fn inet_address_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(inet_address_text(call, receiver)
        .map(|text| DexExecutionResult::Value(DexValue::String(Rc::from(text)))))
}

fn checked_port(
    call: &FrameworkCall<'_>,
    index: usize,
) -> std::result::Result<i32, DexExecutionResult> {
    match call.arg(index) {
        Some(DexValue::Int(port)) if (0..=65535).contains(port) => Ok(*port),
        Some(DexValue::Int(port)) => Err(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            &format!("port out of range:{port}"),
        )),
        _ => Err(errors::throw(call, ILLEGAL_ARGUMENT_EXCEPTION, "port")),
    }
}

fn store_socket_address(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    host_name: Option<&str>,
    address: DexValue,
    port: i32,
) {
    let name = host_name.map_or(DexValue::Null, |name| DexValue::String(Rc::from(name)));
    call.write_field(receiver, &socket_address_host_field(), name);
    call.write_field(receiver, &socket_address_addr_field(), address);
    call.write_field(receiver, &socket_address_port_field(), DexValue::Int(port));
}

fn socket_address_init_wildcard(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let port = match checked_port(call, 1) {
        Ok(port) => port,
        Err(exception) => return Ok(Some(exception)),
    };
    let wildcard = new_inet_address(call, IpAddr::V4(Ipv4Addr::UNSPECIFIED), None);
    store_socket_address(call, receiver, None, wildcard, port);
    Ok(Some(DexExecutionResult::Void))
}

fn socket_address_init_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(address)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let port = match checked_port(call, 2) {
        Ok(port) => port,
        Err(exception) => return Ok(Some(exception)),
    };
    let address = if call.value_is_object_like(address) {
        address.clone()
    } else {
        new_inet_address(call, IpAddr::V4(Ipv4Addr::UNSPECIFIED), None)
    };
    store_socket_address(call, receiver, None, address, port);
    Ok(Some(DexExecutionResult::Void))
}

fn socket_address_init_host(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::String(host))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let port = match checked_port(call, 2) {
        Ok(port) => port,
        Err(exception) => return Ok(Some(exception)),
    };
    match resolve_host(call, host)? {
        Resolved::Addresses(addresses) => {
            let address = new_inet_address(call, addresses[0], Some(host));
            store_socket_address(call, receiver, None, address, port);
        }
        Resolved::Exit(exit @ DexExecutionResult::Parked(_)) => return Ok(Some(exit)),
        Resolved::Exit(_) => store_socket_address(call, receiver, Some(host), DexValue::Null, port),
    }
    Ok(Some(DexExecutionResult::Void))
}

fn socket_address_create_unresolved(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(host)) = call.arg(0) else {
        return Ok(None);
    };
    let port = match checked_port(call, 1) {
        Ok(port) => port,
        Err(exception) => return Ok(Some(exception)),
    };
    let created = call.alloc_object(INET_SOCKET_ADDRESS);
    store_socket_address(call, &created, Some(host), DexValue::Null, port);
    Ok(Some(DexExecutionResult::Value(created)))
}

fn socket_address_get_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(
        match call.read_field(receiver, &socket_address_port_field()) {
            Some(DexValue::Int(port)) => Some(DexExecutionResult::Int(port)),
            _ => None,
        },
    )
}

fn socket_address_get_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &socket_address_addr_field())
        .map(DexExecutionResult::Value))
}

fn socket_address_get_host_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if let Some(DexValue::String(name)) = call.read_field(receiver, &socket_address_host_field()) {
        return Ok(Some(DexExecutionResult::Value(DexValue::String(name))));
    }
    let Some(address) = call.read_field(receiver, &socket_address_addr_field()) else {
        return Ok(None);
    };
    if let Some(DexValue::String(name)) = call.read_field(&address, &host_name_field()) {
        return Ok(Some(DexExecutionResult::Value(DexValue::String(name))));
    }
    Ok(inet_address_ip(call, &address)
        .map(|ip| DexExecutionResult::Value(DexValue::String(Rc::from(ip.to_string())))))
}

fn socket_address_get_host_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    socket_address_get_host_string(call)
}

fn socket_address_is_unresolved(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let address = call.read_field(receiver, &socket_address_addr_field());
    Ok(boolean(
        !matches!(address, Some(value) if call.value_is_object_like(&value)),
    ))
}

fn socket_address_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(other)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let (Some(left), Some(right)) = (
        socket_address_parts(call, receiver),
        socket_address_parts(call, other),
    ) else {
        return Ok(boolean(false));
    };
    let same_endpoint = match (left.ip, right.ip) {
        (Some(left_ip), Some(right_ip)) => left_ip == right_ip,
        (None, None) => left.host_name == right.host_name,
        _ => false,
    };
    Ok(boolean(same_endpoint && left.port == right.port))
}

fn socket_address_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(parts) = socket_address_parts(call, receiver) else {
        return Ok(None);
    };
    let base = match (parts.ip, &parts.host_name) {
        (Some(ip), _) => ip_hash(ip),
        (None, Some(name)) => name.to_lowercase().bytes().fold(0i32, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(i32::from(byte))
        }),
        (None, None) => 0,
    };
    Ok(Some(DexExecutionResult::Int(
        base.wrapping_add(i32::from(parts.port)),
    )))
}

fn socket_address_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(parts) = socket_address_parts(call, receiver) else {
        return Ok(None);
    };
    let text = match call.read_field(receiver, &socket_address_addr_field()) {
        Some(address) if call.value_is_object_like(&address) => {
            let Some(base) = inet_address_text(call, &address) else {
                return Ok(None);
            };
            format!("{base}:{}", parts.port)
        }
        _ => format!(
            "{}/<unresolved>:{}",
            parts.host_name.unwrap_or_default(),
            parts.port
        ),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text,
    )))))
}
