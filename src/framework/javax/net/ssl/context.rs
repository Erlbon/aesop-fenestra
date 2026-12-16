use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::socket::connect_host_port;
use crate::framework::java::net::{errors, inet};
use crate::framework::java::security::NO_SUCH_ALGORITHM_EXCEPTION;
use crate::framework::javax::net::{finish_pending_socket, pending_socket};
use crate::framework::state::{supported_cipher_suites, SslContextState, TrustAnchors, TrustMode};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

use super::socket::layer_socket;
use super::trust::{is_default_trust_manager, trust_anchors_of, X509_TRUST_MANAGER};
use super::values::{field, is_null_reference, string_array, string_value, text_of};

pub(crate) const SSL_CONTEXT: &str = "Ljavax/net/ssl/SSLContext;";
pub(crate) const SSL_SOCKET_FACTORY: &str = "Ljavax/net/ssl/SSLSocketFactory;";
const SSL_SOCKET_FACTORY_IMPL: &str = "Ljavax/net/ssl/DefaultSSLSocketFactory;";
const SOCKET_FACTORY: &str = "Ljavax/net/SocketFactory;";
const PROTOCOLS: &[&str] = &[
    "TLS", "TLSv1", "TLSv1.1", "TLSv1.2", "TLSv1.3", "SSL", "Default",
];

// cite: libcore SSLContext.java#getInstance, getDefault, init, getSocketFactory, getProtocol
// cite: libcore SSLSocketFactory.java#getDefault, createSocket, getDefaultCipherSuites, getSupportedCipherSuites
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: SSL_CONTEXT,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/lang/String;)Ljavax/net/ssl/SSLContext;",
                handler: context_get_instance,
            },
            MethodSpec {
                name: "getDefault",
                proto: "()Ljavax/net/ssl/SSLContext;",
                handler: context_get_default,
            },
            MethodSpec {
                name: "init",
                proto: "([Ljavax/net/ssl/KeyManager;[Ljavax/net/ssl/TrustManager;Ljava/security/SecureRandom;)V",
                handler: context_init,
            },
            MethodSpec {
                name: "getSocketFactory",
                proto: "()Ljavax/net/ssl/SSLSocketFactory;",
                handler: context_get_socket_factory,
            },
            MethodSpec {
                name: "getProtocol",
                proto: "()Ljava/lang/String;",
                handler: context_get_protocol,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: SSL_SOCKET_FACTORY,
        superclass: Some(SOCKET_FACTORY),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: factory_init,
            },
            MethodSpec {
                name: "getDefault",
                proto: "()Ljavax/net/SocketFactory;",
                handler: factory_get_default,
            },
            MethodSpec {
                name: "createSocket",
                proto: "(Ljava/net/Socket;Ljava/lang/String;IZ)Ljava/net/Socket;",
                handler: factory_create_layered,
            },
            MethodSpec {
                name: "createSocket",
                proto: "(Ljava/lang/String;I)Ljava/net/Socket;",
                handler: factory_create_host_port,
            },
            MethodSpec {
                name: "createSocket",
                proto: "(Ljava/net/InetAddress;I)Ljava/net/Socket;",
                handler: factory_create_address_port,
            },
            MethodSpec {
                name: "getDefaultCipherSuites",
                proto: "()[Ljava/lang/String;",
                handler: factory_cipher_suites,
            },
            MethodSpec {
                name: "getSupportedCipherSuites",
                proto: "()[Ljava/lang/String;",
                handler: factory_cipher_suites,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: SSL_SOCKET_FACTORY_IMPL,
        superclass: Some(SSL_SOCKET_FACTORY),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn context_field() -> DexFieldId {
    field(SSL_SOCKET_FACTORY_IMPL, "context", SSL_CONTEXT)
}

fn new_context(call: &FrameworkCall<'_>, protocol: &str, initialized: bool) -> DexValue {
    let context = call.alloc_object(SSL_CONTEXT);
    let key = call.value_identity_key(&context);
    call.io_net_mut().ssl_contexts.insert(
        key,
        SslContextState {
            protocol: protocol.to_owned(),
            initialized,
            trust_manager: None,
        },
    );
    context
}

fn context_get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(protocol) = call.arg(0).and_then(|value| text_of(call, value)) else {
        return Ok(None);
    };
    if !PROTOCOLS.contains(&protocol.as_str()) {
        return Ok(Some(errors::throw(
            call,
            NO_SUCH_ALGORITHM_EXCEPTION,
            &format!("{protocol} SSLContext not available"),
        )));
    }
    let initialized = protocol == "Default";
    Ok(Some(DexExecutionResult::Value(new_context(
        call,
        &protocol,
        initialized,
    ))))
}

