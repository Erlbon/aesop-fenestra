use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::streams::bytes_in_range;
use crate::framework::state::PendingOp;
use crate::framework::{methods, FrameworkCall, HandlerResult, MethodSpec};

use super::errors::{self, CONNECT_EXCEPTION, IO_EXCEPTION, SOCKET_EXCEPTION};
use super::host_wait::{current_thread_key, drive, Attempt, Driven};
use super::inet::{inet_address_ip, new_inet_address};

const UNSUPPORTED: &str = "Ljava/lang/UnsupportedOperationException;";
const FIRST_DESCRIPTOR: i32 = 1000;

const EOF: i32 = -1;
const UNAVAILABLE: i32 = -2;
const INTERRUPTED: i32 = -3;

const POLLIN: i16 = 1;
const POLLOUT: i16 = 4;
const POLLERR: i16 = 8;
const POLLHUP: i16 = 16;
const POLLNVAL: i16 = 32;

const LEVEL_SOCKET: i32 = 1;
const LEVEL_TCP: i32 = 6;
const SO_REUSEADDR: i32 = 2;
const SO_SNDBUF: i32 = 7;
const SO_RCVBUF: i32 = 8;
const SO_KEEPALIVE: i32 = 9;
const TCP_NODELAY: i32 = 1;

#[derive(Default)]
pub(crate) struct NioDescriptors {
    last: i32,
    entries: HashMap<i32, Descriptor>,
}

enum Descriptor {
    Socket(NioSocket),
    Wakeup { signalled: bool },
    WakeupSink { source: i32 },
}

struct NioSocket {
    blocking: bool,
    closing: bool,
    connection: Connection,
    options: HashMap<(i32, i32), i32>,
}

enum Connection {
    Unconnected,
    Connecting(Receiver<std::io::Result<TcpStream>>),
    Failed(String),
    Connected(Connected),
}

struct Connected {
    stream: TcpStream,
    input_shutdown: bool,
    output_shutdown: bool,
}

enum Settled {
    Pending,
    Connected,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Knob {
    NoDelay,
    KeepAlive,
    SendBuffer,
    ReceiveBuffer,
    ReuseAddress,
}

fn knob(level: i32, option: i32) -> Option<Knob> {
    match (level, option) {
        (LEVEL_TCP, TCP_NODELAY) => Some(Knob::NoDelay),
        (LEVEL_SOCKET, SO_KEEPALIVE) => Some(Knob::KeepAlive),
        (LEVEL_SOCKET, SO_SNDBUF) => Some(Knob::SendBuffer),
        (LEVEL_SOCKET, SO_RCVBUF) => Some(Knob::ReceiveBuffer),
        (LEVEL_SOCKET, SO_REUSEADDR) => Some(Knob::ReuseAddress),
        _ => None,
    }
}

impl NioDescriptors {
    fn add(&mut self, descriptor: Descriptor) -> i32 {
        self.last = if self.last == 0 {
            FIRST_DESCRIPTOR
        } else {
            self.last + 1
        };
        self.entries.insert(self.last, descriptor);
        self.last
    }

    fn socket(&mut self, number: i32) -> Option<&mut NioSocket> {
        match self.entries.get_mut(&number) {
            Some(Descriptor::Socket(socket)) => Some(socket),
            _ => None,
        }
    }

    fn ready(&mut self, number: i32, wanted: i16) -> i16 {
        match self.entries.get_mut(&number) {
            Some(Descriptor::Wakeup { signalled }) => {
                if *signalled {
                    POLLIN
                } else {
                    0
                }
            }
            Some(Descriptor::Socket(socket)) => socket.ready(wanted),
            _ => POLLNVAL,
        }
    }
}

impl NioSocket {
    fn settle(&mut self) -> Settled {
        let outcome = match &self.connection {
            Connection::Connecting(outcome) => outcome.try_recv(),
            Connection::Connected(_) => return Settled::Connected,
            Connection::Failed(message) => return Settled::Failed(message.clone()),
            Connection::Unconnected => {
                return Settled::Failed("Socket is not connected".to_owned())
            }
        };
        match outcome {
            Err(TryRecvError::Empty) => Settled::Pending,
            Ok(Ok(stream)) => match self.start(stream) {
                Ok(()) => Settled::Connected,
                Err(error) => self.fail(&error),
            },
            Ok(Err(error)) => self.fail(&error),
            Err(TryRecvError::Disconnected) => {
                self.fail(&std::io::Error::from(ErrorKind::ConnectionAborted))
            }
        }
    }

