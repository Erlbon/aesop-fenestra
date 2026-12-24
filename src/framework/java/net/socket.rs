use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{InputStreamState, PendingOp, SocketOptions};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

use super::errors::{
    self, CONNECT_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, SOCKET_EXCEPTION, SOCKET_TIMEOUT_EXCEPTION,
};
use super::host_wait::{current_thread_key, drive, Attempt, Driven};
use super::inet::{
    new_inet_address, new_socket_address, resolve_host, socket_address_parts, unknown_host,
    Resolved,
};
use super::socket_io::{SOCKET_INPUT_STREAM, SOCKET_OUTPUT_STREAM};

const SOCKET: &str = "Ljava/net/Socket;";
const NO_TIMEOUT: Duration = Duration::from_secs(24 * 60 * 60);

// cite: libcore Socket.java#Socket, connect, getInputStream, getOutputStream, close, isClosed, isConnected, isBound, shutdownInput, shutdownOutput, isInputShutdown, isOutputShutdown, setSoTimeout, getSoTimeout, setTcpNoDelay, getTcpNoDelay, getInetAddress, getPort, getLocalPort, getLocalAddress, getRemoteSocketAddress, getLocalSocketAddress
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: SOCKET,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/io/Closeable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: socket_init,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/String;I)V",
            handler: socket_init_host_port,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/net/InetAddress;I)V",
            handler: socket_init_address_port,
        },
        MethodSpec {
            name: "connect",
            proto: "(Ljava/net/SocketAddress;)V",
            handler: socket_connect,
        },
        MethodSpec {
            name: "connect",
            proto: "(Ljava/net/SocketAddress;I)V",
            handler: socket_connect_timeout,
        },
        MethodSpec {
            name: "setSoTimeout",
            proto: "(I)V",
            handler: socket_set_so_timeout,
        },
        MethodSpec {
            name: "getSoTimeout",
            proto: "()I",
            handler: socket_get_so_timeout,
        },
        MethodSpec {
            name: "setTcpNoDelay",
            proto: "(Z)V",
            handler: socket_set_tcp_no_delay,
        },
        MethodSpec {
            name: "getTcpNoDelay",
            proto: "()Z",
            handler: socket_get_tcp_no_delay,
        },
        MethodSpec {
            name: "getInputStream",
            proto: "()Ljava/io/InputStream;",
            handler: socket_get_input_stream,
        },
        MethodSpec {
            name: "getOutputStream",
            proto: "()Ljava/io/OutputStream;",
            handler: socket_get_output_stream,
        },
        MethodSpec {
            name: "shutdownInput",
            proto: "()V",
            handler: socket_shutdown_input,
        },
        MethodSpec {
            name: "shutdownOutput",
            proto: "()V",
            handler: socket_shutdown_output,
        },
        MethodSpec {
            name: "close",
            proto: "()V",
            handler: socket_close,
        },
        MethodSpec {
            name: "isClosed",
            proto: "()Z",
            handler: socket_is_closed,
        },
        MethodSpec {
            name: "isConnected",
            proto: "()Z",
            handler: socket_is_connected,
        },
        MethodSpec {
            name: "isBound",
            proto: "()Z",
            handler: socket_is_connected,
        },
        MethodSpec {
            name: "isInputShutdown",
            proto: "()Z",
            handler: socket_is_input_shutdown,
        },
        MethodSpec {
            name: "isOutputShutdown",
            proto: "()Z",
            handler: socket_is_output_shutdown,
        },
        MethodSpec {
            name: "getInetAddress",
            proto: "()Ljava/net/InetAddress;",
            handler: socket_get_inet_address,
        },
        MethodSpec {
            name: "getPort",
            proto: "()I",
            handler: socket_get_port,
        },
        MethodSpec {
            name: "getLocalPort",
            proto: "()I",
            handler: socket_get_local_port,
        },
        MethodSpec {
            name: "getLocalAddress",
            proto: "()Ljava/net/InetAddress;",
            handler: socket_get_local_address,
        },
        MethodSpec {
            name: "getRemoteSocketAddress",
            proto: "()Ljava/net/SocketAddress;",
            handler: socket_get_remote_socket_address,
        },
        MethodSpec {
            name: "getLocalSocketAddress",
            proto: "()Ljava/net/SocketAddress;",
            handler: socket_get_local_socket_address,
        },
    ],
}];

fn boolean(value: bool) -> Option<DexExecutionResult> {
    Some(DexExecutionResult::Int(i32::from(value)))
}

pub(crate) fn new_socket(call: &FrameworkCall<'_>) -> DexValue {
    let socket = call.alloc_object(SOCKET);
    register_unconnected(call, &socket);
    socket
}

