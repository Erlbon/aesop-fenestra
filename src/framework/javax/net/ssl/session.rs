use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::java::security::cert::{certificate_array, CERTIFICATE_ARRAY};
use crate::framework::state::NegotiatedSession;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

use super::values::{boolean, byte_array, field, string_value};
use super::SSL_PEER_UNVERIFIED_EXCEPTION;

pub(crate) const SSL_SESSION: &str = "Ljavax/net/ssl/SSLSession;";
pub(crate) const SSL_SESSION_IMPL: &str = "Ljavax/net/ssl/DefaultSSLSession;";
const SSL_SESSION_CONTEXT_IMPL: &str = "Ljavax/net/ssl/DefaultSSLSessionContext;";
pub(crate) const NULL_PROTOCOL: &str = "NONE";
pub(crate) const NULL_CIPHER_SUITE: &str = "SSL_NULL_WITH_NULL_NULL";

// cite: libcore SSLSession.java#getProtocol, getCipherSuite, getPeerCertificates, getLocalCertificates, getPeerHost, getPeerPort, isValid, getId, getCreationTime, getLastAccessedTime, invalidate
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: SSL_SESSION,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SESSION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/net/ssl/SSLSessionContext;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONTEXT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: SSL_SESSION_CONTEXT_IMPL,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljavax/net/ssl/SSLSessionContext;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONTEXT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: SSL_SESSION_IMPL,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[SSL_SESSION],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: SESSION_METHODS,
    },
];

const SESSION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getSessionContext",
        proto: "()Ljavax/net/ssl/SSLSessionContext;",
        handler: get_session_context,
    },
    MethodSpec {
        name: "getProtocol",
        proto: "()Ljava/lang/String;",
        handler: get_protocol,
    },
    MethodSpec {
        name: "getCipherSuite",
        proto: "()Ljava/lang/String;",
        handler: get_cipher_suite,
    },
    MethodSpec {
        name: "getPeerCertificates",
        proto: "()[Ljava/security/cert/Certificate;",
        handler: get_peer_certificates,
    },
    MethodSpec {
        name: "getLocalCertificates",
        proto: "()[Ljava/security/cert/Certificate;",
        handler: get_local_certificates,
    },
    MethodSpec {
        name: "getPeerHost",
        proto: "()Ljava/lang/String;",
        handler: get_peer_host,
    },
    MethodSpec {
        name: "getPeerPort",
        proto: "()I",
        handler: get_peer_port,
    },
    MethodSpec {
        name: "isValid",
        proto: "()Z",
        handler: is_valid,
    },
    MethodSpec {
        name: "getId",
        proto: "()[B",
        handler: get_id,
    },
    MethodSpec {
        name: "getCreationTime",
        proto: "()J",
        handler: get_creation_time,
    },
    MethodSpec {
        name: "invalidate",
        proto: "()V",
        handler: invalidate,
    },
];

fn protocol_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "protocol", "Ljava/lang/String;")
}

fn cipher_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "cipherSuite", "Ljava/lang/String;")
}

fn host_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "peerHost", "Ljava/lang/String;")
}

fn port_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "peerPort", "I")
}

fn chain_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "peerCertificates", CERTIFICATE_ARRAY)
}

fn valid_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "valid", "Z")
}

fn created_field() -> DexFieldId {
    field(SSL_SESSION_IMPL, "creationTime", "J")
}

pub(crate) fn new_session(
    call: &FrameworkCall<'_>,
    negotiated: Option<&NegotiatedSession>,
    host: &str,
    port: i32,
) -> DexValue {
    let session = call.alloc_object(SSL_SESSION_IMPL);
    let (protocol, cipher, chain, valid) = match negotiated {
        Some(negotiated) => (
            negotiated.protocol.as_str(),
            negotiated.cipher_suite.as_str(),
            negotiated.peer_chain.as_slice(),
            true,
        ),
        None => (NULL_PROTOCOL, NULL_CIPHER_SUITE, &[][..], false),
    };
    call.write_field(&session, &protocol_field(), string_value(protocol));
    call.write_field(&session, &cipher_field(), string_value(cipher));
    call.write_field(&session, &host_field(), string_value(host));
    call.write_field(&session, &port_field(), DexValue::Int(port));
    call.write_field(
        &session,
        &chain_field(),
        certificate_array(call, CERTIFICATE_ARRAY, chain),
    );
    call.write_field(&session, &valid_field(), DexValue::Int(i32::from(valid)));
    call.write_field(
        &session,
        &created_field(),
        DexValue::Long(call.vm().current_wall_clock_millis()),
    );
    session
}

fn read(call: &FrameworkCall<'_>, name: DexFieldId) -> Option<DexExecutionResult> {
    let receiver = call.arg(0)?;
    Some(DexExecutionResult::Value(
        call.read_field(receiver, &name).unwrap_or(DexValue::Null),
    ))
}

fn get_protocol(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read(call, protocol_field()))
}

fn get_cipher_suite(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read(call, cipher_field()))
}

// cite: libcore SSLSessionContext.java#setSessionTimeout, getSessionTimeout
const CONTEXT_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "setSessionTimeout",
        proto: "(I)V",
        handler: set_session_timeout,
    },
    MethodSpec {
        name: "getSessionTimeout",
        proto: "()I",
        handler: get_session_timeout,
    },
];

fn timeout_field() -> DexFieldId {
    field(SSL_SESSION_CONTEXT_IMPL, "sessionTimeout", "I")
}

fn set_session_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(seconds)]) = call.args() else {
        return Ok(None);
    };
    if *seconds < 0 {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "seconds < 0",
        )));
    }
    call.write_field(receiver, &timeout_field(), DexValue::Int(*seconds));
    Ok(Some(DexExecutionResult::Void))
}

fn get_session_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(match call.read_field(receiver, &timeout_field()) {
        Some(DexValue::Int(seconds)) => Some(DexExecutionResult::Int(seconds)),
        _ => None,
    })
}

// cite: libcore SSLSession.java#getSessionContext
fn get_session_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object(SSL_SESSION_CONTEXT_IMPL),
    )))
}

fn get_peer_host(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read(call, host_field()))
}

fn get_peer_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        match call.read_field(receiver, &port_field()) {
            Some(DexValue::Int(port)) => port,
            _ => -1,
        },
    )))
}

fn is_valid(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let valid = matches!(
        call.read_field(receiver, &valid_field()),
        Some(DexValue::Int(1))
    );
    Ok(boolean(valid))
}

fn invalidate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    call.write_field(receiver, &valid_field(), DexValue::Int(0));
    Ok(Some(DexExecutionResult::Void))
}

fn get_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(byte_array(call, &[]))))
}

fn get_creation_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(match call.read_field(receiver, &created_field()) {
        Some(DexValue::Long(millis)) => Some(DexExecutionResult::Value(DexValue::Long(millis))),
        _ => None,
    })
}

fn get_local_certificates(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn get_peer_certificates(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let chain = call.read_field(receiver, &chain_field());
    let empty = chain
        .as_ref()
        .and_then(|array| call.vm().array_len(array))
        .map_or(true, |length| length == 0);
    if empty {
        return Ok(Some(errors::throw(
            call,
            SSL_PEER_UNVERIFIED_EXCEPTION,
            "peer not authenticated",
        )));
    }
    Ok(chain.map(DexExecutionResult::Value))
}