    fn fail(&mut self, error: &std::io::Error) -> Settled {
        let message = connect_message(error);
        self.connection = Connection::Failed(message.clone());
        Settled::Failed(message)
    }

    fn start(&mut self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(true)?;
        for ((level, option), value) in &self.options {
            if let Some(knob) = knob(*level, *option) {
                apply(&stream, knob, *value)?;
            }
        }
        self.connection = Connection::Connected(Connected {
            stream,
            input_shutdown: false,
            output_shutdown: false,
        });
        Ok(())
    }

    fn ready(&mut self, wanted: i16) -> i16 {
        if self.closing {
            return POLLNVAL;
        }
        match self.settle() {
            Settled::Pending => 0,
            Settled::Failed(_) => POLLERR | POLLOUT,
            Settled::Connected => {
                let Connection::Connected(connected) = &self.connection else {
                    return 0;
                };
                let mut ready = 0;
                if wanted & POLLIN != 0 {
                    ready |= readable(&connected.stream);
                }
                if wanted & POLLOUT != 0 && os::writable(&connected.stream) {
                    ready |= POLLOUT;
                }
                ready
            }
        }
    }
}

fn connect_message(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::ConnectionRefused => "Connection refused".to_owned(),
        ErrorKind::TimedOut => "Connection timed out".to_owned(),
        _ => error.to_string(),
    }
}

fn readable(stream: &TcpStream) -> i16 {
    match stream.peek(&mut [0u8; 1]) {
        Ok(_) => POLLIN,
        Err(error) if error.kind() == ErrorKind::WouldBlock => 0,
        Err(_) => POLLIN | POLLERR,
    }
}

#[cfg(windows)]
mod os {
    use std::net::TcpStream;
    use std::os::windows::io::AsRawSocket;

    use windows_sys::Win32::Networking::WinSock::{
        getsockopt, setsockopt, WSAPoll, POLLWRNORM, SOCKET, SOL_SOCKET, SO_KEEPALIVE, SO_RCVBUF,
        SO_SNDBUF, WSAPOLLFD,
    };

    use super::Knob;

    pub(super) fn writable(stream: &TcpStream) -> bool {
        let mut entry = WSAPOLLFD {
            fd: stream.as_raw_socket() as SOCKET,
            events: POLLWRNORM as i16,
            revents: 0,
        };
        unsafe { WSAPoll(&mut entry, 1, 0) > 0 && entry.revents & POLLWRNORM as i16 != 0 }
    }

    fn option(knob: Knob) -> Option<i32> {
        match knob {
            Knob::KeepAlive => Some(SO_KEEPALIVE),
            Knob::SendBuffer => Some(SO_SNDBUF),
            Knob::ReceiveBuffer => Some(SO_RCVBUF),
            Knob::NoDelay | Knob::ReuseAddress => None,
        }
    }

    pub(super) fn set(stream: &TcpStream, knob: Knob, value: i32) -> Option<std::io::Result<()>> {
        let option = option(knob)?;
        let failed = unsafe {
            setsockopt(
                stream.as_raw_socket() as SOCKET,
                SOL_SOCKET,
                option,
                (&value as *const i32).cast(),
                4,
            )
        } != 0;
        Some(if failed {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        })
    }

    pub(super) fn get(stream: &TcpStream, knob: Knob) -> Option<std::io::Result<i32>> {
        let option = option(knob)?;
        let mut value = 0i32;
        let mut length = 4i32;
        let failed = unsafe {
            getsockopt(
                stream.as_raw_socket() as SOCKET,
                SOL_SOCKET,
                option,
                (&mut value as *mut i32).cast(),
                &mut length,
            )
        } != 0;
        Some(if failed {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(value)
        })
    }
}

#[cfg(unix)]
mod os {
    use std::net::TcpStream;
    use std::os::fd::AsRawFd;

    use super::Knob;

    pub(super) fn writable(stream: &TcpStream) -> bool {
        let mut entry = libc::pollfd {
            fd: stream.as_raw_fd(),
            events: libc::POLLOUT,
            revents: 0,
        };
        unsafe { libc::poll(&mut entry, 1, 0) > 0 && entry.revents & libc::POLLOUT != 0 }
    }

