use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors::{self, ILLEGAL_ARGUMENT_EXCEPTION, SOCKET_EXCEPTION};
use crate::framework::state::{
    supported_cipher_suites, supported_protocols, TlsParams, TlsSession,
};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

use super::context::factory_trust;
use super::handshake::ensure_established;
use super::parameters::{read_parameters, write_parameters, ParameterValues, SSL_PARAMETERS};
use super::session::new_session;
use super::values::{boolean, read_string_array, string_array, string_value};

const SOCKET: &str = "Ljava/net/Socket;";
pub(crate) const SSL_SOCKET: &str = "Ljavax/net/ssl/SSLSocket;";
const SSL_SOCKET_IMPL: &str = "Ljavax/net/ssl/DefaultSSLSocket;";
const OFFERED_APPLICATION_PROTOCOLS: &[&str] = &["http/1.1"];

// cite: libcore SSLSocket.java#startHandshake, getSession, getSupportedProtocols, getEnabledProtocols, setEnabledProtocols, getSupportedCipherSuites, getEnabledCipherSuites, setEnabledCipherSuites, getSSLParameters, setSSLParameters, getUseClientMode, setUseClientMode, getApplicationProtocol
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: SSL_SOCKET,
        superclass: Some(SOCKET),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "startHandshake",
                proto: "()V",
                handler: start_handshake,
            },
            MethodSpec {
                name: "getSession",
                proto: "()Ljavax/net/ssl/SSLSession;",
                handler: get_session,
            },
            MethodSpec {
                name: "getSupportedProtocols",
                proto: "()[Ljava/lang/String;",
                handler: get_supported_protocols,
            },
            MethodSpec {
                name: "getEnabledProtocols",
                proto: "()[Ljava/lang/String;",
                handler: get_enabled_protocols,
            },
            MethodSpec {
                name: "setEnabledProtocols",
                proto: "([Ljava/lang/String;)V",
                handler: set_enabled_protocols,
            },
            MethodSpec {
                name: "getSupportedCipherSuites",
                proto: "()[Ljava/lang/String;",
                handler: get_supported_cipher_suites,
            },
            MethodSpec {
                name: "getEnabledCipherSuites",
                proto: "()[Ljava/lang/String;",
                handler: get_enabled_cipher_suites,
            },
            MethodSpec {
                name: "setEnabledCipherSuites",
                proto: "([Ljava/lang/String;)V",
                handler: set_enabled_cipher_suites,
            },
            MethodSpec {
                name: "getSSLParameters",
                proto: "()Ljavax/net/ssl/SSLParameters;",
                handler: get_ssl_parameters,
            },
            MethodSpec {
                name: "setSSLParameters",
                proto: "(Ljavax/net/ssl/SSLParameters;)V",
                handler: set_ssl_parameters,
            },
            MethodSpec {
                name: "getUseClientMode",
                proto: "()Z",
                handler: get_use_client_mode,
            },
            MethodSpec {
                name: "setUseClientMode",
                proto: "(Z)V",
                handler: set_use_client_mode,
            },
            MethodSpec {
                name: "getApplicationProtocol",
                proto: "()Ljava/lang/String;",
                handler: get_application_protocol,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: SSL_SOCKET_IMPL,
        superclass: Some(SSL_SOCKET),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/net/ssl/SSLSockets;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base SSLSockets.java#isSupportedSocket
            MethodSpec {
                name: "isSupportedSocket",
                proto: "(Ljavax/net/ssl/SSLSocket;)Z",
                handler: is_supported_socket,
            },
            // cite: frameworks-base SSLSockets.java#setUseSessionTickets
            MethodSpec {
                name: "setUseSessionTickets",
                proto: "(Ljavax/net/ssl/SSLSocket;Z)V",
                handler: set_use_session_tickets,
            },
        ],
    },
];

fn set_use_session_tickets(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match call.args() {
        Some([socket, DexValue::Int(1)])
            if call.value_class_descriptor(socket) == Some(SSL_SOCKET_IMPL) =>
        {
            Ok(Some(DexExecutionResult::Void))
        }
        _ => Ok(None),
    }
}

fn is_supported_socket(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(socket) = call.arg(0) else {
        return Ok(None);
    };
    let supported = call.value_class_descriptor(socket) == Some(SSL_SOCKET_IMPL);
    Ok(Some(DexExecutionResult::Int(i32::from(supported))))
}

