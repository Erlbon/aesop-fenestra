pub(crate) mod errors;
pub(crate) mod host_wait;
pub(crate) mod http_exchange;
pub(crate) mod inet;
pub(crate) mod proxy;
pub(crate) mod socket;
pub(crate) mod socket_io;
mod url_resolve;

use std::net::TcpListener;
use std::rc::Rc;
use std::time::Duration;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::net::security_config::NetworkSecurityConfig;
use crate::framework::state::InputStreamState;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

use host_wait::{drive, Attempt, Driven};
use http_exchange::{HeadStep, HttpExchange, HttpHead, HttpRequest};
use url_resolve::resolve_url;

const CONNECTION_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "setConnectTimeout",
        proto: "(I)V",
        handler: set_connect_timeout,
    },
    MethodSpec {
        name: "setReadTimeout",
        proto: "(I)V",
        handler: set_read_timeout,
    },
    MethodSpec {
        name: "setRequestProperty",
        proto: "(Ljava/lang/String;Ljava/lang/String;)V",
        handler: set_request_property,
    },
    // cite: libcore URLConnection.java#addRequestProperty, setRequestProperty
    MethodSpec {
        name: "addRequestProperty",
        proto: "(Ljava/lang/String;Ljava/lang/String;)V",
        handler: add_request_property,
    },
    // cite: libcore HttpURLConnection.java#setRequestMethod, getResponseCode, getErrorStream
    MethodSpec {
        name: "setRequestMethod",
        proto: "(Ljava/lang/String;)V",
        handler: set_request_method,
    },
    MethodSpec {
        name: "getResponseCode",
        proto: "()I",
        handler: get_response_code,
    },
    MethodSpec {
        name: "getErrorStream",
        proto: "()Ljava/io/InputStream;",
        handler: get_error_stream,
    },
    MethodSpec {
        name: "connect",
        proto: "()V",
        handler: connect,
    },
    MethodSpec {
        name: "getInputStream",
        proto: "()Ljava/io/InputStream;",
        handler: get_input_stream,
    },
    // cite: libcore URLConnection.java#setUseCaches, getUseCaches
    MethodSpec {
        name: "setUseCaches",
        proto: "(Z)V",
        handler: set_use_caches,
    },
    MethodSpec {
        name: "getUseCaches",
        proto: "()Z",
        handler: get_use_caches,
    },
    // cite: libcore URLConnection.java#setDoOutput, getOutputStream
    MethodSpec {
        name: "setDoOutput",
        proto: "(Z)V",
        handler: set_do_output,
    },
    MethodSpec {
        name: "getOutputStream",
        proto: "()Ljava/io/OutputStream;",
        handler: get_output_stream,
    },
    MethodSpec {
        name: "disconnect",
        proto: "()V",
        handler: disconnect,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/net/URL;)V",
        handler: connection_init,
    },
    MethodSpec {
        name: "setInstanceFollowRedirects",
        proto: "(Z)V",
        handler: set_instance_follow_redirects,
    },
    MethodSpec {
        name: "getResponseMessage",
        proto: "()Ljava/lang/String;",
        handler: get_response_message,
    },
    MethodSpec {
        name: "getHeaderField",
        proto: "(Ljava/lang/String;)Ljava/lang/String;",
        handler: get_header_field,
    },
    MethodSpec {
        name: "getHeaderFields",
        proto: "()Ljava/util/Map;",
        handler: get_header_fields,
    },
    MethodSpec {
        name: "getContentType",
        proto: "()Ljava/lang/String;",
        handler: get_content_type,
    },
    MethodSpec {
        name: "getRequestMethod",
        proto: "()Ljava/lang/String;",
        handler: get_request_method,
    },
    MethodSpec {
        name: "getDoOutput",
        proto: "()Z",
        handler: get_do_output,
    },
    MethodSpec {
        name: "getContentLength",
        proto: "()I",
        handler: get_content_length,
    },
    MethodSpec {
        name: "getURL",
        proto: "()Ljava/net/URL;",
        handler: get_url,
    },
];