    fn option(knob: Knob) -> Option<i32> {
        match knob {
            Knob::KeepAlive => Some(libc::SO_KEEPALIVE),
            Knob::SendBuffer => Some(libc::SO_SNDBUF),
            Knob::ReceiveBuffer => Some(libc::SO_RCVBUF),
            Knob::NoDelay | Knob::ReuseAddress => None,
        }
    }

    pub(super) fn set(stream: &TcpStream, knob: Knob, value: i32) -> Option<std::io::Result<()>> {
        let option = option(knob)?;
        let failed = unsafe {
            libc::setsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                option,
                (&value as *const i32).cast(),
                4,
            )
        } != 0;
        Some(if failed {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        })
    }

    pub(super) fn get(stream: &TcpStream, knob: Knob) -> Option<std::io::Result<i32>> {
        let option = option(knob)?;
        let mut value = 0i32;
        let mut length = 4u32;
        let failed = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                option,
                (&mut value as *mut i32).cast(),
                &mut length,
            )
        } != 0;
        Some(if failed {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(value)
        })
    }
}

fn apply(stream: &TcpStream, knob: Knob, value: i32) -> std::io::Result<()> {
    match knob {
        Knob::NoDelay => stream.set_nodelay(value != 0),
        Knob::ReuseAddress => Ok(()),
        _ => os::set(stream, knob, value).unwrap_or(Ok(())),
    }
}

fn current(stream: &TcpStream, knob: Knob) -> Option<std::io::Result<i32>> {
    match knob {
        Knob::NoDelay => Some(stream.nodelay().map(i32::from)),
        Knob::ReuseAddress => None,
        _ => os::get(stream, knob),
    }
}