fn register_unconnected(call: &FrameworkCall<'_>, socket: &DexValue) {
    let key = call.value_identity_key(socket);
    call.io_net_mut()
        .socket_options
        .entry(key)
        .or_insert_with(SocketOptions::default);
}

pub(crate) fn register_accepted(call: &FrameworkCall<'_>, socket: &DexValue, stream: TcpStream) {
    let key = call.value_identity_key(socket);
    let _ = stream.set_nonblocking(true);
    let options = SocketOptions {
        connected: true,
        remote: stream.peer_addr().ok(),
        local: stream.local_addr().ok(),
        ..SocketOptions::default()
    };
    let mut io_net = call.io_net_mut();
    io_net
        .sockets
        .insert(key.clone(), Arc::new(Mutex::new(stream)));
    io_net.socket_options.insert(key, options);
}

fn socket_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    register_unconnected(call, receiver);
    Ok(Some(DexExecutionResult::Void))
}

fn socket_init_host_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::String(host)), Some(DexValue::Int(port))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    register_unconnected(call, receiver);
    connect_host_port(call, receiver, host, *port)
}

fn socket_init_address_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(address), Some(DexValue::Int(port))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    register_unconnected(call, receiver);
    let Some(ip) = super::inet::inet_address_ip(call, address) else {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "address == null",
        )));
    };
    let Ok(port) = u16::try_from(*port) else {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            &format!("port out of range:{port}"),
        )));
    };
    connect_endpoint(call, receiver, SocketAddr::new(ip, port), 0)
}

pub(crate) fn connect_host_port(
    call: &FrameworkCall<'_>,
    socket: &DexValue,
    host: &str,
    port: i32,
) -> Result<Option<DexExecutionResult>> {
    let Ok(port) = u16::try_from(port) else {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            &format!("port out of range:{port}"),
        )));
    };
    match resolve_host(call, host)? {
        Resolved::Addresses(addresses) => {
            connect_endpoint(call, socket, SocketAddr::new(addresses[0], port), 0)
        }
        Resolved::Exit(exit) => Ok(Some(exit)),
    }
}

fn socket_connect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    connect_to_socket_address(call, 0)
}

fn socket_connect_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(timeout)) = call.arg(2) else {
        return Ok(None);
    };
    if *timeout < 0 {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "timeout < 0",
        )));
    }
    connect_to_socket_address(call, *timeout)
}

fn connect_to_socket_address(
    call: &mut FrameworkCall<'_>,
    timeout_millis: i32,
) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(remote)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if matches!(remote, DexValue::Null) {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "remoteAddr == null",
        )));
    }
    let Some(parts) = socket_address_parts(call, remote) else {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "Remote address not an InetSocketAddress",
        )));
    };
    let Some(ip) = parts.ip else {
        let host = parts.host_name.unwrap_or_default();
        return Ok(Some(unknown_host(call, &host)));
    };
    connect_endpoint(
        call,
        receiver,
        SocketAddr::new(ip, parts.port),
        timeout_millis,
    )
}

fn connect_error_exit(
    call: &FrameworkCall<'_>,
    endpoint: SocketAddr,
    timeout_millis: i32,
    error: &std::io::Error,
) -> DexExecutionResult {
    let text = format!(
        "failed to connect to /{} (port {}) after {}ms: {}",
        endpoint.ip(),
        endpoint.port(),
        timeout_millis,
        error
    );
    let class = match error.kind() {
        std::io::ErrorKind::TimedOut => SOCKET_TIMEOUT_EXCEPTION,
        std::io::ErrorKind::HostUnreachable | std::io::ErrorKind::NetworkUnreachable => {
            "Ljava/net/NoRouteToHostException;"
        }
        _ => CONNECT_EXCEPTION,
    };
    errors::throw(call, class, &text)
}

