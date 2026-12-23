pub(crate) mod errors;
pub(crate) mod host_wait;
pub(crate) mod inet;
pub(crate) mod proxy;
pub(crate) mod socket;
pub(crate) mod socket_io;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::time::Duration;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::InputStreamState;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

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
        handler: noop_void,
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

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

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
    let Some(result) = ensure_response(call)? else {
        return Ok(None);
    };
    match result {
        Ok(_) => {
            let code = call
                .arg(0)
                .and_then(|conn| call.read_field(conn, &connection_response_code_field()))
                .and_then(|value| match value {
                    DexValue::Int(code) => Some(code),
                    _ => None,
                })
                .unwrap_or(200);
            Ok(Some(DexExecutionResult::Int(code)))
        }
        Err(exception) => Ok(Some(DexExecutionResult::Throw(exception))),
    }
}

// cite: libcore HttpURLConnection.java#getInputStream, getErrorStream
fn http_error(call: &FrameworkCall<'_>, status_code: i32) -> DexExecutionResult {
    let descriptor = if status_code == 404 || status_code == 410 {
        "Ljava/io/FileNotFoundException;"
    } else {
        "Ljava/io/IOException;"
    };
    let exception = call.alloc_object(descriptor);
    call.write_field(
        &exception,
        &net_throwable_detail_message_field(),
        DexValue::String(Rc::from(format!(
            "Server returned HTTP response code: {status_code}"
        ))),
    );
    DexExecutionResult::Throw(exception)
}

fn get_error_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let code = match call.read_field(connection, &connection_response_code_field()) {
        Some(DexValue::Int(code)) => code,
        _ => 200,
    };
    if code >= 400 {
        if let Some(stream) = call.read_field(connection, &connection_response_stream_field()) {
            return Ok(Some(DexExecutionResult::Value(stream)));
        }
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn connect(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(result) = ensure_response(call)? else {
        return Ok(None);
    };
    Ok(Some(match result {
        Ok(_) => DexExecutionResult::Void,
        Err(exception) => DexExecutionResult::Throw(exception),
    }))
}

fn get_input_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(result) = ensure_response(call)? else {
        return Ok(None);
    };
    Ok(Some(match result {
        Ok(stream) => match call
            .arg(0)
            .and_then(|connection| call.read_field(connection, &connection_response_code_field()))
        {
            Some(DexValue::Int(code)) if code >= 400 => http_error(call, code),
            _ => DexExecutionResult::Value(stream),
        },
        Err(exception) => DexExecutionResult::Throw(exception),
    }))
}

fn ensure_response(
    call: &FrameworkCall<'_>,
) -> Result<Option<std::result::Result<DexValue, DexValue>>> {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if !call.value_is_object_like(connection) {
        return Ok(None);
    }
    if let Some(stream) = call.read_field(connection, &connection_response_stream_field()) {
        return Ok(Some(Ok(stream)));
    }
    let Some(DexValue::String(url)) = call.read_field(connection, &connection_url_field()) else {
        return Ok(None);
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
    let connect_timeout_millis =
        match call.read_field(connection, &connection_connect_timeout_field()) {
            Some(DexValue::Int(value)) if value > 0 => Some(value),
            _ => None,
        };
    let read_timeout_millis = match call.read_field(connection, &connection_read_timeout_field()) {
        Some(DexValue::Int(value)) if value > 0 => Some(value),
        _ => None,
    };
    let request_properties =
        match call.read_field(connection, &connection_request_properties_field()) {
            Some(DexValue::String(properties)) => properties
                .lines()
                .filter_map(|line| {
                    line.split_once(':')
                        .map(|(key, value)| (key.to_owned(), value.to_owned()))
                })
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

    let response = if let Some((host, port, path)) = parse_loopback_http_url(&url) {
        let has_local_server = call
            .io_net()
            .server_sockets
            .values()
            .any(|listener| listener.local_addr().is_ok_and(|addr| addr.port() == port));
        if has_local_server {
            loopback_http_request(
                call,
                &host,
                port,
                &method,
                &path,
                &request_properties,
                body.as_deref(),
                read_timeout_millis,
            )?
        } else {
            direct_http_request(
                &host,
                port,
                &method,
                &path,
                &request_properties,
                body.as_deref(),
                connect_timeout_millis,
                read_timeout_millis,
            )
        }
    } else {
        host_http_request(
            &url,
            &method,
            body.as_deref(),
            connect_timeout_millis,
            read_timeout_millis,
            &request_properties,
        )
    };

    match response {
        Ok((status_code, bytes)) => {
            let id = call.vm().alloc_object_id();
            let stream = DexValue::Reference(Rc::from(format!("Ljava/io/InputStream;:http/{id}")));
            let key = call.value_identity_key(&stream);
            call.io_net_mut()
                .input_stream_values
                .insert(key, InputStreamState::from_bytes(bytes));
            call.write_field(
                connection,
                &connection_response_code_field(),
                DexValue::Int(status_code),
            );
            call.write_field(
                connection,
                &connection_response_stream_field(),
                stream.clone(),
            );
            Ok(Some(Ok(stream)))
        }
        Err(message) => {
            let exception = call.alloc_object("Ljava/io/IOException;");
            call.write_field(
                &exception,
                &net_throwable_detail_message_field(),
                DexValue::String(Rc::from(message)),
            );
            Ok(Some(Err(exception)))
        }
    }
}

fn parse_loopback_http_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port_str) = authority.split_once(':')?;
    if host != "127.0.0.1" && !host.eq_ignore_ascii_case("localhost") {
        return None;
    }
    let port = port_str.parse::<u16>().ok()?;
    Some((host.to_owned(), port, path.to_owned()))
}