// cite: libcore Net.c#Java_sun_nio_ch_Net_socket0, Java_sun_nio_ch_Net_connect0, Java_sun_nio_ch_Net_shutdown, Java_sun_nio_ch_Net_localPort, Java_sun_nio_ch_Net_localInetAddress, Java_sun_nio_ch_Net_getIntOption0, Java_sun_nio_ch_Net_setIntOption0, Java_sun_nio_ch_Net_poll, Java_sun_nio_ch_Net_pollinValue
// cite: libcore IOUtil.c#IOUtil_makePipe, IOUtil_drain, IOUtil_configureBlocking
// cite: libcore PollArrayWrapper.c#Java_sun_nio_ch_PollArrayWrapper_poll0, Java_sun_nio_ch_PollArrayWrapper_interrupt
// cite: libcore SocketChannelImpl.c#Java_sun_nio_ch_SocketChannelImpl_checkConnect
// cite: libcore NativeThread.c#NativeThread_current, NativeThread_signal
pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    (
        "Lsun/nio/ch/Net;",
        methods![
            "isIPv6Available0" "()Z" => |_| Ok(Some(DexExecutionResult::Int(0))),
            "isExclusiveBindAvailable" "()I" => |_| Ok(Some(DexExecutionResult::Int(-1))),
            "canIPv6SocketJoinIPv4Group0" "()Z" => |_| Ok(Some(DexExecutionResult::Int(0))),
            "canJoin6WithIPv4Group0" "()Z" => |_| Ok(Some(DexExecutionResult::Int(0))),
            "socket0" "(ZZZZ)I" => socket0,
            "bind0" "(Ljava/io/FileDescriptor;ZZLjava/net/InetAddress;I)V" => |call| unsupported(call, "binding a SocketChannel"),
            "listen" "(Ljava/io/FileDescriptor;I)V" => |call| unsupported(call, "listening on a socket"),
            "connect0" "(ZLjava/io/FileDescriptor;Ljava/net/InetAddress;I)I" => connect0,
            "shutdown" "(Ljava/io/FileDescriptor;I)V" => shutdown,
            "localPort" "(Ljava/io/FileDescriptor;)I" => |call| port(call, true),
            "localInetAddress" "(Ljava/io/FileDescriptor;)Ljava/net/InetAddress;" => |call| address(call, true),
            "remotePort" "(Ljava/io/FileDescriptor;)I" => |call| port(call, false),
            "remoteInetAddress" "(Ljava/io/FileDescriptor;)Ljava/net/InetAddress;" => |call| address(call, false),
            "getIntOption0" "(Ljava/io/FileDescriptor;ZII)I" => get_int_option,
            "setIntOption0" "(Ljava/io/FileDescriptor;ZIIIZ)V" => set_int_option,
            "poll" "(Ljava/io/FileDescriptor;IJ)I" => poll_one,
            "joinOrDrop4" "(ZLjava/io/FileDescriptor;III)I" => |call| unsupported(call, "multicast"),
            "blockOrUnblock4" "(ZLjava/io/FileDescriptor;III)I" => |call| unsupported(call, "multicast"),
            "joinOrDrop6" "(ZLjava/io/FileDescriptor;[BI[B)I" => |call| unsupported(call, "multicast"),
            "blockOrUnblock6" "(ZLjava/io/FileDescriptor;[BI[B)I" => |call| unsupported(call, "multicast"),
            "setInterface4" "(Ljava/io/FileDescriptor;I)V" => |call| unsupported(call, "multicast"),
            "getInterface4" "(Ljava/io/FileDescriptor;)I" => |call| unsupported(call, "multicast"),
            "setInterface6" "(Ljava/io/FileDescriptor;I)V" => |call| unsupported(call, "multicast"),
            "getInterface6" "(Ljava/io/FileDescriptor;)I" => |call| unsupported(call, "multicast"),
            "pollinValue" "()S" => |_| Ok(Some(DexExecutionResult::Int(i32::from(POLLIN)))),
            "polloutValue" "()S" => |_| Ok(Some(DexExecutionResult::Int(i32::from(POLLOUT)))),
            "pollerrValue" "()S" => |_| Ok(Some(DexExecutionResult::Int(i32::from(POLLERR)))),
            "pollhupValue" "()S" => |_| Ok(Some(DexExecutionResult::Int(i32::from(POLLHUP)))),
            "pollnvalValue" "()S" => |_| Ok(Some(DexExecutionResult::Int(i32::from(POLLNVAL)))),
            "pollconnValue" "()S" => |_| Ok(Some(DexExecutionResult::Int(i32::from(POLLOUT)))),
        ],
    ),
    (
        "Lsun/nio/ch/IOUtil;",
        methods![
            "makePipe" "(Z)J" => make_pipe,
            "drain" "(I)Z" => drain,
            "closeIntFD" "(I)V" => close_number,
            "configureBlocking" "(Ljava/io/FileDescriptor;Z)V" => configure_blocking,
        ],
    ),
    (
        "Lsun/nio/ch/PollArrayWrapper;",
        methods![
            "poll0" "([I[S[SIIJ)I" => poll_many,
            "interrupt" "(I)V" => interrupt,
        ],
    ),
    (
        "Lsun/nio/ch/SocketChannelImpl;",
        methods![
            "checkConnect" "(Ljava/io/FileDescriptor;ZZ)I" => check_connect,
            "sendOutOfBandData" "(Ljava/io/FileDescriptor;B)I" => |call| unsupported(call, "urgent data"),
        ],
    ),
    (
        "Lsun/nio/ch/SocketDispatcher;",
        methods![
            "read0" "(Ljava/io/FileDescriptor;[BII)I" => read0,
            "write0" "(Ljava/io/FileDescriptor;[BII)I" => write0,
            "close0" "(Ljava/io/FileDescriptor;)V" => close_descriptor,
            "preClose0" "(Ljava/io/FileDescriptor;)V" => pre_close,
        ],
    ),
    (
        "Lsun/nio/ch/NativeThread;",
        methods![
            "current" "()J" => |_| Ok(Some(DexExecutionResult::Value(DexValue::Long(-1)))),
            "signal" "(J)V" => |_| Ok(Some(DexExecutionResult::Void)),
        ],
    ),
];

fn unsupported(call: &FrameworkCall<'_>, what: &str) -> HandlerResult {
    Ok(Some(errors::throw(
        call,
        UNSUPPORTED,
        &format!("{what} is not supported yet"),
    )))
}

fn closed(call: &FrameworkCall<'_>) -> HandlerResult {
    Ok(Some(errors::throw(call, SOCKET_EXCEPTION, "Socket closed")))
}