// cite: libcore URI.java#URI
// cite: libcore URL.java#URL
// cite: libcore URLEncoder.java#URLEncoder
// cite: libcore ServerSocket.java#ServerSocket, setSoTimeout, getLocalPort, accept, close
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/net/ServerSocket;",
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
                proto: "(I)V",
                handler: server_socket_init_port,
            },
            MethodSpec {
                name: "<init>",
                proto: "(IILjava/net/InetAddress;)V",
                handler: server_socket_init_port_backlog_addr,
            },
            MethodSpec {
                name: "setSoTimeout",
                proto: "(I)V",
                handler: server_socket_set_so_timeout,
            },
            MethodSpec {
                name: "getLocalPort",
                proto: "()I",
                handler: server_socket_get_local_port,
            },
            MethodSpec {
                name: "accept",
                proto: "()Ljava/net/Socket;",
                handler: server_socket_accept,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: server_socket_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/URI;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Comparable;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore URI.java#URI
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: uri_init,
            },
            // cite: libcore URI.java#getHost, parseAuthority, parseServer
            MethodSpec {
                name: "getHost",
                proto: "()Ljava/lang/String;",
                handler: uri_get_host,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/URL;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore URL.java#URL
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: url_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/net/URL;Ljava/lang/String;)V",
                handler: url_init_in_context,
            },
            // cite: libcore URL.java#getProtocol
            MethodSpec {
                name: "getProtocol",
                proto: "()Ljava/lang/String;",
                handler: url_get_protocol,
            },
            // cite: libcore URL.java#toString, toExternalForm
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: url_to_string,
            },
            // cite: libcore URL.java#openConnection
            MethodSpec {
                name: "openConnection",
                proto: "()Ljava/net/URLConnection;",
                handler: url_open_connection,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/URLConnection;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONNECTION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/HttpURLConnection;",
        superclass: Some("Ljava/net/URLConnection;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONNECTION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/net/ssl/HttpsURLConnection;",
        superclass: Some("Ljava/net/HttpURLConnection;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CONNECTION_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/URLEncoder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore URLEncoder.java#encode, dontNeedEncoding
            MethodSpec {
                name: "encode",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                handler: url_encoder_encode,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/net/IDN;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore IDN.java#toASCII
            MethodSpec {
                name: "toASCII",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: idn_to_ascii,
            },
            MethodSpec {
                name: "toASCII",
                proto: "(Ljava/lang/String;I)Ljava/lang/String;",
                handler: idn_to_ascii,
            },
        ],
    },
];

fn uri_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(value)) = call.arg(1) else {
        return Ok(None);
    };
    if !call.write_field(
        receiver,
        &uri_string_field(),
        DexValue::String(value.clone()),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn uri_get_host(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(value)) = call.read_field(receiver, &uri_string_field()) else {
        return Ok(None);
    };
    let result = match uri_host_from_string(&value) {
        Some(host) => DexValue::String(Rc::from(host)),
        None => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(result)))
}

fn url_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(value)) = call.arg(1) else {
        return Ok(None);
    };
    if !call.write_field(receiver, &url_spec_field(), DexValue::String(value.clone())) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore URL.java#URL
fn url_init_in_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, DexValue::String(spec)]) = call.args() else {
        return Ok(None);
    };
    let context = match call.read_field(context, &url_spec_field()) {
        Some(DexValue::String(context)) => context.to_string(),
        _ => String::new(),
    };
    let Some(resolved) = resolve_url(&context, spec) else {
        return Ok(Some(errors::throw(
            call,
            errors::MALFORMED_URL_EXCEPTION,
            &format!("no protocol: {spec}"),
        )));
    };
    call.write_field(receiver, &url_spec_field(), string_value(&resolved));
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore URL.java#getProtocol
fn url_get_protocol(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(spec)) = call
        .arg(0)
        .and_then(|url| call.read_field(url, &url_spec_field()))
    else {
        return Ok(None);
    };
    let protocol = spec
        .split_once(':')
        .map(|(protocol, _)| protocol.to_ascii_lowercase());
    Ok(Some(nullable_string(protocol.as_deref())))
}

