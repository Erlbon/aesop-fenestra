use std::io::Write;
use std::time::{Duration, Instant};

use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::javax::net::ssl::handshake::ensure_established;
use crate::framework::state::{FillStep, InputStreamState, PendingOp, TlsStep};
use crate::framework::vm::FrameworkVm;
use crate::framework::FrameworkCall;

use super::errors::{self, IO_EXCEPTION, SOCKET_EXCEPTION, SOCKET_TIMEOUT_EXCEPTION};
use super::host_wait::{current_thread_key, drive, Attempt, Driven};

const BLOCKING_POLL: Duration = Duration::from_millis(2);

type Failure = (&'static str, String);

fn failure_exit(call: &FrameworkCall<'_>, failure: Failure) -> DexExecutionResult {
    errors::throw(call, failure.0, &failure.1)
}

// cite: libcore Socket.java#getInputStream
// cite: libcore PlainSocketImpl.java#read
pub(crate) fn ensure_buffered(
    call: &FrameworkCall<'_>,
    stream_key: &str,
    wanted: usize,
) -> Result<Option<DexExecutionResult>> {
    if !call.io_net().stream_is_live(stream_key) {
        return Ok(None);
    }
    let socket_key = call.io_net().socket_input_streams.get(stream_key).cloned();
    if let Some(socket_key) = &socket_key {
        if let Some(exit) = ensure_established(call, socket_key)? {
            return Ok(Some(exit));
        }
    }
    let pending_key = format!(
        "read:{}:{}",
        socket_key.as_deref().unwrap_or(stream_key),
        current_thread_key(call)
    );
    let needed = wanted.max(1);
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        loop {
            let buffered = io_net
                .input_stream_values
                .get(stream_key)
                .map_or(0, InputStreamState::buffered);
            if buffered >= needed {
                io_net.pending_ops.remove(&pending_key);
                return Ok(Attempt::Ready(Ok(())));
            }
            match io_net.fill_step(stream_key) {
                FillStep::Progress => continue,
                FillStep::Eof => {
                    io_net.pending_ops.remove(&pending_key);
                    return Ok(Attempt::Ready(Ok(())));
                }
                FillStep::Closed => {
                    io_net.pending_ops.remove(&pending_key);
                    return Ok(Attempt::Ready(Err((
                        SOCKET_EXCEPTION,
                        "Socket closed".to_owned(),
                    ))));
                }
                FillStep::Error(detail) => {
                    io_net.pending_ops.remove(&pending_key);
                    return Ok(Attempt::Ready(Err((SOCKET_EXCEPTION, detail))));
                }
                FillStep::WouldBlock => {
                    let timeout_millis = io_net.read_timeout_millis(stream_key);
                    let since = match io_net.pending_ops.get(&pending_key) {
                        Some(PendingOp::ReadWait { since }) => *since,
                        _ => {
                            let now = Instant::now();
                            io_net
                                .pending_ops
                                .insert(pending_key.clone(), PendingOp::ReadWait { since: now });
                            now
                        }
                    };
                    if timeout_millis > 0
                        && since.elapsed() >= Duration::from_millis(timeout_millis as u64)
                    {
                        io_net.pending_ops.remove(&pending_key);
                        return Ok(Attempt::Ready(Err((
                            SOCKET_TIMEOUT_EXCEPTION,
                            "Read timed out".to_owned(),
                        ))));
                    }
                    return Ok(Attempt::WouldBlock);
                }
            }
        }
    })?;
    Ok(match driven {
        Driven::Parked(parked) => Some(parked),
        Driven::Ready(Ok(())) => None,
        Driven::Ready(Err(failure)) => Some(failure_exit(call, failure)),
    })
}

pub(crate) fn fill_available_now(vm: &dyn FrameworkVm, stream_key: &str) {
    let mut io_net = vm.framework().io_net.borrow_mut();
    if !io_net.stream_is_live(stream_key) {
        return;
    }
    while io_net.fill_step(stream_key) == FillStep::Progress {}
}

// cite: libcore InputStream.java#read
pub(crate) fn fill_to_end(vm: &dyn FrameworkVm, stream_key: &str) {
    fill_blocking(vm, stream_key, |_| false);
}

// cite: libcore PlainSocketImpl.java#read
pub(crate) fn fill_blocking(
    vm: &dyn FrameworkVm,
    stream_key: &str,
    satisfied: impl Fn(&InputStreamState) -> bool,
) {
    if !vm.framework().io_net.borrow().stream_is_live(stream_key) {
        return;
    }
    let started = Instant::now();
    loop {
        {
            let mut io_net = vm.framework().io_net.borrow_mut();
            let timeout_millis = io_net.read_timeout_millis(stream_key);
            loop {
                if io_net
                    .input_stream_values
                    .get(stream_key)
                    .map_or(true, &satisfied)
                {
                    return;
                }
                match io_net.fill_step(stream_key) {
                    FillStep::Progress => continue,
                    FillStep::WouldBlock => {
                        if timeout_millis > 0
                            && started.elapsed() >= Duration::from_millis(timeout_millis as u64)
                        {
                            return;
                        }
                        break;
                    }
                    FillStep::Eof | FillStep::Closed | FillStep::Error(_) => return,
                }
            }
        }
        std::thread::sleep(BLOCKING_POLL);
    }
}