fn number_of(call: &FrameworkCall<'_>, descriptor: &DexValue) -> Result<i32> {
    let number = call
        .vm()
        .call_java_method(descriptor, "getInt$", &[], "I", &[], call.depth())?;
    Ok(match number {
        DexValue::Int(number) => number,
        _ => -1,
    })
}

fn flag(value: &DexValue) -> bool {
    matches!(value, DexValue::Int(flag) if *flag != 0)
}

fn pending_key(prefix: &str, number: i32, call: &FrameworkCall<'_>) -> String {
    format!("nio-{prefix}:{number}:{}", current_thread_key(call))
}

fn socket0(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, stream, _, _]) = call.args() else {
        return Ok(None);
    };
    if !flag(stream) {
        return unsupported(call, "datagram sockets");
    }
    let number = call
        .io_net_mut()
        .nio_descriptors
        .add(Descriptor::Socket(NioSocket {
            blocking: true,
            closing: false,
            connection: Connection::Unconnected,
            options: HashMap::new(),
        }));
    Ok(Some(DexExecutionResult::Int(number)))
}

fn configure_blocking(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, blocking]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let mut io_net = call.io_net_mut();
    if let Some(socket) = io_net.nio_descriptors.socket(number) {
        socket.blocking = flag(blocking);
    }
    Ok(Some(DexExecutionResult::Void))
}

enum Step<T> {
    Done(T),
    Failed(&'static str, String),
}

fn settled<T>(
    call: &FrameworkCall<'_>,
    driven: Driven<Step<T>>,
) -> std::result::Result<T, DexExecutionResult> {
    match driven {
        Driven::Parked(parked) => Err(parked),
        Driven::Ready(Step::Done(value)) => Ok(value),
        Driven::Ready(Step::Failed(class, message)) => Err(errors::throw(call, class, &message)),
    }
}

fn connect0(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, descriptor, remote, remote_port]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let (Some(ip), DexValue::Int(remote_port)) = (inet_address_ip(call, remote), remote_port)
    else {
        return Ok(None);
    };
    let Ok(remote_port) = u16::try_from(*remote_port) else {
        return Ok(Some(errors::throw(
            call,
            SOCKET_EXCEPTION,
            "Invalid port number",
        )));
    };
    {
        let mut io_net = call.io_net_mut();
        let Some(socket) = io_net.nio_descriptors.socket(number) else {
            drop(io_net);
            return closed(call);
        };
        if matches!(socket.connection, Connection::Unconnected) {
            let (sender, receiver) = mpsc::channel();
            let target = SocketAddr::new(ip, remote_port);
            std::thread::spawn(move || {
                let _ = sender.send(TcpStream::connect(target));
            });
            socket.connection = Connection::Connecting(receiver);
            if !socket.blocking {
                return Ok(Some(DexExecutionResult::Int(UNAVAILABLE)));
            }
        }
    }
    connect_outcome(call, number, true)
}

fn check_connect(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, block, _]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    connect_outcome(call, number, flag(block))
}

fn connect_outcome(call: &FrameworkCall<'_>, number: i32, wait: bool) -> HandlerResult {
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let Some(socket) = io_net.nio_descriptors.socket(number) else {
            return Ok(Attempt::Ready(Step::Failed(
                SOCKET_EXCEPTION,
                "Socket closed".to_owned(),
            )));
        };
        if socket.closing {
            return Ok(Attempt::Ready(Step::Done(INTERRUPTED)));
        }
        Ok(match socket.settle() {
            Settled::Connected => Attempt::Ready(Step::Done(1)),
            Settled::Failed(message) => Attempt::Ready(Step::Failed(CONNECT_EXCEPTION, message)),
            Settled::Pending if wait => Attempt::WouldBlock,
            Settled::Pending => Attempt::Ready(Step::Done(0)),
        })
    })?;
    Ok(Some(match settled(call, driven) {
        Ok(status) => DexExecutionResult::Int(status),
        Err(exit) => exit,
    }))
}