// cite: libcore Socket.java#connect
// cite: libcore IoBridge.java#connect
fn connect_endpoint(
    call: &FrameworkCall<'_>,
    socket: &DexValue,
    endpoint: SocketAddr,
    timeout_millis: i32,
) -> Result<Option<DexExecutionResult>> {
    let socket_key = call.value_identity_key(socket);
    let (closed, connected) = call
        .io_net()
        .socket_options
        .get(&socket_key)
        .map_or((true, false), |options| (options.closed, options.connected));
    if closed {
        return Ok(Some(errors::throw(
            call,
            SOCKET_EXCEPTION,
            "Socket is closed",
        )));
    }
    if connected {
        return Ok(Some(errors::throw(
            call,
            SOCKET_EXCEPTION,
            "Already connected",
        )));
    }
    let pending_key = format!("connect:{socket_key}:{}", current_thread_key(call));
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        if io_net.socket_is_closed(&socket_key) {
            io_net.pending_ops.remove(&pending_key);
            return Ok(Attempt::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionAborted,
                "Socket closed",
            ))));
        }
        let Some(PendingOp::Connect { outcome, deadline }) = io_net.pending_ops.get(&pending_key)
        else {
            let (sender, receiver) = mpsc::channel();
            let limit = (timeout_millis > 0).then(|| Duration::from_millis(timeout_millis as u64));
            std::thread::spawn(move || {
                let result = match limit {
                    Some(limit) => TcpStream::connect_timeout(&endpoint, limit),
                    None => TcpStream::connect(endpoint),
                };
                let _ = sender.send(result);
            });
            let deadline = Instant::now() + limit.unwrap_or(NO_TIMEOUT);
            io_net.pending_ops.insert(
                pending_key.clone(),
                PendingOp::Connect {
                    outcome: receiver,
                    deadline,
                },
            );
            return Ok(Attempt::WouldBlock);
        };
        let expired = Instant::now() >= *deadline;
        match outcome.recv_timeout(Duration::ZERO) {
            Ok(result) => {
                io_net.pending_ops.remove(&pending_key);
                Ok(Attempt::Ready(result))
            }
            Err(mpsc::RecvTimeoutError::Timeout) if !expired => Ok(Attempt::WouldBlock),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                io_net.pending_ops.remove(&pending_key);
                Ok(Attempt::Ready(Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "connect timed out",
                ))))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                io_net.pending_ops.remove(&pending_key);
                Ok(Attempt::Ready(Err(std::io::Error::other(
                    "connect thread ended",
                ))))
            }
        }
    })?;
    Ok(Some(match driven {
        Driven::Parked(parked) => parked,
        Driven::Ready(Err(error)) => connect_error_exit(call, endpoint, timeout_millis, &error),
        Driven::Ready(Ok(stream)) => {
            let mut io_net = call.io_net_mut();
            let _ = stream.set_nonblocking(true);
            let wants_no_delay = io_net
                .socket_options
                .get(&socket_key)
                .is_some_and(|options| options.tcp_no_delay);
            let _ = stream.set_nodelay(wants_no_delay);
            if let Some(options) = io_net.socket_options.get_mut(&socket_key) {
                options.connected = true;
                options.remote = Some(endpoint);
                options.local = stream.local_addr().ok();
            }
            io_net
                .sockets
                .insert(socket_key, Arc::new(Mutex::new(stream)));
            DexExecutionResult::Void
        }
    }))
}

fn socket_set_so_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(timeout))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if *timeout < 0 {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "timeout < 0",
        )));
    }
    let key = call.value_identity_key(receiver);
    if let Some(options) = call.io_net_mut().socket_options.get_mut(&key) {
        options.so_timeout_millis = *timeout;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn socket_get_so_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    Ok(call
        .io_net()
        .socket_options
        .get(&key)
        .map(|options| DexExecutionResult::Int(options.so_timeout_millis)))
}

fn socket_set_tcp_no_delay(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(enabled))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut io_net = call.io_net_mut();
    if let Some(options) = io_net.socket_options.get_mut(&key) {
        options.tcp_no_delay = *enabled != 0;
    }
    if let Some(stream) = io_net.sockets.get(&key) {
        if let Ok(guard) = stream.lock() {
            let _ = guard.set_nodelay(*enabled != 0);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn socket_get_tcp_no_delay(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    Ok(call
        .io_net()
        .socket_options
        .get(&key)
        .and_then(|options| boolean(options.tcp_no_delay)))
}

fn stream_precondition(
    call: &FrameworkCall<'_>,
    socket_key: &str,
) -> std::result::Result<(), DexExecutionResult> {
    let io_net = call.io_net();
    let Some(options) = io_net.socket_options.get(socket_key) else {
        return Err(errors::throw(call, SOCKET_EXCEPTION, "Socket is closed"));
    };
    if options.closed {
        return Err(errors::throw(call, SOCKET_EXCEPTION, "Socket is closed"));
    }
    if !options.connected {
        return Err(errors::throw(
            call,
            SOCKET_EXCEPTION,
            "Socket is not connected",
        ));
    }
    Ok(())
}

fn socket_get_input_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let socket_key = call.value_identity_key(receiver);
    if let Err(exception) = stream_precondition(call, &socket_key) {
        return Ok(Some(exception));
    }
    let existing = call
        .io_net()
        .socket_options
        .get(&socket_key)
        .and_then(|options| options.input_stream_ref.clone());
    let reference = match existing {
        Some(reference) => reference,
        None => {
            let id = call.vm().alloc_object_id();
            let reference = format!("{SOCKET_INPUT_STREAM}:socket/{id}");
            let stream_key =
                call.value_identity_key(&DexValue::Reference(Rc::from(reference.as_str())));
            let mut io_net = call.io_net_mut();
            io_net
                .input_stream_values
                .insert(stream_key.clone(), InputStreamState::from_bytes(Vec::new()));
            io_net
                .socket_input_streams
                .insert(stream_key, socket_key.clone());
            if let Some(options) = io_net.socket_options.get_mut(&socket_key) {
                options.input_stream_ref = Some(reference.clone());
            }
            reference
        }
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(reference),
    ))))
}