fn url_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .arg(0)
        .and_then(|url| call.read_field(url, &url_spec_field()))
        .map(DexExecutionResult::Value))
}

fn url_open_connection(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(url) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(spec)) = call.read_field(url, &url_spec_field()) else {
        return Ok(None);
    };
    let connection = call.alloc_object("Ljava/net/HttpURLConnection;");
    call.write_field(&connection, &connection_url_field(), DexValue::String(spec));
    Ok(Some(DexExecutionResult::Value(connection)))
}

fn set_connect_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = call.arg(1) else {
        return Ok(None);
    };
    if !call.write_field(
        connection,
        &connection_connect_timeout_field(),
        DexValue::Int(*value),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_read_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Int(value)) = call.arg(1) else {
        return Ok(None);
    };
    if !call.write_field(
        connection,
        &connection_read_timeout_field(),
        DexValue::Int(*value),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_request_property(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store_request_property(call, false)
}

fn add_request_property(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store_request_property(call, true)
}

fn store_request_property(
    call: &mut FrameworkCall<'_>,
    keep_existing: bool,
) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(name)) = call.arg(1) else {
        return Ok(None);
    };
    let Some(DexValue::String(value)) = call.arg(2) else {
        return Ok(None);
    };
    let mut properties = match call.read_field(connection, &connection_request_properties_field()) {
        Some(DexValue::String(existing)) => existing
            .lines()
            .filter(|line| {
                keep_existing
                    || line
                        .split_once(':')
                        .is_none_or(|(key, _)| !key.eq_ignore_ascii_case(name))
            })
            .map(str::to_owned)
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    properties.push(format!("{name}:{value}"));
    if !call.write_field(
        connection,
        &connection_request_properties_field(),
        DexValue::String(Rc::from(properties.join("\n"))),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn set_request_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(method)) = call.arg(1) else {
        return Ok(None);
    };
    call.write_field(
        connection,
        &connection_request_method_field(),
        DexValue::String(method.clone()),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn set_use_caches(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([connection, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    if !call.write_field(
        connection,
        &connection_use_caches_field(),
        DexValue::Int(*value),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_use_caches(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(
        match call.read_field(connection, &connection_use_caches_field()) {
            Some(DexValue::Int(value)) => DexExecutionResult::Int(value),
            _ => DexExecutionResult::Int(1),
        },
    ))
}

fn set_do_output(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([connection, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    if !call.write_field(
        connection,
        &connection_do_output_field(),
        DexValue::Int(*value),
    ) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_output_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if call.read_field(connection, &connection_do_output_field()) != Some(DexValue::Int(1)) {
        let exception = call.alloc_object("Ljava/net/ProtocolException;");
        return Ok(Some(DexExecutionResult::Throw(exception)));
    }
    if let Some(stream) = call.read_field(connection, &connection_request_stream_field()) {
        return Ok(Some(DexExecutionResult::Value(stream)));
    }
    let stream = call.alloc_object("Ljava/io/ByteArrayOutputStream;");
    let key = call.value_identity_key(&stream);
    call.io_net_mut()
        .byte_array_output_streams
        .insert(key, Vec::new());
    call.write_field(
        connection,
        &connection_request_stream_field(),
        stream.clone(),
    );
    Ok(Some(DexExecutionResult::Value(stream)))
}

fn get_response_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    with_response_head(call, |head| DexExecutionResult::Int(head.status_code))
}

// cite: libcore HttpURLConnection.java#getInputStream, getErrorStream
fn http_error(call: &FrameworkCall<'_>, status_code: i32) -> DexExecutionResult {
    let descriptor = if status_code == 404 || status_code == 410 {
        "Ljava/io/FileNotFoundException;"
    } else {
        errors::IO_EXCEPTION
    };
    errors::throw(
        call,
        descriptor,
        &format!("Server returned HTTP response code: {status_code}"),
    )
}

fn get_error_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let stream = call.read_field(connection, &connection_response_stream_field());
    let failed = received_head(call, connection).is_some_and(|head| head.status_code >= 400);
    Ok(Some(DexExecutionResult::Value(match stream {
        Some(stream) if failed => stream,
        _ => DexValue::Null,
    })))
}

fn connect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    with_response_head(call, |_| DexExecutionResult::Void)
}

fn disconnect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if let Some(stream) = call.read_field(connection, &connection_response_stream_field()) {
        let key = call.value_identity_key(&stream);
        if let Some(exchange) = call.io_net_mut().http_exchanges.get_mut(&key) {
            exchange.close();
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_input_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let stream = match await_response(call)? {
        None => return Ok(None),
        Some(Err(exit)) => return Ok(Some(exit)),
        Some(Ok(stream)) => stream,
    };
    let status_code = call
        .arg(0)
        .and_then(|connection| received_head(call, connection))
        .map(|head| head.status_code);
    Ok(Some(match status_code {
        Some(code) if code >= 400 => http_error(call, code),
        _ => DexExecutionResult::Value(stream),
    }))
}

// cite: libcore HttpURLConnection.java#getResponseMessage
fn get_response_message(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    with_response_head(call, |head| nullable_string(head.message()))
}

// cite: libcore URLConnection.java#getHeaderField
fn get_header_field(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(name)) = call.arg(1).cloned() else {
        return Ok(None);
    };
    header_field(call, &name)
}

// cite: libcore URLConnection.java#getContentType
fn get_content_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    header_field(call, "content-type")
}

fn header_field(call: &FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    Ok(match await_response(call)? {
        None => None,
        Some(Err(DexExecutionResult::Throw(_))) => Some(nullable_string(None)),
        Some(Err(exit)) => Some(exit),
        Some(Ok(_)) => call
            .arg(0)
            .and_then(|connection| received_head(call, connection))
            .map(|head| nullable_string(head.field(name))),
    })
}

// cite: libcore URLConnection.java#getContentLength, getContentLengthLong, getHeaderFieldLong
fn get_content_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(match header_field(call, "content-length")? {
        Some(DexExecutionResult::Value(DexValue::String(length))) => {
            Some(DexExecutionResult::Int(length.parse().unwrap_or(-1)))
        }
        Some(DexExecutionResult::Value(_)) => Some(DexExecutionResult::Int(-1)),
        exit => exit,
    })
}

// cite: libcore HttpURLConnection.java#getRequestMethod
fn get_request_method(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let method = call
        .read_field(connection, &connection_request_method_field())
        .unwrap_or_else(|| string_value("GET"));
    Ok(Some(DexExecutionResult::Value(method)))
}

// cite: libcore URLConnection.java#getDoOutput
fn get_do_output(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let do_output = call.read_field(connection, &connection_do_output_field());
    Ok(Some(DexExecutionResult::Int(i32::from(
        do_output == Some(DexValue::Int(1)),
    ))))
}

// cite: libcore URLConnection.java#getHeaderFields
fn get_header_fields(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let mut groups: Vec<(DexValue, Vec<DexValue>)> = Vec::new();
    match await_response(call)? {
        None => return Ok(None),
        Some(Err(DexExecutionResult::Throw(_))) => {}
        Some(Err(exit)) => return Ok(Some(exit)),
        Some(Ok(_)) => {
            let Some(head) = call
                .arg(0)
                .and_then(|connection| received_head(call, connection))
            else {
                return Ok(None);
            };
            groups.push((DexValue::Null, vec![string_value(&head.status_line)]));
            for (name, value) in &head.fields {
                let name = string_value(name);
                let value = string_value(value);
                match groups.iter_mut().find(|(key, _)| *key == name) {
                    Some((_, values)) => values.push(value),
                    None => groups.push((name, vec![value])),
                }
            }
        }
    }
    let map = call.alloc_object("Ljava/util/HashMap;");
    let mut entries = crate::framework::state::OrderedEntries::default();
    for (name, values) in groups {
        let values = crate::framework::javax::net::ssl::values::array_list(call, values);
        entries.insert(call.value_identity_key(&name), (name, values));
    }
    let map_key = call.value_identity_key(&map);
    call.collections_mut().map_entries.insert(map_key, entries);
    Ok(Some(DexExecutionResult::Value(map)))
}

// cite: libcore URLConnection.java#getURL
fn get_url(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let Some(spec) = call.read_field(connection, &connection_url_field()) else {
        return Ok(None);
    };
    let url = call.alloc_object("Ljava/net/URL;");
    call.write_field(&url, &url_spec_field(), spec);
    Ok(Some(DexExecutionResult::Value(url)))
}

// cite: libcore HttpURLConnection.java#HttpURLConnection
fn connection_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([connection, url]) = call.args() else {
        return Ok(None);
    };
    if let Some(spec) = call.read_field(url, &url_spec_field()) {
        call.write_field(connection, &connection_url_field(), spec);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore HttpURLConnection.java#setInstanceFollowRedirects
fn set_instance_follow_redirects(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([connection, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        connection,
        &connection_follow_redirects_field(),
        DexValue::Int(*value),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn string_value(text: &str) -> DexValue {
    DexValue::String(Rc::from(text))
}

fn nullable_string(text: Option<&str>) -> DexExecutionResult {
    DexExecutionResult::Value(text.map_or(DexValue::Null, string_value))
}

fn with_response_head(
    call: &FrameworkCall<'_>,
    read: impl FnOnce(&HttpHead) -> DexExecutionResult,
) -> Result<Option<DexExecutionResult>> {
    Ok(match await_response(call)? {
        None => None,
        Some(Err(exit)) => Some(exit),
        Some(Ok(_)) => call
            .arg(0)
            .and_then(|connection| received_head(call, connection))
            .map(|head| read(&head)),
    })
}

fn received_head(call: &FrameworkCall<'_>, connection: &DexValue) -> Option<HttpHead> {
    let stream = call.read_field(connection, &connection_response_stream_field())?;
    let key = call.value_identity_key(&stream);
    call.io_net().http_exchanges.get(&key)?.head().cloned()
}

fn await_response(
    call: &FrameworkCall<'_>,
) -> Result<Option<std::result::Result<DexValue, DexExecutionResult>>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if !call.value_is_object_like(connection) {
        return Ok(None);
    }
    let stream = match call.read_field(connection, &connection_response_stream_field()) {
        Some(stream) => stream,
        None => {
            let Some(request) = connection_request(call, connection) else {
                return Ok(None);
            };
            let security = network_security(call)?;
            let id = call.vm().alloc_object_id();
            let stream = DexValue::Reference(Rc::from(format!("Ljava/io/InputStream;:http/{id}")));
            let key = call.value_identity_key(&stream);
            let mut io_net = call.io_net_mut();
            io_net
                .input_stream_values
                .insert(key.clone(), InputStreamState::from_bytes(Vec::new()));
            io_net
                .http_exchanges
                .insert(key, HttpExchange::start(request, security));
            drop(io_net);
            call.write_field(
                connection,
                &connection_response_stream_field(),
                stream.clone(),
            );
            stream
        }
    };
    let key = call.value_identity_key(&stream);
    let driven = drive(call, || {
        let mut io_net = call.io_net_mut();
        let Some(exchange) = io_net.http_exchanges.get_mut(&key) else {
            return Ok(Attempt::Ready(Ok(None)));
        };
        Ok(match exchange.head_step() {
            HeadStep::Ready => Attempt::Ready(Ok(Some(exchange.url().to_owned()))),
            HeadStep::WouldBlock => Attempt::WouldBlock,
            HeadStep::Failed(failure) => Attempt::Ready(Err(failure)),
        })
    })?;
    Ok(match driven {
        Driven::Parked(parked) => Some(Err(parked)),
        Driven::Ready(Ok(None)) => None,
        Driven::Ready(Ok(Some(url))) => {
            call.write_field(connection, &connection_url_field(), string_value(&url));
            Some(Ok(stream))
        }
        Driven::Ready(Err(failure)) => Some(Err(errors::throw(
            call,
            failure.class_descriptor,
            &failure.message,
        ))),
    })
}

fn network_security(call: &FrameworkCall<'_>) -> Result<Rc<NetworkSecurityConfig>> {
    if let Some(config) = &call.io_net().network_security {
        return Ok(config.clone());
    }
    let config = Rc::new(NetworkSecurityConfig::load(call.vm())?);
    call.io_net_mut().network_security = Some(config.clone());
    Ok(config)
}

fn connection_request(call: &FrameworkCall<'_>, connection: &DexValue) -> Option<HttpRequest> {
    let Some(DexValue::String(url)) = call.read_field(connection, &connection_url_field()) else {
        return None;
    };
    let body = call
        .read_field(connection, &connection_request_stream_field())
        .and_then(|stream| {
            let key = call.value_identity_key(&stream);
            call.io_net().byte_array_output_streams.get(&key).cloned()
        });
    let method = match call.read_field(connection, &connection_request_method_field()) {
        Some(DexValue::String(m)) if !m.is_empty() && !(body.is_some() && &*m == "GET") => {
            m.to_string()
        }
        _ if body.is_some() => "POST".to_owned(),
        _ => "GET".to_owned(),
    };
    let headers = match call.read_field(connection, &connection_request_properties_field()) {
        Some(DexValue::String(properties)) => properties
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect(),
        _ => Vec::new(),
    };
    let int_field = |field: &DexFieldId| match call.read_field(connection, field) {
        Some(DexValue::Int(value)) => Some(value),
        _ => None,
    };
    Some(HttpRequest {
        url: url.to_string(),
        method,
        headers,
        body,
        connect_timeout_millis: int_field(&connection_connect_timeout_field()).unwrap_or(0),
        read_timeout_millis: int_field(&connection_read_timeout_field()).unwrap_or(0),
        follow_redirects: int_field(&connection_follow_redirects_field()) != Some(0),
    })
}

fn server_socket_init_port(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Int(port)) = call.arg(1) else {
        return Ok(None);
    };
    server_socket_bind(call, receiver, "0.0.0.0", *port)
}

fn server_socket_init_port_backlog_addr(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Int(port)) = call.arg(1) else {
        return Ok(None);
    };
    let host = match call.arg(3) {
        Some(addr) if call.value_is_object_like(addr) => {
            match call.read_field(addr, &inet_address_host_field()) {
                Some(DexValue::String(s)) => s.to_string(),
                _ => "127.0.0.1".to_owned(),
            }
        }
        _ => "0.0.0.0".to_owned(),
    };
    server_socket_bind(call, receiver, &host, *port)
}

fn server_socket_bind(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    host: &str,
    port: i32,
) -> Result<Option<DexExecutionResult>> {
    let Ok(port_u16) = u16::try_from(port) else {
        return Ok(None);
    };
    match TcpListener::bind((host, port_u16)) {
        Ok(listener) => {
            let bound_port = listener
                .local_addr()
                .map(|a| i32::from(a.port()))
                .unwrap_or(port);
            let key = call.value_identity_key(receiver);
            call.io_net_mut().server_sockets.insert(key, listener);
            call.write_field(
                receiver,
                &server_socket_port_field(),
                DexValue::Int(bound_port),
            );
            Ok(Some(DexExecutionResult::Void))
        }
        Err(error) => {
            let exception = call.alloc_object("Ljava/io/IOException;");
            call.write_field(
                &exception,
                &net_throwable_detail_message_field(),
                DexValue::String(Rc::from(error.to_string())),
            );
            Ok(Some(DexExecutionResult::Throw(exception)))
        }
    }
}

fn server_socket_set_so_timeout(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Int(timeout_ms)) = call.arg(1) else {
        return Ok(None);
    };
    call.write_field(
        receiver,
        &server_socket_timeout_field(),
        DexValue::Int(*timeout_ms),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn server_socket_get_local_port(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let port = match call.read_field(receiver, &server_socket_port_field()) {
        Some(DexValue::Int(p)) => p,
        _ => -1,
    };
    Ok(Some(DexExecutionResult::Int(port)))
}

fn server_socket_accept(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let timeout_ms = match call.read_field(receiver, &server_socket_timeout_field()) {
        Some(DexValue::Int(ms)) if ms > 0 => ms as u64,
        _ => 5000,
    };
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    let accept_res = loop {
        let step = {
            let io_net = call.io_net();
            let Some(listener) = io_net.server_sockets.get(&key) else {
                return Ok(None);
            };
            let _ = listener.set_nonblocking(true);
            listener.accept()
        };
        match step {
            Ok((stream, addr)) => {
                let _ = stream.set_nonblocking(false);
                break Ok((stream, addr));
            }
            Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() >= deadline {
                    break Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "Accept timed out",
                    ));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(error) => break Err(error),
        }
    };
    match accept_res {
        Ok((stream, _addr)) => {
            let socket = call.alloc_object("Ljava/net/Socket;");
            socket::register_accepted(call, &socket, stream);
            Ok(Some(DexExecutionResult::Value(socket)))
        }
        Err(error) => {
            let exception = call.alloc_object("Ljava/io/IOException;");
            call.write_field(
                &exception,
                &net_throwable_detail_message_field(),
                DexValue::String(Rc::from(error.to_string())),
            );
            Ok(Some(DexExecutionResult::Throw(exception)))
        }
    }
}

fn server_socket_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.io_net_mut().server_sockets.remove(&key);
    Ok(Some(DexExecutionResult::Void))
}

fn url_encoder_encode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(value) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    let Some(DexValue::String(charset)) = call.arg(1) else {
        return Ok(None);
    };
    if !charset.eq_ignore_ascii_case("UTF-8") {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        url_encode_form(&value),
    )))))
}