fn shutdown(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, DexValue::Int(how)]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let result = {
        let mut io_net = call.io_net_mut();
        let Some(Connection::Connected(connected)) = io_net
            .nio_descriptors
            .socket(number)
            .map(|socket| &mut socket.connection)
        else {
            drop(io_net);
            return closed(call);
        };
        let which = match *how {
            0 => Shutdown::Read,
            1 => Shutdown::Write,
            _ => Shutdown::Both,
        };
        connected.input_shutdown |= which != Shutdown::Write;
        connected.output_shutdown |= which != Shutdown::Read;
        connected.stream.shutdown(which)
    };
    Ok(Some(match result {
        Ok(()) => DexExecutionResult::Void,
        Err(error) => errors::throw(call, SOCKET_EXCEPTION, &error.to_string()),
    }))
}

fn endpoint(call: &FrameworkCall<'_>, number: i32, local: bool) -> Option<SocketAddr> {
    let mut io_net = call.io_net_mut();
    match &io_net.nio_descriptors.socket(number)?.connection {
        Connection::Connected(connected) => {
            if local {
                connected.stream.local_addr().ok()
            } else {
                connected.stream.peer_addr().ok()
            }
        }
        _ => None,
    }
}

fn port(call: &mut FrameworkCall<'_>, local: bool) -> HandlerResult {
    let Some([descriptor]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let port = endpoint(call, number, local).map_or(0, |address| i32::from(address.port()));
    Ok(Some(DexExecutionResult::Int(port)))
}

fn address(call: &mut FrameworkCall<'_>, local: bool) -> HandlerResult {
    let Some([descriptor]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let ip = endpoint(call, number, local)
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |address| address.ip());
    Ok(Some(DexExecutionResult::Value(new_inet_address(
        call, ip, None,
    ))))
}

fn get_int_option(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, _, DexValue::Int(level), DexValue::Int(option)]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let Some(known) = knob(*level, *option) else {
        return unsupported(call, &format!("socket option {level}/{option}"));
    };
    let value = {
        let mut io_net = call.io_net_mut();
        let Some(socket) = io_net.nio_descriptors.socket(number) else {
            drop(io_net);
            return closed(call);
        };
        let stored = socket.options.get(&(*level, *option)).copied().unwrap_or(0);
        match &socket.connection {
            Connection::Connected(connected) => current(&connected.stream, known)
                .unwrap_or(Ok(stored))
                .map_err(|error| error.to_string()),
            _ => Ok(stored),
        }
    };
    Ok(Some(match value {
        Ok(value) => DexExecutionResult::Int(value),
        Err(message) => errors::throw(call, SOCKET_EXCEPTION, &message),
    }))
}

fn set_int_option(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, _, DexValue::Int(level), DexValue::Int(option), DexValue::Int(value), _]) =
        call.args()
    else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let Some(known) = knob(*level, *option) else {
        return unsupported(call, &format!("socket option {level}/{option}"));
    };
    let result = {
        let mut io_net = call.io_net_mut();
        let Some(socket) = io_net.nio_descriptors.socket(number) else {
            drop(io_net);
            return closed(call);
        };
        socket.options.insert((*level, *option), *value);
        match &socket.connection {
            Connection::Connected(connected) => apply(&connected.stream, known, *value),
            _ => Ok(()),
        }
    };
    Ok(Some(match result {
        Ok(()) => DexExecutionResult::Void,
        Err(error) => errors::throw(call, SOCKET_EXCEPTION, &error.to_string()),
    }))
}

enum Transfer {
    Bytes(Vec<u8>),
    Count(i32),
    Status(i32),
}

fn read0(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args()
    else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let wanted = usize::try_from(*length).unwrap_or(0);
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let Some(socket) = io_net.nio_descriptors.socket(number) else {
            return Ok(Attempt::Ready(Step::Failed(
                SOCKET_EXCEPTION,
                "Socket closed".to_owned(),
            )));
        };
        if socket.closing {
            return Ok(Attempt::Ready(Step::Done(Transfer::Status(INTERRUPTED))));
        }
        let blocking = socket.blocking;
        let Connection::Connected(connected) = &mut socket.connection else {
            return Ok(Attempt::Ready(Step::Failed(
                SOCKET_EXCEPTION,
                "Socket is not connected".to_owned(),
            )));
        };
        if connected.input_shutdown {
            return Ok(Attempt::Ready(Step::Done(Transfer::Status(EOF))));
        }
        let mut bytes = vec![0u8; wanted];
        Ok(match connected.stream.read(&mut bytes) {
            Ok(0) => Attempt::Ready(Step::Done(Transfer::Status(EOF))),
            Ok(count) => {
                bytes.truncate(count);
                Attempt::Ready(Step::Done(Transfer::Bytes(bytes)))
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock && blocking => Attempt::WouldBlock,
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                Attempt::Ready(Step::Done(Transfer::Status(UNAVAILABLE)))
            }
            Err(error) => Attempt::Ready(Step::Failed(IO_EXCEPTION, error.to_string())),
        })
    })?;
    Ok(Some(match settled(call, driven) {
        Ok(Transfer::Bytes(bytes)) => {
            for (index, byte) in bytes.iter().enumerate() {
                call.vm().array_set(
                    array,
                    *offset as usize + index,
                    DexValue::Int(i32::from(*byte as i8)),
                );
            }
            DexExecutionResult::Int(bytes.len() as i32)
        }
        Ok(Transfer::Status(status)) | Ok(Transfer::Count(status)) => {
            DexExecutionResult::Int(status)
        }
        Err(exit) => exit,
    }))
}

