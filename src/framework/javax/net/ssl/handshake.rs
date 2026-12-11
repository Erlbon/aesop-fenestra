use std::time::{Duration, Instant};

use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors::{self, SOCKET_EXCEPTION, SOCKET_TIMEOUT_EXCEPTION};
use crate::framework::java::net::host_wait::{current_thread_key, drive, Attempt, Driven};
use crate::framework::java::security::cert::{certificate_array, X509_CERTIFICATE_ARRAY};
use crate::framework::state::{PendingOp, TlsPhase, TlsStep, TrustMode};
use crate::framework::FrameworkCall;

use super::values::string_value;
use super::SSL_HANDSHAKE_EXCEPTION;

// cite: libcore SSLSocket.java#startHandshake
pub(crate) fn ensure_established(
    call: &FrameworkCall<'_>,
    socket_key: &str,
) -> Result<Option<DexExecutionResult>> {
    let phase = match call.io_net().tls_sessions.get(socket_key) {
        Some(session) => session.phase.clone(),
        None => return Ok(None),
    };
    match phase {
        TlsPhase::Established => Ok(None),
        TlsPhase::Failed(detail) => Ok(Some(errors::throw(call, SSL_HANDSHAKE_EXCEPTION, &detail))),
        TlsPhase::Fresh | TlsPhase::Handshaking => run_handshake(call, socket_key),
        TlsPhase::Verifying => verify_peer(call, socket_key),
    }
}

fn run_handshake(call: &FrameworkCall<'_>, socket_key: &str) -> Result<Option<DexExecutionResult>> {
    let started = {
        let mut io_net = call.io_net_mut();
        match io_net.tls_sessions.get_mut(socket_key) {
            Some(session) => session.begin_handshake(),
            None => Err("Socket closed".to_owned()),
        }
    };
    if let Err(detail) = started {
        return Ok(Some(fail_handshake(call, socket_key, &detail)));
    }
    let pending_key = format!("handshake:{socket_key}:{}", current_thread_key(call));
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let timeout_millis = io_net
            .socket_options
            .get(socket_key)
            .map_or(0, |options| options.so_timeout_millis);
        let step = match io_net.tls_sessions.get_mut(socket_key) {
            Some(session) => session.handshake_step(),
            None => TlsStep::Error("Socket closed".to_owned()),
        };
        match step {
            TlsStep::Done => {
                io_net.pending_ops.remove(&pending_key);
                if let Some(session) = io_net.tls_sessions.get_mut(socket_key) {
                    session.phase = TlsPhase::Verifying;
                }
                Ok(Attempt::Ready(Ok(())))
            }
            TlsStep::Eof => {
                io_net.pending_ops.remove(&pending_key);
                Ok(Attempt::Ready(Err((
                    SSL_HANDSHAKE_EXCEPTION,
                    "Connection closed by peer during handshake".to_owned(),
                ))))
            }
            TlsStep::Error(detail) => {
                io_net.pending_ops.remove(&pending_key);
                Ok(Attempt::Ready(Err((SSL_HANDSHAKE_EXCEPTION, detail))))
            }
            TlsStep::WouldBlock => {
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
                Ok(Attempt::WouldBlock)
            }
        }
    })?;
    match driven {
        Driven::Parked(parked) => Ok(Some(parked)),
        Driven::Ready(Ok(())) => verify_peer(call, socket_key),
        Driven::Ready(Err((class, detail))) => {
            if class == SOCKET_TIMEOUT_EXCEPTION {
                return Ok(Some(errors::throw(call, class, &detail)));
            }
            Ok(Some(fail_handshake(call, socket_key, &detail)))
        }
    }
}

fn fail_handshake(call: &FrameworkCall<'_>, socket_key: &str, detail: &str) -> DexExecutionResult {
    let mut io_net = call.io_net_mut();
    if let Some(session) = io_net.tls_sessions.get_mut(socket_key) {
        session.phase = TlsPhase::Failed(detail.to_owned());
    }
    io_net.close_socket(socket_key);
    drop(io_net);
    errors::throw(call, SSL_HANDSHAKE_EXCEPTION, detail)
}

// cite: libcore X509TrustManager.java#checkServerTrusted
fn verify_peer(call: &FrameworkCall<'_>, socket_key: &str) -> Result<Option<DexExecutionResult>> {
    let (mode, manager, negotiated) = {
        let io_net = call.io_net();
        let Some(session) = io_net.tls_sessions.get(socket_key) else {
            return Ok(Some(errors::throw(call, SOCKET_EXCEPTION, "Socket closed")));
        };
        (
            session.trust.clone(),
            session.trust_manager.clone(),
            session.negotiated.clone().unwrap_or_default(),
        )
    };
    if mode == TrustMode::Recorded {
        let Some(manager) = manager else {
            return Ok(Some(fail_handshake(
                call,
                socket_key,
                "no TrustManager for recorded verification",
            )));
        };
        let chain = certificate_array(call, X509_CERTIFICATE_ARRAY, &negotiated.peer_chain);
        let auth_type = string_value(&auth_type(&negotiated.cipher_suite));
        match invoke_check_server_trusted(call, &manager, chain, auth_type)? {
            DexExecutionResult::Throw(exception) => {
                let detail = call.vm().describe_uncaught_throw(&exception);
                return Ok(Some(fail_handshake(call, socket_key, &detail)));
            }
            DexExecutionResult::Parked(execution) => {
                call.vm().discard_parked_execution(&execution);
                return Ok(Some(fail_handshake(
                    call,
                    socket_key,
                    "TrustManager.checkServerTrusted did not complete",
                )));
            }
            _ => {}
        }
    }
    if let Some(session) = call.io_net_mut().tls_sessions.get_mut(socket_key) {
        session.phase = TlsPhase::Established;
    }
    Ok(None)
}

fn auth_type(cipher_suite: &str) -> String {
    let Some(rest) = cipher_suite.strip_prefix("TLS_") else {
        return "UNKNOWN".to_owned();
    };
    match rest.split_once("_WITH_") {
        Some((exchange, _)) => exchange.to_owned(),
        None => "UNKNOWN".to_owned(),
    }
}

fn invoke_check_server_trusted(
    call: &FrameworkCall<'_>,
    manager: &DexValue,
    chain: DexValue,
    auth_type: DexValue,
) -> Result<DexExecutionResult> {
    let vm = call.vm();
    let Some(class_descriptor) = call.value_class_descriptor(manager) else {
        return Ok(DexExecutionResult::Void);
    };
    let method = DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: "checkServerTrusted".to_owned(),
        proto: DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                X509_CERTIFICATE_ARRAY.to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };
    let arguments = vec![manager.clone(), chain, auth_type];
    if let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)? {
        return vm.execute_method(None, &resolved, Some(&arguments), call.depth() + 1);
    }
    let invocation = DexInvocation {
        kind: DexInvokeKind::Virtual,
        method_index: 0,
        range: false,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::SmallVec::from_vec(arguments),
    };
    match vm.invoke_registered_framework_method(
        &method,
        Some(&invocation),
        call.depth() + 1,
        None,
    )? {
        Some(result) => Ok(result),
        None => Ok(errors::throw(
            call,
            SSL_HANDSHAKE_EXCEPTION,
            "TrustManager.checkServerTrusted was not found",
        )),
    }
}