fn context_get_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(new_context(
        call, "Default", true,
    ))))
}

fn context_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(key_managers), Some(trust_managers)) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    if !is_null_reference(key_managers) {
        return Ok(None);
    }
    let mut trust_manager = None;
    if !is_null_reference(trust_managers) {
        let managers = call.vm().array_to_vec(trust_managers).unwrap_or_default();
        for manager in managers {
            let implements = call
                .vm()
                .class_interface_descriptors(call.value_class_descriptor(&manager).unwrap_or(""))
                .iter()
                .any(|descriptor| descriptor == X509_TRUST_MANAGER);
            if implements || is_default_trust_manager(call, &manager) {
                trust_manager = Some(manager);
                break;
            }
        }
        if trust_manager.is_none() {
            return Ok(None);
        }
    }
    let key = call.value_identity_key(receiver);
    let mut io_net = call.io_net_mut();
    let Some(state) = io_net.ssl_contexts.get_mut(&key) else {
        return Ok(None);
    };
    state.initialized = true;
    state.trust_manager = trust_manager;
    Ok(Some(DexExecutionResult::Void))
}

fn context_get_socket_factory(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let initialized = call
        .io_net()
        .ssl_contexts
        .get(&key)
        .is_some_and(|state| state.initialized);
    if !initialized {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/IllegalStateException;",
            "SSLContext is not initialized.",
        )));
    }
    let factory = call.alloc_object(SSL_SOCKET_FACTORY_IMPL);
    call.write_field(&factory, &context_field(), receiver.clone());
    Ok(Some(DexExecutionResult::Value(factory)))
}

fn context_get_protocol(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let protocol = call
        .io_net()
        .ssl_contexts
        .get(&key)
        .map(|state| state.protocol.clone());
    Ok(protocol.map(|protocol| DexExecutionResult::Value(string_value(&protocol))))
}

fn factory_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn factory_get_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let context = new_context(call, "Default", true);
    let factory = call.alloc_object(SSL_SOCKET_FACTORY_IMPL);
    call.write_field(&factory, &context_field(), context);
    Ok(Some(DexExecutionResult::Value(factory)))
}

pub(crate) fn factory_trust(
    call: &FrameworkCall<'_>,
    factory: &DexValue,
) -> Option<(TrustMode, Option<DexValue>)> {
    let context = call.read_field(factory, &context_field())?;
    let key = call.value_identity_key(&context);
    let manager = call.io_net().ssl_contexts.get(&key)?.trust_manager.clone();
    Some(match manager {
        Some(manager) if !is_default_trust_manager(call, &manager) => {
            (TrustMode::Recorded, Some(manager))
        }
        Some(manager) => (TrustMode::Native(trust_anchors_of(call, &manager)), None),
        None => (TrustMode::Native(TrustAnchors::Bundled), None),
    })
}

fn factory_create_layered(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(factory), Some(socket), Some(host), Some(DexValue::Int(port))) =
        (call.arg(0), call.arg(1), call.arg(2), call.arg(3))
    else {
        return Ok(None);
    };
    let Some(host) = text_of(call, host) else {
        return Ok(None);
    };
    Ok(Some(layer_socket(call, factory, socket, &host, *port)))
}

fn factory_create_host_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(factory), Some(DexValue::String(host)), Some(DexValue::Int(port))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let (key, socket) = pending_socket(call, &format!("tls:{host}:{port}"));
    let outcome = connect_host_port(call, &socket, host, *port)?;
    let outcome = finish_pending_socket(call, &key, socket, outcome);
    Ok(finish_layering(call, factory, outcome, host, *port))
}

fn factory_create_address_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(factory), Some(address), Some(DexValue::Int(port))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let Some(ip) = inet::inet_address_ip(call, address) else {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "address == null",
        )));
    };
    let literal = Rc::<str>::from(ip.to_string());
    let (key, socket) = pending_socket(call, &format!("tls:{literal}:{port}"));
    let outcome = connect_host_port(call, &socket, &literal, *port)?;
    let outcome = finish_pending_socket(call, &key, socket, outcome);
    Ok(finish_layering(call, factory, outcome, &literal, *port))
}

fn finish_layering(
    call: &FrameworkCall<'_>,
    factory: &DexValue,
    outcome: Option<DexExecutionResult>,
    host: &str,
    port: i32,
) -> Option<DexExecutionResult> {
    match outcome? {
        DexExecutionResult::Value(plain) => Some(layer_socket(call, factory, &plain, host, port)),
        other => Some(other),
    }
}

fn factory_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_array(
        call,
        &supported_cipher_suites(),
    ))))
}
