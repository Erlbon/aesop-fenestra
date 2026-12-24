pub(crate) mod errors;
pub(crate) mod host_wait;
pub(crate) mod inet;
pub(crate) mod socket;
pub(crate) mod socket_io;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::time::Duration;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::streams::byte_array_input_stream;
use crate::framework::java_calls::{export, guest, GuestFlow};
use crate::framework::javax::net::ssl::values::read_byte_array;
use crate::framework::javax::net::ssl::SSL_HANDSHAKE_EXCEPTION;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, HandlerResult,
    MethodSpec, ACC_FINAL, ACC_PUBLIC,
};

const STRING: &str = "Ljava/lang/String;";
const MAP: &str = "Ljava/util/Map;";
const COLLECTIONS: &str = "Ljava/util/Collections;";
const URI: &str = "Ljava/net/URI;";
const URL: &str = "Ljava/net/URL;";
const URL_CONNECTION: &str = "Ljava/net/URLConnection;";
const HTTP_URL_CONNECTION: &str = "Ljava/net/HttpURLConnection;";
const HTTPS_URL_CONNECTION: &str = "Ljavax/net/ssl/HttpsURLConnection;";
const HTTP_CONNECTION: &str = "Lcom/android/okhttp/internal/huc/HttpURLConnectionImpl;";
const HTTPS_CONNECTION: &str = "Lcom/android/okhttp/internal/huc/HttpsURLConnectionImpl;";
const MESSAGE_HEADER: &str = "Lsun/net/www/MessageHeader;";
const PROTOCOL_EXCEPTION: &str = "Ljava/net/ProtocolException;";

const fn http_class(
    descriptor: &'static str,
    superclass: &'static str,
    methods: &'static [MethodSpec],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods,
    }
}

const HTTP_HANDLER_METHODS: &[MethodSpec] = methods![
    "<init>" "()V" => noop_void,
    "openConnection" "(Ljava/net/URL;)Ljava/net/URLConnection;" => |call| open_connection(call, HTTP_CONNECTION, HTTP_URL_CONNECTION),
    "openConnection" "(Ljava/net/URL;Ljava/net/Proxy;)Ljava/net/URLConnection;" => |call| open_connection(call, HTTP_CONNECTION, HTTP_URL_CONNECTION),
    "getDefaultPort" "()I" => |_| Ok(Some(DexExecutionResult::Int(80))),
];

const HTTPS_HANDLER_METHODS: &[MethodSpec] = methods![
    "<init>" "()V" => noop_void,
    "openConnection" "(Ljava/net/URL;)Ljava/net/URLConnection;" => |call| open_connection(call, HTTPS_CONNECTION, HTTPS_URL_CONNECTION),
    "openConnection" "(Ljava/net/URL;Ljava/net/Proxy;)Ljava/net/URLConnection;" => |call| open_connection(call, HTTPS_CONNECTION, HTTPS_URL_CONNECTION),
    "getDefaultPort" "()I" => |_| Ok(Some(DexExecutionResult::Int(443))),
];