fn socket_get_output_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let socket_key = call.value_identity_key(receiver);
    if let Err(exception) = stream_precondition(call, &socket_key) {
        return Ok(Some(exception));
    }
    let existing = call
        .io_net()
        .socket_options
        .get(&socket_key)
        .and_then(|options| options.output_stream_ref.clone());
    let reference = match existing {
        Some(reference) => reference,
        None => {
            let id = call.vm().alloc_object_id();
            let reference = format!("{SOCKET_OUTPUT_STREAM}:socket/{id}");
            let stream_key =
                call.value_identity_key(&DexValue::Reference(Rc::from(reference.as_str())));
            let mut io_net = call.io_net_mut();
            io_net
                .socket_output_streams
                .insert(stream_key, socket_key.clone());
            if let Some(options) = io_net.socket_options.get_mut(&socket_key) {
                options.output_stream_ref = Some(reference.clone());
            }
            reference
        }
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(reference),
    ))))
}

fn socket_shutdown_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    shutdown(call, Shutdown::Read)
}

fn socket_shutdown_output(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    shutdown(call, Shutdown::Write)
}

fn shutdown(call: &mut FrameworkCall<'_>, how: Shutdown) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let socket_key = call.value_identity_key(receiver);
    if let Err(exception) = stream_precondition(call, &socket_key) {
        return Ok(Some(exception));
    }
    let mut io_net = call.io_net_mut();
    if let Some(options) = io_net.socket_options.get_mut(&socket_key) {
        match how {
            Shutdown::Read => options.input_shutdown = true,
            _ => options.output_shutdown = true,
        }
    }
    if let Some(stream) = io_net.sockets.get(&socket_key) {
        if let Ok(guard) = stream.lock() {
            let _ = guard.shutdown(how);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn socket_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.io_net_mut().close_socket(&key);
    Ok(Some(DexExecutionResult::Void))
}

fn option_flag(
    call: &FrameworkCall<'_>,
    pick: impl Fn(&SocketOptions) -> bool,
) -> Option<DexExecutionResult> {
    let receiver = call.arg(0)?;
    let key = call.value_identity_key(receiver);
    call.io_net()
        .socket_options
        .get(&key)
        .and_then(|o| boolean(pick(o)))
}

fn socket_is_closed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(option_flag(call, |options| options.closed))
}

fn socket_is_connected(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(option_flag(call, |options| options.connected))
}

fn socket_is_input_shutdown(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(option_flag(call, |options| options.input_shutdown))
}

fn socket_is_output_shutdown(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(option_flag(call, |options| options.output_shutdown))
}

fn endpoint(call: &FrameworkCall<'_>, local: bool) -> Option<Option<SocketAddr>> {
    let receiver = call.arg(0)?;
    let key = call.value_identity_key(receiver);
    let io_net = call.io_net();
    let options = io_net.socket_options.get(&key)?;
    Some(if local { options.local } else { options.remote })
}

fn address_result(call: &FrameworkCall<'_>, address: Option<IpAddr>) -> DexExecutionResult {
    DexExecutionResult::Value(match address {
        Some(ip) => new_inet_address(call, ip, None),
        None => DexValue::Null,
    })
}

fn socket_get_inet_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(endpoint(call, false).map(|remote| address_result(call, remote.map(|a| a.ip()))))
}

fn socket_get_local_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(endpoint(call, true).map(|local| address_result(call, local.map(|a| a.ip()))))
}

fn socket_get_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(endpoint(call, false).map(|remote| {
        DexExecutionResult::Int(remote.map_or(0, |address| i32::from(address.port())))
    }))
}

fn socket_get_local_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(endpoint(call, true).map(|local| {
        DexExecutionResult::Int(local.map_or(-1, |address| i32::from(address.port())))
    }))
}

fn socket_address_result(
    call: &FrameworkCall<'_>,
    address: Option<SocketAddr>,
) -> DexExecutionResult {
    DexExecutionResult::Value(match address {
        Some(address) => new_socket_address(call, address.ip(), address.port()),
        None => DexValue::Null,
    })
}

fn socket_get_remote_socket_address(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(endpoint(call, false).map(|remote| socket_address_result(call, remote)))
}

fn socket_get_local_socket_address(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(endpoint(call, true).map(|local| socket_address_result(call, local)))
}