// cite: libcore SSLSocketFactory.java#createSocket
pub(crate) fn layer_socket(
    call: &FrameworkCall<'_>,
    factory: &DexValue,
    plain: &DexValue,
    host: &str,
    port: i32,
) -> DexExecutionResult {
    let Some((trust, trust_manager)) = factory_trust(call, factory) else {
        return errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "SSLSocketFactory has no SSLContext",
        );
    };
    let plain_key = call.value_identity_key(plain);
    let (transport, options) = {
        let io_net = call.io_net();
        let transport = io_net.sockets.get(&plain_key).cloned();
        let options = io_net.socket_options.get(&plain_key).cloned();
        (transport, options)
    };
    let (Some(transport), Some(options)) = (transport, options) else {
        return errors::throw(call, SOCKET_EXCEPTION, "Socket is not connected");
    };
    if options.closed || !options.connected {
        return errors::throw(call, SOCKET_EXCEPTION, "Socket is not connected");
    }
    let secure = call.alloc_object(SSL_SOCKET_IMPL);
    let secure_key = call.value_identity_key(&secure);
    let mut session = TlsSession::new(transport.clone(), trust, host.to_owned(), port);
    session.trust_manager = trust_manager;
    session.params = TlsParams::default();
    session.params.server_name = Some(host.to_owned());
    let mut io_net = call.io_net_mut();
    io_net.sockets.insert(secure_key.clone(), transport);
    io_net.socket_options.insert(
        secure_key.clone(),
        crate::framework::state::SocketOptions {
            input_stream_ref: None,
            output_stream_ref: None,
            ..options
        },
    );
    io_net.tls_sessions.insert(secure_key, session);
    DexExecutionResult::Value(secure)
}

fn socket_key(call: &FrameworkCall<'_>) -> Option<String> {
    call.arg(0)
        .map(|receiver| call.value_identity_key(receiver))
}

fn offered_application_protocols(requested: &[String]) -> Vec<String> {
    requested
        .iter()
        .filter(|protocol| OFFERED_APPLICATION_PROTOCOLS.contains(&protocol.as_str()))
        .cloned()
        .collect()
}

fn start_handshake(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = socket_key(call) else {
        return Ok(None);
    };
    if !call.io_net().tls_sessions.contains_key(&key) {
        return Ok(Some(errors::throw(
            call,
            SOCKET_EXCEPTION,
            "Socket is closed",
        )));
    }
    Ok(Some(
        ensure_established(call, &key)?.unwrap_or(DexExecutionResult::Void),
    ))
}

// cite: libcore SSLSocket.java#getSession
fn get_session(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = socket_key(call) else {
        return Ok(None);
    };
    let cache_key = format!("ssl-session:{key}");
    if let Some(session) = call.io_net().pending_values.get(&cache_key).cloned() {
        return Ok(Some(DexExecutionResult::Value(session)));
    }
    if !call.io_net().tls_sessions.contains_key(&key) {
        return Ok(Some(DexExecutionResult::Value(new_session(
            call, None, "", -1,
        ))));
    }
    match ensure_established(call, &key)? {
        Some(DexExecutionResult::Parked(parked)) => {
            return Ok(Some(DexExecutionResult::Parked(parked)))
        }
        Some(_) => {
            let (host, port) = session_peer(call, &key);
            return Ok(Some(DexExecutionResult::Value(new_session(
                call, None, &host, port,
            ))));
        }
        None => {}
    }
    let (negotiated, host, port) = {
        let io_net = call.io_net();
        let Some(session) = io_net.tls_sessions.get(&key) else {
            return Ok(None);
        };
        (
            session.negotiated.clone(),
            session.host.clone(),
            session.port,
        )
    };
    let session = new_session(call, negotiated.as_ref(), &host, port);
    call.io_net_mut()
        .pending_values
        .insert(cache_key, session.clone());
    Ok(Some(DexExecutionResult::Value(session)))
}

fn session_peer(call: &FrameworkCall<'_>, key: &str) -> (String, i32) {
    call.io_net()
        .tls_sessions
        .get(key)
        .map_or((String::new(), -1), |session| {
            (session.host.clone(), session.port)
        })
}

fn get_supported_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_array(
        call,
        &supported_protocols(),
    ))))
}

fn get_supported_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_array(
        call,
        &supported_cipher_suites(),
    ))))
}

fn params_of(call: &FrameworkCall<'_>, key: &str) -> Option<TlsParams> {
    call.io_net()
        .tls_sessions
        .get(key)
        .map(|session| session.params.clone())
}

fn get_enabled_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(params) = socket_key(call).and_then(|key| params_of(call, &key)) else {
        return Ok(None);
    };
    let enabled = params.protocols.unwrap_or_else(supported_protocols);
    Ok(Some(DexExecutionResult::Value(string_array(
        call, &enabled,
    ))))
}