fn write0(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args()
    else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let bytes = match bytes_in_range(call, array, *offset, *length)? {
        Ok(bytes) => bytes,
        Err(exit) => return Ok(Some(exit)),
    };
    let key = pending_key("write", number, call);
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let io_net = &mut *io_net;
        let mut written = match io_net.pending_ops.get(&key) {
            Some(PendingOp::WriteProgress { written }) => *written,
            _ => 0,
        };
        let Some(socket) = io_net.nio_descriptors.socket(number) else {
            io_net.pending_ops.remove(&key);
            return Ok(Attempt::Ready(Step::Failed(
                SOCKET_EXCEPTION,
                "Socket closed".to_owned(),
            )));
        };
        let blocking = socket.blocking;
        let closing = socket.closing;
        let Connection::Connected(connected) = &mut socket.connection else {
            io_net.pending_ops.remove(&key);
            return Ok(Attempt::Ready(Step::Failed(
                SOCKET_EXCEPTION,
                "Socket is not connected".to_owned(),
            )));
        };
        if closing {
            io_net.pending_ops.remove(&key);
            return Ok(Attempt::Ready(Step::Done(Transfer::Status(INTERRUPTED))));
        }
        let outcome = loop {
            if written == bytes.len() {
                break Attempt::Ready(Step::Done(Transfer::Count(written as i32)));
            }
            match connected.stream.write(&bytes[written..]) {
                Ok(count) => written += count,
                Err(error) if error.kind() == ErrorKind::WouldBlock && blocking => {
                    break Attempt::WouldBlock
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    break Attempt::Ready(Step::Done(Transfer::Count(if written > 0 {
                        written as i32
                    } else {
                        UNAVAILABLE
                    })))
                }
                Err(error) => break Attempt::Ready(Step::Failed(IO_EXCEPTION, error.to_string())),
            }
        };
        match outcome {
            Attempt::WouldBlock => {
                io_net
                    .pending_ops
                    .insert(key.clone(), PendingOp::WriteProgress { written });
            }
            Attempt::Ready(_) => {
                io_net.pending_ops.remove(&key);
            }
        }
        Ok(outcome)
    })?;
    Ok(Some(match settled(call, driven) {
        Ok(Transfer::Count(count)) | Ok(Transfer::Status(count)) => DexExecutionResult::Int(count),
        Ok(Transfer::Bytes(_)) => DexExecutionResult::Int(0),
        Err(exit) => exit,
    }))
}

fn pre_close(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    if let Some(socket) = call.io_net_mut().nio_descriptors.socket(number) {
        socket.closing = true;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn close_descriptor(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    call.io_net_mut().nio_descriptors.entries.remove(&number);
    Ok(Some(DexExecutionResult::Void))
}

fn close_number(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Int(number)]) = call.args() else {
        return Ok(None);
    };
    call.io_net_mut().nio_descriptors.entries.remove(number);
    Ok(Some(DexExecutionResult::Void))
}

fn make_pipe(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let mut io_net = call.io_net_mut();
    let source = io_net
        .nio_descriptors
        .add(Descriptor::Wakeup { signalled: false });
    let sink = io_net
        .nio_descriptors
        .add(Descriptor::WakeupSink { source });
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        (i64::from(source) << 32) | i64::from(sink),
    ))))
}