// cite: libcore IDN.java#toASCII
fn idn_to_ascii(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(value)) = call.arg(0) else {
        return Ok(None);
    };
    if !value.is_ascii() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        value.clone(),
    ))))
}

fn uri_string_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URI;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "string".to_owned(),
    }
}

fn url_spec_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URL;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "spec".to_owned(),
    }
}

fn connection_url_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "url".to_owned(),
    }
}

fn connection_connect_timeout_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "connectTimeout".to_owned(),
    }
}

fn connection_read_timeout_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "readTimeout".to_owned(),
    }
}

fn connection_use_caches_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "useCaches".to_owned(),
    }
}

fn connection_do_output_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "doOutput".to_owned(),
    }
}

fn connection_request_stream_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "Ljava/io/OutputStream;".to_owned(),
        name: "requestStream".to_owned(),
    }
}

fn connection_response_stream_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "Ljava/io/InputStream;".to_owned(),
        name: "responseStream".to_owned(),
    }
}

fn connection_request_method_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/HttpURLConnection;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "method".to_owned(),
    }
}

fn connection_follow_redirects_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/HttpURLConnection;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "instanceFollowRedirects".to_owned(),
    }
}

fn inet_address_host_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/InetAddress;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "hostAddress".to_owned(),
    }
}

fn server_socket_port_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/ServerSocket;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "localPort".to_owned(),
    }
}

