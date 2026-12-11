pub(crate) mod context;
pub(crate) mod handshake;
pub(crate) mod parameters;
pub(crate) mod session;
pub(crate) mod socket;
pub(crate) mod trust;
pub(crate) mod values;

use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::{FrameworkClassSpec, ACC_PUBLIC};

pub(crate) const SSL_EXCEPTION: &str = "Ljavax/net/ssl/SSLException;";
pub(crate) const SSL_HANDSHAKE_EXCEPTION: &str = "Ljavax/net/ssl/SSLHandshakeException;";
pub(crate) const SSL_PEER_UNVERIFIED_EXCEPTION: &str = "Ljavax/net/ssl/SSLPeerUnverifiedException;";

const fn exception_class(descriptor: &'static str, superclass: &'static str) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    }
}

// cite: libcore SSLException.java#SSLException
// cite: libcore SSLHandshakeException.java#SSLHandshakeException
// cite: libcore SSLPeerUnverifiedException.java#SSLPeerUnverifiedException
// cite: libcore SSLProtocolException.java#SSLProtocolException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    exception_class(SSL_EXCEPTION, "Ljava/io/IOException;"),
    exception_class(SSL_HANDSHAKE_EXCEPTION, SSL_EXCEPTION),
    exception_class(SSL_PEER_UNVERIFIED_EXCEPTION, SSL_EXCEPTION),
    exception_class("Ljavax/net/ssl/SSLProtocolException;", SSL_EXCEPTION),
];