fn drain(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Int(number)]) = call.args() else {
        return Ok(None);
    };
    let was = match call.io_net_mut().nio_descriptors.entries.get_mut(number) {
        Some(Descriptor::Wakeup { signalled }) => std::mem::take(signalled),
        _ => false,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(was))))
}

fn interrupt(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Int(number)]) = call.args() else {
        return Ok(None);
    };
    let mut io_net = call.io_net_mut();
    let Some(Descriptor::WakeupSink { source }) = io_net.nio_descriptors.entries.get(number) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let source = *source;
    if let Some(Descriptor::Wakeup { signalled }) = io_net.nio_descriptors.entries.get_mut(&source)
    {
        *signalled = true;
    }
    Ok(Some(DexExecutionResult::Void))
}

enum Wait {
    Ready(i32),
    Expired,
}

fn wait_for_ready(
    call: &FrameworkCall<'_>,
    key: &str,
    timeout: i64,
    mut ready: impl FnMut(&mut NioDescriptors) -> i32,
) -> Result<Driven<Wait>> {
    drive(call, || {
        let mut io_net = call.io_net_mut();
        let count = ready(&mut io_net.nio_descriptors);
        if count > 0 {
            io_net.pending_ops.remove(key);
            return Ok(Attempt::Ready(Wait::Ready(count)));
        }
        if timeout == 0 {
            return Ok(Attempt::Ready(Wait::Expired));
        }
        let since = match io_net.pending_ops.get(key) {
            Some(PendingOp::ReadWait { since }) => *since,
            _ => {
                let now = Instant::now();
                io_net
                    .pending_ops
                    .insert(key.to_owned(), PendingOp::ReadWait { since: now });
                now
            }
        };
        if timeout > 0 && since.elapsed() >= Duration::from_millis(timeout as u64) {
            io_net.pending_ops.remove(key);
            return Ok(Attempt::Ready(Wait::Expired));
        }
        Ok(Attempt::WouldBlock)
    })
}

fn poll_one(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([descriptor, DexValue::Int(events), DexValue::Long(timeout), ..]) = call.args() else {
        return Ok(None);
    };
    let number = number_of(call, descriptor)?;
    let wanted = *events as i16;
    let key = pending_key("poll", number, call);
    let driven = wait_for_ready(call, &key, *timeout, |descriptors| {
        i32::from(descriptors.ready(number, wanted) != 0)
    })?;
    Ok(Some(match driven {
        Driven::Parked(parked) => parked,
        Driven::Ready(Wait::Ready(count)) => DexExecutionResult::Int(count),
        Driven::Ready(Wait::Expired) => DexExecutionResult::Int(0),
    }))
}

fn poll_many(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(
        [_, descriptors, events, revents, DexValue::Int(offset), DexValue::Int(count), DexValue::Long(timeout), ..],
    ) = call.args()
    else {
        return Ok(None);
    };
    let vm = call.vm();
    let (Some(numbers), Some(wanted)) = (vm.array_to_vec(descriptors), vm.array_to_vec(events))
    else {
        return Ok(None);
    };
    let range = *offset as usize..(*offset + *count) as usize;
    let entries: Vec<(i32, i16)> = range
        .clone()
        .map(|index| match (&numbers[index], &wanted[index]) {
            (DexValue::Int(number), DexValue::Int(events)) => (*number, *events as i16),
            _ => (-1, 0),
        })
        .collect();
    let key = format!("nio-poll:{}", current_thread_key(call));
    let mut results = vec![0i16; entries.len()];
    let driven = wait_for_ready(call, &key, *timeout, |descriptors| {
        for (slot, (number, wanted)) in results.iter_mut().zip(&entries) {
            *slot = descriptors.ready(*number, *wanted);
        }
        results.iter().filter(|ready| **ready != 0).count() as i32
    })?;
    Ok(Some(match driven {
        Driven::Parked(parked) => parked,
        Driven::Ready(wait) => {
            for (index, ready) in results.iter().enumerate() {
                vm.array_set(
                    revents,
                    range.start + index,
                    DexValue::Int(i32::from(*ready)),
                );
            }
            match wait {
                Wait::Ready(count) => DexExecutionResult::Int(count),
                Wait::Expired => DexExecutionResult::Int(0),
            }
        }
    }))
}