fn server_socket_timeout_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/ServerSocket;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "soTimeout".to_owned(),
    }
}

fn connection_request_properties_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/URLConnection;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "requestProperties".to_owned(),
    }
}

fn net_throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}

fn uri_host_from_string(uri: &str) -> Option<String> {
    // cite: libcore URI.java#getHost, parseAuthority, parseServer
    let (_scheme, rest) = uri.split_once(':')?;
    let rest = rest.strip_prefix("//")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return None;
    }

    let host_port = match authority.split_once('@') {
        Some((_userinfo, host_port)) => host_port,
        None => authority,
    };

    if let Some(bracketed) = host_port.strip_prefix('[') {
        let end = bracketed.find(']')?;
        return Some(format!("[{}]", &bracketed[..end]));
    }

    let host = match host_port.split_once(':') {
        Some((host, _port)) => host,
        None => host_port,
    };
    if host.is_empty() {
        return None;
    }

    Some(host.to_owned())
}

fn url_encode_form(value: &str) -> String {
    // cite: libcore URLEncoder.java#encode, dontNeedEncoding
    let mut encoded = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' | '*' => encoded.push(character),
            ' ' => encoded.push('+'),
            _ => {
                let mut bytes = [0u8; 4];
                for byte in character.encode_utf8(&mut bytes).as_bytes() {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }

    encoded
}