fn loopback_http_request(
    call: &FrameworkCall<'_>,
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    read_timeout_millis: Option<i32>,
) -> Result<std::result::Result<(i32, Vec<u8>), String>> {
    let host_owned = host.to_owned();
    let method_owned = method.to_owned();
    let path_owned = path.to_owned();
    let headers_owned = headers.to_vec();
    let body_owned = body.map(<[u8]>::to_vec);
    let handle = std::thread::spawn(move || {
        direct_http_request(
            &host_owned,
            port,
            &method_owned,
            &path_owned,
            &headers_owned,
            body_owned.as_deref(),
            Some(3000),
            read_timeout_millis,
        )
    });
    let deadline = std::time::Instant::now()
        + Duration::from_millis(read_timeout_millis.unwrap_or(5000).max(500) as u64);
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        let _ = call.vm().pump_pending_threads(call.depth())?;
    }
    match handle.join() {
        Ok(res) => Ok(res),
        Err(_) => Ok(Err("loopback HTTP client thread panicked".to_owned())),
    }
}

fn direct_http_request(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    connect_timeout_millis: Option<i32>,
    read_timeout_millis: Option<i32>,
) -> std::result::Result<(i32, Vec<u8>), String> {
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("connect {addr}: {e}"))?;
    let timeout = Duration::from_millis(
        read_timeout_millis
            .or(connect_timeout_millis)
            .unwrap_or(5000)
            .max(100) as u64,
    );
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let mut req =
        format!("{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n");
    for (name, value) in headers {
        req.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = body {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .and_then(|()| stream.write_all(body.unwrap_or_default()))
        .map_err(|e| format!("write request: {e}"))?;
    let _ = stream.flush();
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("read response: {e}"))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| (pos, 4usize))
        .or_else(|| {
            raw.windows(2)
                .position(|w| w == b"\n\n")
                .map(|pos| (pos, 2usize))
        });
    let (head_bytes, body_bytes) = match split {
        Some((pos, sep_len)) => (&raw[..pos], raw[pos + sep_len..].to_vec()),
        None => (&raw[..], Vec::new()),
    };
    let head = String::from_utf8_lossy(head_bytes);
    let status_code = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<i32>().ok())
        .unwrap_or(200);
    Ok((status_code, body_bytes))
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

fn host_http_request(
    url: &str,
    method: &str,
    body: Option<&[u8]>,
    connect_timeout_millis: Option<i32>,
    read_timeout_millis: Option<i32>,
    request_properties: &[(String, String)],
) -> std::result::Result<(i32, Vec<u8>), String> {
    let scheme_is_http = url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    });
    if !scheme_is_http {
        return Err(format!("unsupported URL scheme: {url}"));
    }

    let connect_timeout_seconds = timeout_seconds(connect_timeout_millis, 10);
    let total_timeout_seconds = connect_timeout_seconds + timeout_seconds(read_timeout_millis, 20);

    let mut command = std::process::Command::new("curl");
    command
        .arg("--silent")
        .arg("--show-error")
        .arg("--location")
        .arg("--connect-timeout")
        .arg(connect_timeout_seconds.to_string())
        .arg("--max-time")
        .arg(total_timeout_seconds.to_string())
        .arg("--write-out")
        .arg("%{http_code}");

    match method {
        "HEAD" => {
            command.arg("--head");
        }
        "GET" => {}
        _ => {
            command.arg("--request").arg(method);
        }
    }
    for (name, value) in request_properties {
        command.arg("--header").arg(format!("{name}: {value}"));
    }
    if body.is_some() {
        command.arg("--data-binary").arg("@-");
    }

    let transport_error = |error| format!("host HTTP transport unavailable: {error}");
    let mut child = command
        .arg("--")
        .arg(url)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(transport_error)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(body.unwrap_or_default())
            .map_err(transport_error)?;
    }
    let output = child.wait_with_output().map_err(transport_error)?;

    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTP request failed: {url} {}", detail.trim()));
    }

    let mut bytes = output.stdout;
    let status_code = bytes
        .len()
        .checked_sub(3)
        .and_then(|at| std::str::from_utf8(&bytes[at..]).ok()?.parse().ok())
        .ok_or_else(|| format!("HTTP request returned no status: {url}"))?;
    bytes.truncate(bytes.len() - 3);
    Ok((status_code, bytes))
}

fn timeout_seconds(timeout_millis: Option<i32>, default_seconds: u32) -> u32 {
    match timeout_millis {
        Some(millis) if millis > 0 => ((millis as u32).div_ceil(1000)).max(1),
        _ => default_seconds,
    }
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

fn connection_response_code_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/net/HttpURLConnection;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "responseCode".to_owned(),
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