// cite: libcore Socket.java#getOutputStream
// cite: libcore PlainSocketImpl.java#write
pub(crate) fn write_all(
    call: &FrameworkCall<'_>,
    output_stream_key: &str,
    bytes: &[u8],
) -> Result<Option<DexExecutionResult>> {
    let Some(socket_key) = call
        .io_net()
        .socket_output_streams
        .get(output_stream_key)
        .cloned()
    else {
        return Ok(None);
    };
    if let Some(exit) = ensure_established(call, &socket_key)? {
        return Ok(Some(exit));
    }
    let pending_key = format!("write:{socket_key}:{}", current_thread_key(call));
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let (closed, output_shutdown) = io_net
            .socket_options
            .get(&socket_key)
            .map_or((true, false), |options| {
                (options.closed, options.output_shutdown)
            });
        if closed {
            io_net.pending_ops.remove(&pending_key);
            return Ok(Attempt::Ready(Err((
                SOCKET_EXCEPTION,
                "Socket closed".to_owned(),
            ))));
        }
        if output_shutdown {
            io_net.pending_ops.remove(&pending_key);
            return Ok(Attempt::Ready(Err((
                SOCKET_EXCEPTION,
                "Socket output is shutdown".to_owned(),
            ))));
        }
        let Some(stream) = io_net.sockets.get(&socket_key).cloned() else {
            return Ok(Attempt::Ready(Err((
                SOCKET_EXCEPTION,
                "Socket closed".to_owned(),
            ))));
        };
        let mut written = match io_net.pending_ops.get(&pending_key) {
            Some(PendingOp::WriteProgress { written }) => *written,
            _ => 0,
        };
        if let Some(session) = io_net.tls_sessions.get_mut(&socket_key) {
            if !session.is_established() {
                return Ok(Attempt::Ready(Err((
                    SOCKET_EXCEPTION,
                    "TLS handshake is not complete".to_owned(),
                ))));
            }
            return Ok(match session.write_step(bytes, &mut written) {
                TlsStep::Done => {
                    io_net.pending_ops.remove(&pending_key);
                    Attempt::Ready(Ok(()))
                }
                TlsStep::WouldBlock => {
                    io_net
                        .pending_ops
                        .insert(pending_key.clone(), PendingOp::WriteProgress { written });
                    Attempt::WouldBlock
                }
                TlsStep::Eof => {
                    io_net.pending_ops.remove(&pending_key);
                    Attempt::Ready(Err((SOCKET_EXCEPTION, "Broken pipe".to_owned())))
                }
                TlsStep::Error(detail) => {
                    io_net.pending_ops.remove(&pending_key);
                    Attempt::Ready(Err((SOCKET_EXCEPTION, detail)))
                }
            });
        }
        let Ok(mut guard) = stream.lock() else {
            return Ok(Attempt::Ready(Err((
                IO_EXCEPTION,
                "socket stream lock poisoned".to_owned(),
            ))));
        };
        while written < bytes.len() {
            match guard.write(&bytes[written..]) {
                Ok(0) => {
                    io_net.pending_ops.remove(&pending_key);
                    return Ok(Attempt::Ready(Err((
                        SOCKET_EXCEPTION,
                        "write returned zero bytes".to_owned(),
                    ))));
                }
                Ok(count) => written += count,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    io_net
                        .pending_ops
                        .insert(pending_key.clone(), PendingOp::WriteProgress { written });
                    return Ok(Attempt::WouldBlock);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    io_net.pending_ops.remove(&pending_key);
                    return Ok(Attempt::Ready(Err((SOCKET_EXCEPTION, error.to_string()))));
                }
            }
        }
        io_net.pending_ops.remove(&pending_key);
        Ok(Attempt::Ready(Ok(())))
    })?;
    Ok(Some(match driven {
        Driven::Parked(parked) => parked,
        Driven::Ready(Ok(())) => DexExecutionResult::Void,
        Driven::Ready(Err(failure)) => failure_exit(call, failure),
    }))
}

fn write_tls_blocking(
    vm: &dyn FrameworkVm,
    socket_key: &str,
    bytes: &[u8],
) -> std::result::Result<(), String> {
    let mut written = 0;
    loop {
        let step = {
            let mut io_net = vm.framework().io_net.borrow_mut();
            let Some(session) = io_net.tls_sessions.get_mut(socket_key) else {
                return Err("Socket closed".to_owned());
            };
            if !session.is_established() {
                return Err("TLS handshake is not complete".to_owned());
            }
            session.write_step(bytes, &mut written)
        };
        match step {
            TlsStep::Done => return Ok(()),
            TlsStep::WouldBlock => std::thread::sleep(BLOCKING_POLL),
            TlsStep::Eof => return Err("Broken pipe".to_owned()),
            TlsStep::Error(detail) => return Err(detail),
        }
    }
}

// cite: libcore PlainSocketImpl.java#write
pub(crate) fn write_all_blocking(
    vm: &dyn FrameworkVm,
    output_stream_key: &str,
    bytes: &[u8],
) -> Option<std::result::Result<(), String>> {
    let (stream, socket_key) = {
        let io_net = vm.framework().io_net.borrow();
        let socket_key = io_net.socket_output_streams.get(output_stream_key)?;
        if io_net.socket_is_closed(socket_key) {
            return Some(Err("Socket closed".to_owned()));
        }
        (io_net.sockets.get(socket_key).cloned()?, socket_key.clone())
    };
    let mut written = 0;
    if vm
        .framework()
        .io_net
        .borrow()
        .tls_sessions
        .contains_key(&socket_key)
    {
        return Some(write_tls_blocking(vm, &socket_key, bytes));
    }
    while written < bytes.len() {
        let step = match stream.lock() {
            Ok(mut guard) => guard.write(&bytes[written..]),
            Err(_) => return Some(Err("socket stream lock poisoned".to_owned())),
        };
        match step {
            Ok(0) => return Some(Err("write returned zero bytes".to_owned())),
            Ok(count) => written += count,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(BLOCKING_POLL)
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Some(Err(error.to_string())),
        }
    }
    Some(Ok(()))
}