const CONNECTION_METHODS: &[MethodSpec] = methods![
    "connect" "()V" => connect,
    "disconnect" "()V" => noop_void,
    "usingProxy" "()Z" => using_proxy,
    "setRequestMethod" "(Ljava/lang/String;)V" => set_request_method,
    "getOutputStream" "()Ljava/io/OutputStream;" => get_output_stream,
    "getInputStream" "()Ljava/io/InputStream;" => get_input_stream,
    "getErrorStream" "()Ljava/io/InputStream;" => get_error_stream,
    "getHeaderField" "(Ljava/lang/String;)Ljava/lang/String;" => |call| response_header(call, "findValue", STRING),
    "getHeaderField" "(I)Ljava/lang/String;" => |call| response_header(call, "getValue", "I"),
    "getHeaderFieldKey" "(I)Ljava/lang/String;" => |call| response_header(call, "getKey", "I"),
    "getHeaderFields" "()Ljava/util/Map;" => get_header_fields,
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
    // cite: libcore URL.java#createBuiltinHandler
    http_class(
        "Lcom/android/okhttp/HttpHandler;",
        "Ljava/net/URLStreamHandler;",
        HTTP_HANDLER_METHODS,
    ),
    http_class(
        "Lcom/android/okhttp/HttpsHandler;",
        "Ljava/net/URLStreamHandler;",
        HTTPS_HANDLER_METHODS,
    ),
    http_class(HTTP_CONNECTION, HTTP_URL_CONNECTION, CONNECTION_METHODS),
    http_class(HTTPS_CONNECTION, HTTPS_URL_CONNECTION, CONNECTION_METHODS),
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

#[derive(Clone)]
struct HttpRequest {
    url: String,
    method: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    connect_timeout_millis: Option<i32>,
    read_timeout_millis: Option<i32>,
    follow_redirects: bool,
    proxy: Option<String>,
}

struct HttpResponse {
    head: String,
    body: Vec<u8>,
    url: Option<String>,
}

struct HttpFailure {
    exception: &'static str,
    message: String,
}

fn io_failure(message: String) -> HttpFailure {
    HttpFailure {
        exception: errors::IO_EXCEPTION,
        message,
    }
}

fn net_field(class_descriptor: &str, type_descriptor: &str, name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn response_headers_field() -> DexFieldId {
    net_field(HTTP_CONNECTION, MESSAGE_HEADER, "responseHeaders")
}

fn response_body_field() -> DexFieldId {
    net_field(HTTP_CONNECTION, "Ljava/io/InputStream;", "responseBody")
}

fn response_status_field() -> DexFieldId {
    net_field(HTTP_CONNECTION, "I", "responseStatus")
}

fn failure_field() -> DexFieldId {
    net_field(HTTP_CONNECTION, "Ljava/io/IOException;", "failure")
}

fn request_body_field() -> DexFieldId {
    net_field(HTTP_CONNECTION, "Ljava/io/OutputStream;", "requestBody")
}

fn proxy_field() -> DexFieldId {
    net_field(HTTP_CONNECTION, "Ljava/net/Proxy;", "proxy")
}

fn connection_flag(
    call: &FrameworkCall<'_>,
    connection: &DexValue,
    class_descriptor: &str,
    name: &str,
) -> bool {
    let field = net_field(class_descriptor, "Z", name);
    call.read_field(connection, &field) == Some(DexValue::Int(1))
}

fn set_connected(call: &FrameworkCall<'_>, connection: &DexValue) {
    let field = net_field(URL_CONNECTION, "Z", "connected");
    call.write_field(connection, &field, DexValue::Int(1));
}

fn text_value(text: &str) -> DexValue {
    DexValue::String(Rc::from(text))
}

// cite: libcore URL.java#createBuiltinHandler, openConnection
fn open_connection(
    call: &mut FrameworkCall<'_>,
    class_descriptor: &str,
    superclass: &str,
) -> HandlerResult {
    let Some(url) = call.arg(1) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let connection = call.alloc_object(class_descriptor);
    let url = std::slice::from_ref(url);
    vm.construct_java_object(superclass, &connection, &[URL], url, depth)?;
    if let Some(proxy) = call.arg(2) {
        call.write_field(&connection, &proxy_field(), proxy.clone());
    }
    Ok(Some(DexExecutionResult::Value(connection)))
}

// cite: libcore Proxy.java#type, address
fn proxy_address(call: &FrameworkCall<'_>, connection: &DexValue) -> Result<Option<String>> {
    const TYPE: &str = "Ljava/net/Proxy$Type;";
    let Some(proxy) = call.read_field(connection, &proxy_field()) else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let kind = vm.call_java_method(&proxy, "type", &[], TYPE, &[], depth)?;
    let scheme = match &*vm.string_value_of_object(&kind, depth)? {
        "DIRECT" => return Ok(Some(String::new())),
        "SOCKS" => "socks5h",
        _ => "http",
    };
    let address = vm.call_java_method(
        &proxy,
        "address",
        &[],
        "Ljava/net/SocketAddress;",
        &[],
        depth,
    )?;
    let host = vm.call_java_method(&address, "getHostString", &[], STRING, &[], depth)?;
    let port = vm.call_java_method(&address, "getPort", &[], "I", &[], depth)?;
    let host = vm.string_text(&host).unwrap_or_default();
    let port = match port {
        DexValue::Int(port) => port,
        _ => 0,
    };
    Ok(Some(format!("{scheme}://{host}:{port}")))
}

fn using_proxy(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let uses_one = proxy_address(call, connection)?.is_some_and(|address| !address.is_empty());
    Ok(Some(DexExecutionResult::Int(uses_one.into())))
}

// cite: libcore HttpURLConnection.java#setRequestMethod
fn set_request_method(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const METHODS: [&str; 8] = [
        "OPTIONS", "GET", "HEAD", "POST", "PUT", "DELETE", "TRACE", "PATCH",
    ];
    let Some([connection, method]) = call.args() else {
        return Ok(None);
    };
    let name = call.vm().string_text(method).unwrap_or_default();
    let refusal = if connection_flag(call, connection, URL_CONNECTION, "connected") {
        "Can't reset method: already connected".to_owned()
    } else if METHODS.contains(&&*name) {
        let field = net_field(HTTP_URL_CONNECTION, STRING, "method");
        call.write_field(connection, &field, method.clone());
        return Ok(Some(DexExecutionResult::Void));
    } else {
        format!("Invalid HTTP method: {name}")
    };
    Ok(Some(errors::throw(call, PROTOCOL_EXCEPTION, &refusal)))
}

fn get_output_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if !connection_flag(call, connection, URL_CONNECTION, "doOutput") {
        let message = "cannot write to a URLConnection if doOutput=false - call setDoOutput(true)";
        return Ok(Some(errors::throw(call, PROTOCOL_EXCEPTION, message)));
    }
    if let Some(stream) = call.read_field(connection, &request_body_field()) {
        return Ok(Some(DexExecutionResult::Value(stream)));
    }
    let (vm, depth) = (call.vm(), call.depth());
    let stream = vm.new_java_object("Ljava/io/ByteArrayOutputStream;", &[], &[], depth)?;
    call.write_field(connection, &request_body_field(), stream.clone());
    set_connected(call, connection);
    Ok(Some(DexExecutionResult::Value(stream)))
}

fn connect(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if connection_flag(call, connection, URL_CONNECTION, "doOutput") {
        set_connected(call, connection);
    } else {
        export!(response_headers(call, connection));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore HttpURLConnection.java#getInputStream, getErrorStream
fn get_input_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    if !connection_flag(call, connection, URL_CONNECTION, "doInput") {
        let message = "This protocol does not support input";
        return Ok(Some(errors::throw(call, PROTOCOL_EXCEPTION, message)));
    }
    export!(response_headers(call, connection));
    let refused = match response_status(call, connection) {
        status @ (404 | 410) => ("Ljava/io/FileNotFoundException;", status),
        status if status >= 400 => (errors::IO_EXCEPTION, status),
        _ => {
            let body = call.read_field(connection, &response_body_field());
            return Ok(body.map(DexExecutionResult::Value));
        }
    };
    let message = format!("Server returned HTTP response code: {}", refused.1);
    Ok(Some(errors::throw(call, refused.0, &message)))
}

fn get_error_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let body = (response_status(call, connection) >= 400)
        .then(|| call.read_field(connection, &response_body_field()))
        .flatten();
    Ok(Some(DexExecutionResult::Value(
        body.unwrap_or(DexValue::Null),
    )))
}

fn response_status(call: &FrameworkCall<'_>, connection: &DexValue) -> i32 {
    match call.read_field(connection, &response_status_field()) {
        Some(DexValue::Int(status)) => status,
        _ => -1,
    }
}

// cite: libcore URLConnection.java#getHeaderField, getHeaderFieldKey, getHeaderFields
fn response_header(call: &mut FrameworkCall<'_>, question: &str, parameter: &str) -> HandlerResult {
    let Some([connection, key]) = call.args() else {
        return Ok(None);
    };
    let Ok(headers) = response_headers(call, connection)? else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let (vm, depth) = (call.vm(), call.depth());
    let key = std::slice::from_ref(key);
    vm.call_java_method(&headers, question, &[parameter], STRING, key, depth)
        .map(|header| Some(DexExecutionResult::Value(header)))
}

fn get_header_fields(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(connection) = call.arg(0) else {
        return Ok(None);
    };
    let fields = match response_headers(call, connection)? {
        Ok(headers) => header_fields(call, &headers)?,
        Err(_) => {
            call.vm()
                .call_java_static(COLLECTIONS, "emptyMap", &[], MAP, &[], call.depth())?
        }
    };
    Ok(Some(DexExecutionResult::Value(fields)))
}

fn header_fields(call: &FrameworkCall<'_>, headers: &DexValue) -> Result<DexValue> {
    const COMPARATOR: &str = "Ljava/util/Comparator;";
    let (vm, depth) = (call.vm(), call.depth());
    let order = [vm.java_static_field(STRING, "CASE_INSENSITIVE_ORDER", COMPARATOR, depth)?];
    let order = [vm.call_java_static(
        COMPARATOR,
        "nullsFirst",
        &[COMPARATOR],
        COMPARATOR,
        &order,
        depth,
    )?];
    let fields = [vm.new_java_object("Ljava/util/TreeMap;", &[COMPARATOR], &order, depth)?];
    let received = [vm.call_java_method(headers, "getHeaders", &[], MAP, &[], depth)?];
    vm.call_java_method(&fields[0], "putAll", &[MAP], "V", &received, depth)?;
    vm.call_java_static(COLLECTIONS, "unmodifiableMap", &[MAP], MAP, &fields, depth)
}

// cite: libcore CookieHandler.java#getDefault
fn cookie_handler(call: &FrameworkCall<'_>) -> Result<Option<DexValue>> {
    const COOKIE_HANDLER: &str = "Ljava/net/CookieHandler;";
    let (vm, depth) = (call.vm(), call.depth());
    vm.call_java_static(
        COOKIE_HANDLER,
        "getDefault",
        &[],
        COOKIE_HANDLER,
        &[],
        depth,
    )
    .map(|handler| Some(handler).filter(|handler| call.value_is_object_like(handler)))
}

// cite: libcore CookieHandler.java#get
fn cookie_header(call: &FrameworkCall<'_>, url: &DexValue) -> Result<GuestFlow<Option<String>>> {
    const OBJECT: &str = "Ljava/lang/Object;";
    let Some(handler) = cookie_handler(call)? else {
        return Ok(Ok(None));
    };
    let (vm, depth) = (call.vm(), call.depth());
    let uri = guest!(vm.try_java_method(url, "toURI", &[], URI, &[], depth));
    let none = vm.call_java_static(COLLECTIONS, "emptyMap", &[], MAP, &[], depth)?;
    let types = [URI, MAP];
    let cookies = guest!(vm.try_java_method(&handler, "get", &types, MAP, &[uri, none], depth));
    let name = [text_value("Cookie")];
    let cookies = vm.call_java_method(&cookies, "get", &[OBJECT], OBJECT, &name, depth)?;
    if !call.value_is_object_like(&cookies) {
        return Ok(Ok(None));
    }
    let types = ["Ljava/lang/CharSequence;", "Ljava/lang/Iterable;"];
    let cookies = [text_value("; "), cookies];
    let cookies = vm.call_java_static(STRING, "join", &types, STRING, &cookies, depth)?;
    Ok(Ok(vm.string_text(&cookies).filter(|text| !text.is_empty())))
}

// cite: libcore URLConnection.java#requests, connectTimeout, readTimeout
fn http_request(
    call: &FrameworkCall<'_>,
    connection: &DexValue,
) -> Result<GuestFlow<Option<HttpRequest>>> {
    let (vm, depth) = (call.vm(), call.depth());
    let Some(url) = call.read_field(connection, &net_field(URL_CONNECTION, URL, "url")) else {
        return Ok(Ok(None));
    };
    let mut headers = Vec::new();
    let requests = net_field(URL_CONNECTION, MESSAGE_HEADER, "requests");
    if let Some(requests) = call
        .read_field(connection, &requests)
        .filter(|requests| call.value_is_object_like(requests))
    {
        for index in 0.. {
            let part = |question| -> Result<Option<String>> {
                let index = [DexValue::Int(index)];
                vm.call_java_method(&requests, question, &["I"], STRING, &index, depth)
                    .map(|text| vm.string_text(&text))
            };
            let Some(name) = part("getKey")? else {
                break;
            };
            headers.push((name, part("getValue")?.unwrap_or_default()));
        }
    }
    if let Some(cookies) = guest!(cookie_header(call, &url)) {
        headers.push(("Cookie".to_owned(), cookies));
    }
    let sends_body = connection_flag(call, connection, URL_CONNECTION, "doOutput");
    let body = match call.read_field(connection, &request_body_field()) {
        Some(stream) => {
            let bytes = vm.call_java_method(&stream, "toByteArray", &[], "[B", &[], depth)?;
            read_byte_array(call, &bytes)
        }
        None => sends_body.then(Vec::new),
    };
    let method_field = net_field(HTTP_URL_CONNECTION, STRING, "method");
    let method = call.read_field(connection, &method_field);
    let mut method = method.and_then(|method| vm.string_text(&method));
    if sends_body && method.as_deref() == Some("GET") {
        call.write_field(connection, &method_field, text_value("POST"));
        method = Some("POST".to_owned());
    }
    let timeout = |name| match call.read_field(connection, &net_field(URL_CONNECTION, "I", name)) {
        Some(DexValue::Int(millis)) if millis > 0 => Some(millis),
        _ => None,
    };
    let url = vm.call_java_method(&url, "toExternalForm", &[], STRING, &[], depth)?;
    let proxy = proxy_address(call, connection)?;
    Ok(Ok(vm.string_text(&url).zip(method).map(|(url, method)| {
        HttpRequest {
            url,
            method,
            headers,
            body,
            connect_timeout_millis: timeout("connectTimeout"),
            read_timeout_millis: timeout("readTimeout"),
            follow_redirects: connection_flag(
                call,
                connection,
                HTTP_URL_CONNECTION,
                "instanceFollowRedirects",
            ),
            proxy,
        }
    })))
}

fn response_headers(
    call: &FrameworkCall<'_>,
    connection: &DexValue,
) -> Result<GuestFlow<DexValue>> {
    if let Some(headers) = call.read_field(connection, &response_headers_field()) {
        return Ok(Ok(headers));
    }
    if let Some(failure) = call.read_field(connection, &failure_field()) {
        return Ok(Err(DexExecutionResult::Throw(failure)));
    }
    let Some(request) = guest!(http_request(call, connection)) else {
        let message = "the connection has no address";
        return Ok(Err(errors::throw(call, errors::IO_EXCEPTION, message)));
    };
    set_connected(call, connection);
    let response = match parse_loopback_http_url(&request.url) {
        Some((host, port, path)) => {
            let has_local_server = call
                .io_net()
                .server_sockets
                .values()
                .any(|listener| listener.local_addr().is_ok_and(|addr| addr.port() == port));
            if has_local_server {
                loopback_http_request(call, host, port, path, &request)?
            } else {
                direct_http_request(&host, port, &path, &request)
            }
        }
        None => host_http_request(&request),
    };
    match response {
        Ok(response) => store_response(call, connection, &response).map(Ok),
        Err(failure) => {
            let thrown = errors::throw(call, failure.exception, &failure.message);
            if let DexExecutionResult::Throw(failure) = &thrown {
                call.write_field(connection, &failure_field(), failure.clone());
            }
            Ok(Err(thrown))
        }
    }
}

fn store_response(
    call: &FrameworkCall<'_>,
    connection: &DexValue,
    response: &HttpResponse,
) -> Result<DexValue> {
    let (vm, depth) = (call.vm(), call.depth());
    let headers = vm.new_java_object(MESSAGE_HEADER, &[], &[], depth)?;
    let (status, lines) = response_lines(&response.head);
    for (name, value) in lines {
        let name = name.map_or(DexValue::Null, |name| text_value(&name));
        let header = [name, text_value(&value)];
        vm.call_java_method(&headers, "add", &[STRING, STRING], "V", &header, depth)?;
    }
    let body = byte_array_input_stream(call, &response.body)?;
    call.write_field(connection, &response_body_field(), body);
    call.write_field(connection, &response_status_field(), DexValue::Int(status));
    call.write_field(connection, &response_headers_field(), headers.clone());
    if let Some(url) = &response.url {
        let url = vm.new_java_object(URL, &[STRING], &[text_value(url)], depth)?;
        call.write_field(connection, &net_field(URL_CONNECTION, URL, "url"), url);
    }
    // cite: libcore CookieHandler.java#put
    let url = call.read_field(connection, &net_field(URL_CONNECTION, URL, "url"));
    if let Some((handler, url)) = cookie_handler(call)?.zip(url) {
        let uri = vm.call_java_method(&url, "toURI", &[], URI, &[], depth)?;
        let received = [uri, header_fields(call, &headers)?];
        vm.call_java_method(&handler, "put", &[URI, MAP], "V", &received, depth)?;
    }
    Ok(headers)
}

// cite: libcore HttpURLConnection.java#getResponseCode
fn response_lines(head: &str) -> (i32, Vec<(Option<String>, String)>) {
    let head = head.replace("\r\n", "\n");
    let last_answer = head.trim_end().rsplit("\n\n").next().unwrap_or_default();
    let mut lines = last_answer.lines();
    let status_line = lines.next().unwrap_or_default();
    let (version, rest) = status_line.split_once(' ').unwrap_or((status_line, "200"));
    let status = rest.split_whitespace().next();
    let status = status.and_then(|status| status.parse().ok()).unwrap_or(200);
    let version = if version.starts_with("HTTP/1.") {
        version
    } else {
        "HTTP/1.1"
    };
    let headers = lines.filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        Some((Some(name.trim().to_owned()), value.trim().to_owned()))
    });
    let status_line = (None, format!("{version} {rest}"));
    (
        status,
        std::iter::once(status_line).chain(headers).collect(),
    )
}

