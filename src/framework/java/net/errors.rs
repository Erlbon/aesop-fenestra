use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::{FrameworkCall, FrameworkClassSpec, ACC_PUBLIC};

pub(crate) const SOCKET_EXCEPTION: &str = "Ljava/net/SocketException;";
pub(crate) const CONNECT_EXCEPTION: &str = "Ljava/net/ConnectException;";
pub(crate) const UNKNOWN_HOST_EXCEPTION: &str = "Ljava/net/UnknownHostException;";
pub(crate) const SOCKET_TIMEOUT_EXCEPTION: &str = "Ljava/net/SocketTimeoutException;";
pub(crate) const IO_EXCEPTION: &str = "Ljava/io/IOException;";
pub(crate) const PROTOCOL_EXCEPTION: &str = "Ljava/net/ProtocolException;";
pub(crate) const MALFORMED_URL_EXCEPTION: &str = "Ljava/net/MalformedURLException;";
pub(crate) const ILLEGAL_ARGUMENT_EXCEPTION: &str = "Ljava/lang/IllegalArgumentException;";

// cite: libcore SocketException.java#SocketException
// cite: libcore ConnectException.java#ConnectException
// cite: libcore NoRouteToHostException.java#NoRouteToHostException
// cite: libcore UnknownHostException.java#UnknownHostException
// cite: libcore InterruptedIOException.java#InterruptedIOException
// cite: libcore SocketTimeoutException.java#SocketTimeoutException
// cite: libcore ProtocolException.java#ProtocolException
// cite: libcore MalformedURLException.java#MalformedURLException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    exception_class(SOCKET_EXCEPTION, IO_EXCEPTION),
    exception_class(CONNECT_EXCEPTION, SOCKET_EXCEPTION),
    exception_class("Ljava/net/NoRouteToHostException;", SOCKET_EXCEPTION),
    exception_class(UNKNOWN_HOST_EXCEPTION, IO_EXCEPTION),
    exception_class("Ljava/io/InterruptedIOException;", IO_EXCEPTION),
    exception_class(PROTOCOL_EXCEPTION, IO_EXCEPTION),
    exception_class(MALFORMED_URL_EXCEPTION, IO_EXCEPTION),
    exception_class(SOCKET_TIMEOUT_EXCEPTION, "Ljava/io/InterruptedIOException;"),
];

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

pub(crate) fn detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}

pub(crate) fn throw(
    call: &FrameworkCall<'_>,
    class_descriptor: &str,
    message: &str,
) -> DexExecutionResult {
    let exception = call.alloc_object(class_descriptor);
    call.write_field(
        &exception,
        &detail_message_field(),
        DexValue::String(Rc::from(message)),
    );
    DexExecutionResult::Throw(exception)
}