fn get_enabled_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(params) = socket_key(call).and_then(|key| params_of(call, &key)) else {
        return Ok(None);
    };
    let enabled = params.cipher_suites.unwrap_or_else(supported_cipher_suites);
    Ok(Some(DexExecutionResult::Value(string_array(
        call, &enabled,
    ))))
}

// cite: libcore SSLSocket.java#setEnabledProtocols
fn validate(
    call: &FrameworkCall<'_>,
    requested: &[String],
    supported: &[String],
    label: &str,
) -> Option<DexExecutionResult> {
    requested
        .iter()
        .find(|name| !supported.contains(name))
        .map(|name| {
            errors::throw(
                call,
                ILLEGAL_ARGUMENT_EXCEPTION,
                &format!("{label} {name} is not supported"),
            )
        })
}

fn set_enabled_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(key), Some(array)) = (socket_key(call), call.arg(1)) else {
        return Ok(None);
    };
    let Some(requested) = read_string_array(call, array) else {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "protocols == null",
        )));
    };
    if let Some(exit) = validate(call, &requested, &supported_protocols(), "Protocol") {
        return Ok(Some(exit));
    }
    if let Some(session) = call.io_net_mut().tls_sessions.get_mut(&key) {
        session.params.protocols = Some(requested);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_enabled_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(key), Some(array)) = (socket_key(call), call.arg(1)) else {
        return Ok(None);
    };
    let Some(requested) = read_string_array(call, array) else {
        return Ok(Some(errors::throw(
            call,
            ILLEGAL_ARGUMENT_EXCEPTION,
            "cipherSuites == null",
        )));
    };
    if let Some(exit) = validate(
        call,
        &requested,
        &supported_cipher_suites(),
        "Unsupported cipher suite:",
    ) {
        return Ok(Some(exit));
    }
    if let Some(session) = call.io_net_mut().tls_sessions.get_mut(&key) {
        session.params.cipher_suites = Some(requested);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore SSLSocket.java#getSSLParameters
fn get_ssl_parameters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(params) = socket_key(call).and_then(|key| params_of(call, &key)) else {
        return Ok(None);
    };
    let parameters = call.alloc_object(SSL_PARAMETERS);
    let values = ParameterValues {
        cipher_suites: Some(params.cipher_suites.unwrap_or_else(supported_cipher_suites)),
        protocols: Some(params.protocols.unwrap_or_else(supported_protocols)),
        endpoint_identification: params.endpoint_identification,
        application_protocols: params.application_protocols,
    };
    write_parameters(call, &parameters, &values);
    Ok(Some(DexExecutionResult::Value(parameters)))
}

// cite: libcore SSLSocket.java#setSSLParameters
fn set_ssl_parameters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(key), Some(parameters)) = (socket_key(call), call.arg(1)) else {
        return Ok(None);
    };
    let values = read_parameters(call, parameters);
    if let Some(suites) = &values.cipher_suites {
        if let Some(exit) = validate(
            call,
            suites,
            &supported_cipher_suites(),
            "Unsupported cipher suite:",
        ) {
            return Ok(Some(exit));
        }
    }
    if let Some(protocols) = &values.protocols {
        if let Some(exit) = validate(call, protocols, &supported_protocols(), "Protocol") {
            return Ok(Some(exit));
        }
    }
    if let Some(session) = call.io_net_mut().tls_sessions.get_mut(&key) {
        if values.cipher_suites.is_some() {
            session.params.cipher_suites = values.cipher_suites;
        }
        if values.protocols.is_some() {
            session.params.protocols = values.protocols;
        }
        session.params.endpoint_identification = values.endpoint_identification;
        session.params.application_protocols =
            offered_application_protocols(&values.application_protocols);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_use_client_mode(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(boolean(true))
}

fn set_use_client_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match call.arg(1) {
        Some(DexValue::Int(1)) => Ok(Some(DexExecutionResult::Void)),
        _ => Ok(None),
    }
}

fn get_application_protocol(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = socket_key(call) else {
        return Ok(None);
    };
    let negotiated = call
        .io_net()
        .tls_sessions
        .get(&key)
        .and_then(|session| session.negotiated.clone());
    let protocol = negotiated.and_then(|negotiated| negotiated.application_protocol);
    Ok(Some(DexExecutionResult::Value(match protocol {
        Some(protocol) => string_value(&protocol),
        None => string_value(""),
    })))
}