fn parse_loopback_http_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("http://")?.split('#').next()?;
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

type HttpResult = std::result::Result<HttpResponse, HttpFailure>;

fn loopback_http_request(
    call: &FrameworkCall<'_>,
    host: String,
    port: u16,
    path: String,
    request: &HttpRequest,
) -> Result<HttpResult> {
    let read_timeout_millis = request.read_timeout_millis;
    let request = HttpRequest {
        connect_timeout_millis: Some(3000),
        ..request.clone()
    };
    let handle = std::thread::spawn(move || direct_http_request(&host, port, &path, &request));
    let deadline = std::time::Instant::now()
        + Duration::from_millis(read_timeout_millis.unwrap_or(5000).max(500) as u64);
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        let _ = call.vm().pump_pending_threads(call.depth())?;
    }
    Ok(handle.join().unwrap_or_else(|_| {
        Err(io_failure(
            "loopback HTTP client thread panicked".to_owned(),
        ))
    }))
}

fn direct_http_request(host: &str, port: u16, path: &str, request: &HttpRequest) -> HttpResult {
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr).map_err(|error| HttpFailure {
        exception: errors::CONNECT_EXCEPTION,
        message: format!("connect {addr}: {error}"),
    })?;
    let timeout = Duration::from_millis(
        request
            .read_timeout_millis
            .or(request.connect_timeout_millis)
            .unwrap_or(5000)
            .max(100) as u64,
    );
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let mut head = format!(
        "{} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n",
        request.method
    );
    for (name, value) in &request.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = &request.body {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(request.body.as_deref().unwrap_or_default()))
        .map_err(|error| io_failure(format!("write request: {error}")))?;
    let _ = stream.flush();
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|error| io_failure(format!("read response: {error}")))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
        .or_else(|| raw.windows(2).position(|w| w == b"\n\n").map(|pos| pos + 2));
    let body = raw.split_off(split.unwrap_or(raw.len()));
    Ok(HttpResponse {
        head: String::from_utf8_lossy(&raw).into_owned(),
        body,
        url: None,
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

fn host_http_request(request: &HttpRequest) -> HttpResult {
    let url = &request.url;
    let connect_timeout_seconds = timeout_seconds(request.connect_timeout_millis, 10);
    let total_timeout_seconds =
        connect_timeout_seconds + timeout_seconds(request.read_timeout_millis, 20);

    let mut command = std::process::Command::new("curl");
    command
        .arg("--silent")
        .arg("--show-error")
        .arg("--include")
        .arg("--connect-timeout")
        .arg(connect_timeout_seconds.to_string())
        .arg("--max-time")
        .arg(total_timeout_seconds.to_string())
        .arg("--write-out")
        .arg("%{stderr}%{size_header} %{num_redirects} %{url_effective}");
    if request.follow_redirects {
        command.arg("--location");
    }
    if let Some(proxy) = &request.proxy {
        command.arg("--proxy").arg(proxy);
    }

    match (&*request.method, &request.body) {
        ("HEAD", _) => {
            command.arg("--head");
        }
        ("GET", None) | ("POST", Some(_)) => {}
        (method, _) => {
            command.arg("--request").arg(method);
        }
    }
    for (name, value) in &request.headers {
        command.arg("--header").arg(format!("{name}: {value}"));
    }
    if request.body.is_some() {
        command.arg("--data-binary").arg("@-");
    }

    let transport_error = |error| io_failure(format!("host HTTP transport unavailable: {error}"));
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
            .write_all(request.body.as_deref().unwrap_or_default())
            .map_err(transport_error)?;
    }
    let output = child.wait_with_output().map_err(transport_error)?;
    let report = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(HttpFailure {
            exception: match output.status.code() {
                Some(6) => errors::UNKNOWN_HOST_EXCEPTION,
                Some(7) => errors::CONNECT_EXCEPTION,
                Some(28) => errors::SOCKET_TIMEOUT_EXCEPTION,
                Some(35 | 60) => SSL_HANDSHAKE_EXCEPTION,
                _ => errors::IO_EXCEPTION,
            },
            message: format!("HTTP request failed: {url} {}", report.trim()),
        });
    }

    let mut summary = report.lines().last().unwrap_or_default().splitn(3, ' ');
    let mut head = output.stdout;
    let head_size = summary
        .next()
        .and_then(|size| size.parse::<usize>().ok())
        .filter(|size| *size <= head.len())
        .ok_or_else(|| io_failure(format!("HTTP request returned no status: {url}")))?;
    let redirected = summary.next().is_some_and(|redirects| redirects != "0");
    let body = head.split_off(head_size);
    Ok(HttpResponse {
        head: String::from_utf8_lossy(&head).into_owned(),
        body,
        url: summary.next().filter(|_| redirected).map(str::to_owned),
    })
}

fn timeout_seconds(timeout_millis: Option<i32>, default_seconds: u32) -> u32 {
    match timeout_millis {
        Some(millis) if millis > 0 => ((millis as u32).div_ceil(1000)).max(1),
        _ => default_seconds,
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

fn net_throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}
