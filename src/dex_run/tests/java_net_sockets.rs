use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use super::super::*;
use super::helpers::*;

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    program.invoke_method(
        &test_method(class, name, return_type, parameters),
        Some(&test_invocation(arguments)),
    )
}

fn string(text: &str) -> DexValue {
    DexValue::String(std::rc::Rc::from(text))
}

fn value_of(result: Option<DexExecutionResult>) -> DexValue {
    match result {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("expected a value result, got {other:?}"),
    }
}

fn thrown_class(result: Option<DexExecutionResult>) -> String {
    match result {
        Some(DexExecutionResult::Throw(exception)) => value_class_descriptor(&exception)
            .expect("class")
            .to_owned(),
        other => panic!("expected a thrown exception, got {other:?}"),
    }
}

fn local_listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local listener");
    let port = listener.local_addr().expect("local addr").port();
    (listener, port)
}

fn connected_socket(program: &DexProgram, port: u16) -> DexValue {
    let socket = program.allocate_object("Ljava/net/Socket;".to_owned());
    let address = program.allocate_object("Ljava/net/InetSocketAddress;".to_owned());
    assert_eq!(
        invoke(
            program,
            "Ljava/net/InetSocketAddress;",
            "<init>",
            "V",
            &["Ljava/lang/String;", "I"],
            vec![
                address.clone(),
                string("127.0.0.1"),
                DexValue::Int(i32::from(port))
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            program,
            "Ljava/net/Socket;",
            "<init>",
            "V",
            &[],
            vec![socket.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            program,
            "Ljava/net/Socket;",
            "connect",
            "V",
            &["Ljava/net/SocketAddress;", "I"],
            vec![socket.clone(), address, DexValue::Int(3000)],
        ),
        Some(DexExecutionResult::Void)
    );
    socket
}

fn read_into(program: &DexProgram, stream: &DexValue, capacity: usize) -> (i32, Vec<u8>) {
    let buffer = program
        .allocate_array("[B".to_owned(), capacity as i32)
        .expect("byte array");
    let count = match invoke(
        program,
        "Ljava/io/InputStream;",
        "read",
        "I",
        &["[B"],
        vec![stream.clone(), buffer.clone()],
    ) {
        Some(DexExecutionResult::Int(count)) => count,
        other => panic!("expected an int read result, got {other:?}"),
    };
    let mut bytes = Vec::new();
    for index in 0..count.max(0) as usize {
        match program.array_get(&buffer, index) {
            Some(DexValue::Int(value)) => bytes.push(value as u8),
            other => panic!("unexpected array element {other:?}"),
        }
    }
    (count, bytes)
}

fn write_all(program: &DexProgram, stream: &DexValue, bytes: &[u8]) -> Option<DexExecutionResult> {
    let buffer = program.allocate_filled_array(
        "[B".to_owned(),
        bytes
            .iter()
            .map(|byte| DexValue::Int(i32::from(*byte as i8)))
            .collect(),
    );
    invoke(
        program,
        "Ljava/io/OutputStream;",
        "write",
        "V",
        &["[B"],
        vec![stream.clone(), buffer],
    )
}

#[test]
fn inet_address_parses_literals_without_lookup_and_reports_bytes() {
    // cite: libcore InetAddress.java#getByName, getHostAddress, getAddress, isLoopbackAddress
    let program = DexProgram::new(Vec::new());
    let address = value_of(invoke(
        &program,
        "Ljava/net/InetAddress;",
        "getByName",
        "Ljava/net/InetAddress;",
        &["Ljava/lang/String;"],
        vec![string("10.20.30.40")],
    ));
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/InetAddress;",
            "getHostAddress",
            "Ljava/lang/String;",
            &[],
            vec![address.clone()]
        ),
        Some(DexExecutionResult::Value(string("10.20.30.40")))
    );
    let bytes = value_of(invoke(
        &program,
        "Ljava/net/InetAddress;",
        "getAddress",
        "[B",
        &[],
        vec![address.clone()],
    ));
    let octets: Vec<i32> = (0..4)
        .map(|index| match program.array_get(&bytes, index) {
            Some(DexValue::Int(value)) => value,
            other => panic!("unexpected element {other:?}"),
        })
        .collect();
    assert_eq!(octets, vec![10, 20, 30, 40]);
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/InetAddress;",
            "isLoopbackAddress",
            "Z",
            &[],
            vec![address]
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn inet_address_resolves_localhost_to_loopback() {
    // cite: libcore InetAddress.java#getAllByName
    let program = DexProgram::new(Vec::new());
    let addresses = value_of(invoke(
        &program,
        "Ljava/net/InetAddress;",
        "getAllByName",
        "[Ljava/net/InetAddress;",
        &["Ljava/lang/String;"],
        vec![string("localhost")],
    ));
    assert_eq!(program.array_len(&addresses), Some(1));
    let first = program.array_get(&addresses, 0).expect("first address");
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/InetAddress;",
            "isLoopbackAddress",
            "Z",
            &[],
            vec![first]
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
#[ignore = "uses the host DNS resolver; run manually with --ignored"]
fn inet_address_unresolvable_name_throws_unknown_host_exception() {
    // cite: libcore InetAddress.java#getAllByName, UnknownHostException
    let program = DexProgram::new(Vec::new());
    let named = value_of(invoke(
        &program,
        "Ljava/net/InetAddress;",
        "getByName",
        "Ljava/net/InetAddress;",
        &["Ljava/lang/String;"],
        vec![string("example.com")],
    ));
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/InetAddress;",
            "isLoopbackAddress",
            "Z",
            &[],
            vec![named]
        ),
        Some(DexExecutionResult::Int(0))
    );
    let result = invoke(
        &program,
        "Ljava/net/InetAddress;",
        "getByName",
        "Ljava/net/InetAddress;",
        &["Ljava/lang/String;"],
        vec![string("no-such-host.invalid")],
    );
    assert_eq!(thrown_class(result), "Ljava/net/UnknownHostException;");
}

#[test]
fn socket_streams_bytes_both_ways_against_a_local_listener() {
    // cite: libcore Socket.java#connect, getInputStream, getOutputStream
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; 4];
        stream.read_exact(&mut request).expect("read request");
        assert_eq!(&request, b"ping");
        stream.write_all(b"po").expect("first half");
        stream.flush().expect("flush");
        std::thread::sleep(Duration::from_millis(150));
        stream.write_all(b"ng!").expect("second half");
    });
    let socket = connected_socket(&program, port);
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/Socket;",
            "isConnected",
            "Z",
            &[],
            vec![socket.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    let output = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getOutputStream",
        "Ljava/io/OutputStream;",
        &[],
        vec![socket.clone()],
    ));
    let input = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getInputStream",
        "Ljava/io/InputStream;",
        &[],
        vec![socket.clone()],
    ));
    assert_eq!(
        write_all(&program, &output, b"ping"),
        Some(DexExecutionResult::Void)
    );
    let (first_count, first) = read_into(&program, &input, 16);
    assert_eq!((first_count, first.as_slice()), (2, b"po".as_slice()));
    let (second_count, second) = read_into(&program, &input, 16);
    assert_eq!((second_count, second.as_slice()), (3, b"ng!".as_slice()));
    peer.join().expect("peer thread");
    let (eof_count, _) = read_into(&program, &input, 16);
    assert_eq!(eof_count, -1);
}

#[test]
fn socket_read_times_out_after_so_timeout() {
    // cite: libcore Socket.java#setSoTimeout, SocketTimeoutException
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        std::thread::sleep(Duration::from_millis(600));
        drop(stream);
    });
    let socket = connected_socket(&program, port);
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/Socket;",
            "setSoTimeout",
            "V",
            &["I"],
            vec![socket.clone(), DexValue::Int(120)]
        ),
        Some(DexExecutionResult::Void)
    );
    let input = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getInputStream",
        "Ljava/io/InputStream;",
        &[],
        vec![socket],
    ));
    let buffer = program
        .allocate_array("[B".to_owned(), 8)
        .expect("byte array");
    let result = invoke(
        &program,
        "Ljava/io/InputStream;",
        "read",
        "I",
        &["[B"],
        vec![input, buffer],
    );
    assert_eq!(thrown_class(result), "Ljava/net/SocketTimeoutException;");
    peer.join().expect("peer thread");
}

#[test]
fn socket_connect_to_closed_port_throws_connect_exception() {
    // cite: libcore Socket.java#connect, ConnectException
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    drop(listener);
    let socket = program.allocate_object("Ljava/net/Socket;".to_owned());
    let address = value_of(invoke(
        &program,
        "Ljava/net/InetSocketAddress;",
        "createUnresolved",
        "Ljava/net/InetSocketAddress;",
        &["Ljava/lang/String;", "I"],
        vec![string("127.0.0.1"), DexValue::Int(i32::from(port))],
    ));
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/InetSocketAddress;",
            "isUnresolved",
            "Z",
            &[],
            vec![address.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    invoke(
        &program,
        "Ljava/net/Socket;",
        "<init>",
        "V",
        &[],
        vec![socket.clone()],
    );
    let unresolved = invoke(
        &program,
        "Ljava/net/Socket;",
        "connect",
        "V",
        &["Ljava/net/SocketAddress;", "I"],
        vec![socket, address, DexValue::Int(2000)],
    );
    assert_eq!(thrown_class(unresolved), "Ljava/net/UnknownHostException;");

    let refused_socket = program.allocate_object("Ljava/net/Socket;".to_owned());
    let result = invoke(
        &program,
        "Ljava/net/Socket;",
        "<init>",
        "V",
        &["Ljava/lang/String;", "I"],
        vec![
            refused_socket,
            string("127.0.0.1"),
            DexValue::Int(i32::from(port)),
        ],
    );
    assert_eq!(thrown_class(result), "Ljava/net/ConnectException;");
}

#[test]
fn socket_read_on_worker_thread_parks_then_completes_when_data_arrives() {
    // cite: libcore Socket.java#getInputStream
    // cite: libcore LockSupport.java#parkNanos
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let (go_send, go_receive) = std::sync::mpsc::channel::<()>();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        go_receive.recv().expect("go signal");
        stream.write_all(b"late").expect("write late");
        let mut hold = [0u8; 1];
        let _ = stream.read(&mut hold);
    });
    let socket = connected_socket(&program, port);
    let input = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getInputStream",
        "Ljava/io/InputStream;",
        &[],
        vec![socket.clone()],
    ));
    let buffer = program
        .allocate_array("[B".to_owned(), 8)
        .expect("byte array");
    let worker = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:worker"));
    let parked = program.with_current_guest_thread(worker.clone(), || {
        invoke(
            &program,
            "Ljava/io/InputStream;",
            "read",
            "I",
            &["[B"],
            vec![input.clone(), buffer.clone()],
        )
    });
    assert!(
        matches!(parked, Some(DexExecutionResult::Parked(_))),
        "an idle read on a worker thread must park, got {parked:?}"
    );
    go_send.send(()).expect("signal peer");
    let mut completed = None;
    for _ in 0..200 {
        let attempt = program.with_current_guest_thread(worker.clone(), || {
            invoke(
                &program,
                "Ljava/io/InputStream;",
                "read",
                "I",
                &["[B"],
                vec![input.clone(), buffer.clone()],
            )
        });
        if !matches!(attempt, Some(DexExecutionResult::Parked(_))) {
            completed = attempt;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(completed, Some(DexExecutionResult::Int(4)));
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/Socket;",
            "close",
            "V",
            &[],
            vec![socket]
        ),
        Some(DexExecutionResult::Void)
    );
    peer.join().expect("peer thread");
}

#[test]
fn socket_close_closes_streams_and_rejects_new_ones() {
    // cite: libcore Socket.java#close, isClosed, getInputStream
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut sink = Vec::new();
        let _ = stream.read_to_end(&mut sink);
    });
    let socket = connected_socket(&program, port);
    let input = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getInputStream",
        "Ljava/io/InputStream;",
        &[],
        vec![socket.clone()],
    ));
    assert_eq!(
        invoke(
            &program,
            "Ljava/io/InputStream;",
            "close",
            "V",
            &[],
            vec![input]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/Socket;",
            "isClosed",
            "Z",
            &[],
            vec![socket.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    let result = invoke(
        &program,
        "Ljava/net/Socket;",
        "getOutputStream",
        "Ljava/io/OutputStream;",
        &[],
        vec![socket],
    );
    assert_eq!(thrown_class(result), "Ljava/net/SocketException;");
    peer.join().expect("peer thread");
}

#[test]
fn server_socket_accepted_socket_streams_from_a_local_client() {
    // cite: libcore ServerSocket.java#accept
    // cite: libcore Socket.java#getInputStream, getOutputStream
    let program = DexProgram::new(Vec::new());
    let server = program.allocate_object("Ljava/net/ServerSocket;".to_owned());
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/ServerSocket;",
            "<init>",
            "V",
            &["I"],
            vec![server.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Void)
    );
    let port = match invoke(
        &program,
        "Ljava/net/ServerSocket;",
        "getLocalPort",
        "I",
        &[],
        vec![server.clone()],
    ) {
        Some(DexExecutionResult::Int(port)) => port as u16,
        other => panic!("unexpected port result {other:?}"),
    };
    let client = std::thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream.write_all(b"hello").expect("send");
        let mut reply = [0u8; 2];
        stream.read_exact(&mut reply).expect("reply");
        reply
    });
    let accepted = value_of(invoke(
        &program,
        "Ljava/net/ServerSocket;",
        "accept",
        "Ljava/net/Socket;",
        &[],
        vec![server],
    ));
    let input = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getInputStream",
        "Ljava/io/InputStream;",
        &[],
        vec![accepted.clone()],
    ));
    let output = value_of(invoke(
        &program,
        "Ljava/net/Socket;",
        "getOutputStream",
        "Ljava/io/OutputStream;",
        &[],
        vec![accepted],
    ));
    let (count, bytes) = read_into(&program, &input, 16);
    assert_eq!((count, bytes.as_slice()), (5, b"hello".as_slice()));
    assert_eq!(
        write_all(&program, &output, b"ok"),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(&client.join().expect("client thread"), b"ok");
}

#[test]
fn default_proxy_selector_without_proxy_properties_selects_direct() {
    // cite: libcore ProxySelector.java#getDefault
    // cite: libcore ProxySelector.java#select
    // cite: libcore Proxy.java#NO_PROXY, type
    let program = DexProgram::new(Vec::new());
    let selector = value_of(invoke(
        &program,
        "Ljava/net/ProxySelector;",
        "getDefault",
        "Ljava/net/ProxySelector;",
        &[],
        Vec::new(),
    ));
    let uri = program.allocate_object("Ljava/net/URI;".to_owned());
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/URI;",
            "<init>",
            "V",
            &["Ljava/lang/String;"],
            vec![uri.clone(), string("https://f-droid.org/repo/entry.jar")],
        ),
        Some(DexExecutionResult::Void)
    );
    let proxies = value_of(invoke(
        &program,
        "Ljava/net/ProxySelector;",
        "select",
        "Ljava/util/List;",
        &["Ljava/net/URI;"],
        vec![selector, uri],
    ));
    let entries = contents(&program, &proxies);
    assert_eq!(entries.len(), 1);
    let proxy_type = value_of(invoke(
        &program,
        "Ljava/net/Proxy;",
        "type",
        "Ljava/net/Proxy$Type;",
        &[],
        vec![entries[0].clone()],
    ));
    assert_eq!(text(&program, &proxy_type), "DIRECT");
}

#[test]
fn linked_blocking_queue_poll_with_zero_timeout_and_drain_to() {
    // cite: libcore LinkedBlockingQueue.java#poll, drainTo
    let program = DexProgram::new(Vec::new());
    let queue = construct(
        &program,
        "Ljava/util/concurrent/LinkedBlockingQueue;",
        &[],
        &[],
    );
    let target = construct(&program, "Ljava/util/ArrayList;", &[], &[]);
    for item in ["a", "b", "c"] {
        invoke(
            &program,
            "Ljava/util/concurrent/LinkedBlockingQueue;",
            "offer",
            "Z",
            &["Ljava/lang/Object;"],
            vec![queue.clone(), string(item)],
        );
    }
    let drained = invoke(
        &program,
        "Ljava/util/concurrent/LinkedBlockingQueue;",
        "drainTo",
        "I",
        &["Ljava/util/Collection;", "I"],
        vec![queue.clone(), target, DexValue::Int(2)],
    );
    assert_eq!(drained, Some(DexExecutionResult::Int(2)));
    let unit = program
        .fw()
        .java_static_field(
            "Ljava/util/concurrent/TimeUnit;",
            "MILLISECONDS",
            "Ljava/util/concurrent/TimeUnit;",
            0,
        )
        .unwrap();
    let polled = |queue: &DexValue| {
        call(
            &program,
            queue,
            "poll",
            &["J", "Ljava/util/concurrent/TimeUnit;"],
            "Ljava/lang/Object;",
            &[DexValue::Long(0), unit.clone()],
        )
    };
    assert_eq!(polled(&queue), string("c"));
    assert_eq!(polled(&queue), DexValue::Null);
}

// cite: libcore URL.java#openConnection
// cite: libcore HttpURLConnection.java#getResponseCode, getErrorStream
// cite: libcore CookieManager.java#get, put
#[test]
fn a_connection_sends_headers_cookies_and_a_body_and_reads_the_answer() {
    const CONNECTION: &str = "Ljava/net/HttpURLConnection;";
    const COOKIE_HANDLER: &str = "Ljava/net/CookieHandler;";
    let server = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = server.local_addr().unwrap().port();
    let served = std::thread::spawn(move || {
        let answers = [
            (
                "\r\n\r\n",
                "HTTP/1.1 200 Fine\r\nContent-Type: text/plain\r\nset-cookie: id=7\r\n\r\nhello",
            ),
            ("a=1", "HTTP/1.1 404 Gone\r\nContent-Length: 4\r\n\r\nnope"),
        ];
        answers.map(|(end, answer)| {
            let (mut client, _) = server.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            while !request.ends_with(end.as_bytes()) {
                let count = client.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..count]);
            }
            client.write_all(answer.as_bytes()).unwrap();
            String::from_utf8(request).unwrap()
        })
    });
    let program = DexProgram::new(Vec::new());
    let cookies = [construct(&program, "Ljava/net/CookieManager;", &[], &[])];
    call_static(
        &program,
        COOKIE_HANDLER,
        "setDefault",
        &[COOKIE_HANDLER],
        "V",
        &cookies,
    );
    let open = |path: &str| {
        let address = [string(&format!("http://127.0.0.1:{port}{path}"))];
        let url = construct(&program, "Ljava/net/URL;", &[STRING], &address);
        assert_eq!(
            call(&program, &url, "getPort", &[], "I", &[]),
            DexValue::Int(port.into())
        );
        call(
            &program,
            &url,
            "openConnection",
            &[],
            "Ljava/net/URLConnection;",
            &[],
        )
    };
    let ask = |connection: &DexValue, name: &str, result: &str| {
        call(&program, connection, name, &[], result, &[])
    };
    let read = |stream: DexValue| read_into(&program, &stream, 16).1;

    let connection = open("/a?b=c#d");
    let header = [string("X-One"), string("1")];
    call(
        &program,
        &connection,
        "setRequestProperty",
        &[STRING, STRING],
        "V",
        &header,
    );
    assert_eq!(ask(&connection, "getResponseCode", "I"), DexValue::Int(200));
    assert_eq!(
        ask(&connection, "getResponseMessage", STRING),
        string("Fine")
    );
    assert_eq!(
        ask(&connection, "getContentType", STRING),
        string("text/plain")
    );
    let fields = ask(&connection, "getHeaderFields", "Ljava/util/Map;");
    assert_eq!(
        text(&program, &fields),
        "{null=[HTTP/1.1 200 Fine], Content-Type=[text/plain], set-cookie=[id=7]}"
    );
    assert_eq!(
        read(ask(&connection, "getInputStream", "Ljava/io/InputStream;")),
        b"hello"
    );

    let connection = open("/form");
    call(
        &program,
        &connection,
        "setDoOutput",
        &["Z"],
        "V",
        &[DexValue::Int(1)],
    );
    let output = ask(&connection, "getOutputStream", "Ljava/io/OutputStream;");
    write_all(&program, &output, b"a=1");
    assert_eq!(ask(&connection, "getResponseCode", "I"), DexValue::Int(404));
    assert_eq!(
        thrown_class(invoke(
            &program,
            CONNECTION,
            "getInputStream",
            "Ljava/io/InputStream;",
            &[],
            vec![connection.clone()],
        )),
        "Ljava/io/FileNotFoundException;"
    );
    assert_eq!(
        read(ask(&connection, "getErrorStream", "Ljava/io/InputStream;")),
        b"nope"
    );

    let [first, second] = served.join().unwrap();
    assert!(first.starts_with("GET /a?b=c HTTP/1.1\r\n"), "{first}");
    assert!(first.contains("\r\nX-One: 1\r\n"), "{first}");
    assert!(second.starts_with("POST /form HTTP/1.1\r\n"), "{second}");
    assert!(second.contains("\r\nCookie: id=7\r\n"), "{second}");
    assert!(second.contains("\r\nContent-Length: 3\r\n"), "{second}");
    assert!(second.ends_with("\r\n\r\na=1"), "{second}");
}

// cite: libcore URI.java#resolve, getPath, getRawPath
// cite: libcore URLEncoder.java#encode
#[test]
fn addresses_are_taken_apart_resolved_and_encoded() {
    const URI: &str = "Ljava/net/URI;";
    let program = DexProgram::new(Vec::new());
    let address = [string("https://ada@example.org:8443/a/b%20c?q=1#top")];
    let uri = construct(&program, URI, &[STRING], &address);
    let part = |name: &str| call(&program, &uri, name, &[], STRING, &[]);
    assert_eq!(part("getHost"), string("example.org"));
    assert_eq!(part("getPath"), string("/a/b c"));
    assert_eq!(part("getRawPath"), string("/a/b%20c"));
    assert_eq!(part("getUserInfo"), string("ada"));
    let resolved = call(&program, &uri, "resolve", &[STRING], URI, &[string("../x")]);
    assert_eq!(text(&program, &resolved), "https://ada@example.org:8443/x");
    let uri = construct(&program, URI, &[STRING], &[string("https://example.org/å")]);
    assert_eq!(
        call(&program, &uri, "toASCIIString", &[], STRING, &[]),
        string("https://example.org/%C3%A5")
    );
    let types = [STRING, STRING];
    let words = [string("å b&c"), string("UTF-8")];
    let encoded = call_static(
        &program,
        "Ljava/net/URLEncoder;",
        "encode",
        &types,
        STRING,
        &words,
    );
    assert_eq!(encoded, string("%C3%A5+b%26c"));
    let words = [encoded, string("UTF-8")];
    let decoded = call_static(
        &program,
        "Ljava/net/URLDecoder;",
        "decode",
        &types,
        STRING,
        &words,
    );
    assert_eq!(decoded, string("å b&c"));
}

const SOCKET_CHANNEL: &str = "Ljava/nio/channels/SocketChannel;";
const SELECTOR: &str = "Ljava/nio/channels/Selector;";
const SELECTABLE_CHANNEL: &str = "Ljava/nio/channels/SelectableChannel;";
const SELECTION_KEY: &str = "Ljava/nio/channels/SelectionKey;";
const OP_READ: i32 = 1;
const OP_CONNECT: i32 = 8;

fn nio_call(
    program: &DexProgram,
    class: &str,
    signature: &str,
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    call_library(program, class, signature, arguments)
}

fn nio_value(
    program: &DexProgram,
    class: &str,
    signature: &str,
    arguments: Vec<DexValue>,
) -> DexValue {
    value_of(nio_call(program, class, signature, arguments))
}

fn nio_int(program: &DexProgram, class: &str, signature: &str, arguments: Vec<DexValue>) -> i32 {
    match nio_call(program, class, signature, arguments) {
        Some(DexExecutionResult::Int(value)) => value,
        other => panic!("expected an int from {signature}, got {other:?}"),
    }
}

fn nio_void(program: &DexProgram, class: &str, signature: &str, arguments: Vec<DexValue>) {
    assert_eq!(
        nio_call(program, class, signature, arguments),
        Some(DexExecutionResult::Void),
        "{signature} should return normally"
    );
}

fn loopback_address(program: &DexProgram, port: u16) -> DexValue {
    let address = program.allocate_object("Ljava/net/InetSocketAddress;".to_owned());
    assert_eq!(
        invoke(
            program,
            "Ljava/net/InetSocketAddress;",
            "<init>",
            "V",
            &["Ljava/lang/String;", "I"],
            vec![
                address.clone(),
                string("127.0.0.1"),
                DexValue::Int(i32::from(port))
            ],
        ),
        Some(DexExecutionResult::Void)
    );
    address
}

fn wrapped_buffer(program: &DexProgram, bytes: &[u8], capacity: usize) -> (DexValue, DexValue) {
    let array = program.allocate_filled_array(
        "[B".to_owned(),
        (0..capacity)
            .map(|index| DexValue::Int(i32::from(bytes.get(index).copied().unwrap_or(0) as i8)))
            .collect(),
    );
    let buffer = nio_value(
        program,
        "Ljava/nio/ByteBuffer;",
        "wrap([B)Ljava/nio/ByteBuffer;",
        vec![array.clone()],
    );
    (buffer, array)
}

fn array_prefix(program: &DexProgram, array: &DexValue, count: usize) -> Vec<u8> {
    (0..count)
        .map(|index| match program.array_get(array, index) {
            Some(DexValue::Int(value)) => value as u8,
            other => panic!("unexpected array element {other:?}"),
        })
        .collect()
}

fn select_ready_ops(program: &DexProgram, selector: &DexValue, key: &DexValue) -> i32 {
    let timeout = DexValue::Long(3000);
    let selected = nio_int(
        program,
        SELECTOR,
        "select(J)I",
        vec![selector.clone(), timeout.clone(), timeout],
    );
    assert_eq!(selected, 1, "the selector should report the one channel");
    let ready = nio_int(program, SELECTION_KEY, "readyOps()I", vec![key.clone()]);
    let keys = nio_value(
        program,
        SELECTOR,
        "selectedKeys()Ljava/util/Set;",
        vec![selector.clone()],
    );
    nio_void(program, "Ljava/util/Set;", "clear()V", vec![keys]);
    ready
}

#[test]
fn non_blocking_channel_connects_writes_and_reads_through_a_selector() {
    // cite: libcore SocketChannelImpl.java#connect, finishConnect, read, write
    // cite: libcore PollSelectorImpl.java#doSelect
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; 5];
        stream.read_exact(&mut request).expect("request");
        assert_eq!(&request, b"hello");
        stream.write_all(b"world").expect("reply");
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).expect("wait for close");
    });
    let channel = nio_value(
        &program,
        SOCKET_CHANNEL,
        "open()Ljava/nio/channels/SocketChannel;",
        vec![],
    );
    nio_value(
        &program,
        SELECTABLE_CHANNEL,
        "configureBlocking(Z)Ljava/nio/channels/SelectableChannel;",
        vec![channel.clone(), DexValue::Int(0)],
    );
    let selector = nio_value(
        &program,
        SELECTOR,
        "open()Ljava/nio/channels/Selector;",
        vec![],
    );
    let connected_at_once = nio_int(
        &program,
        SOCKET_CHANNEL,
        "connect(Ljava/net/SocketAddress;)Z",
        vec![channel.clone(), loopback_address(&program, port)],
    );
    assert_eq!(connected_at_once, 0, "a non-blocking connect is pending");
    let key = nio_value(
        &program,
        SELECTABLE_CHANNEL,
        "register(Ljava/nio/channels/Selector;I)Ljava/nio/channels/SelectionKey;",
        vec![channel.clone(), selector.clone(), DexValue::Int(OP_CONNECT)],
    );
    assert_eq!(select_ready_ops(&program, &selector, &key), OP_CONNECT);
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "finishConnect()Z",
            vec![channel.clone()]
        ),
        1
    );
    nio_value(
        &program,
        SELECTION_KEY,
        "interestOps(I)Ljava/nio/channels/SelectionKey;",
        vec![key.clone(), DexValue::Int(OP_READ)],
    );
    let (request, _) = wrapped_buffer(&program, b"hello", 5);
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "write(Ljava/nio/ByteBuffer;)I",
            vec![channel.clone(), request]
        ),
        5
    );
    assert_eq!(select_ready_ops(&program, &selector, &key), OP_READ);
    let (reply, reply_bytes) = wrapped_buffer(&program, b"", 16);
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "read(Ljava/nio/ByteBuffer;)I",
            vec![channel.clone(), reply]
        ),
        5
    );
    assert_eq!(array_prefix(&program, &reply_bytes, 5), b"world");
    nio_void(
        &program,
        "Ljava/nio/channels/spi/AbstractInterruptibleChannel;",
        "close()V",
        vec![channel],
    );
    nio_void(&program, SELECTOR, "close()V", vec![selector]);
    peer.join().expect("peer thread");
}

#[test]
fn blocking_channel_writes_reads_and_sees_the_peer_close() {
    // cite: libcore SocketChannelImpl.java#open, connect, read, write, isConnected
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; 4];
        stream.read_exact(&mut request).expect("request");
        assert_eq!(&request, b"ping");
        stream.write_all(b"pong").expect("reply");
    });
    let channel = nio_value(
        &program,
        SOCKET_CHANNEL,
        "open(Ljava/net/SocketAddress;)Ljava/nio/channels/SocketChannel;",
        vec![loopback_address(&program, port)],
    );
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "isConnected()Z",
            vec![channel.clone()]
        ),
        1
    );
    let (request, _) = wrapped_buffer(&program, b"ping", 4);
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "write(Ljava/nio/ByteBuffer;)I",
            vec![channel.clone(), request]
        ),
        4
    );
    let (reply, reply_bytes) = wrapped_buffer(&program, b"", 16);
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "read(Ljava/nio/ByteBuffer;)I",
            vec![channel.clone(), reply]
        ),
        4
    );
    assert_eq!(array_prefix(&program, &reply_bytes, 4), b"pong");
    peer.join().expect("peer thread");
    let (more, _) = wrapped_buffer(&program, b"", 16);
    assert_eq!(
        nio_int(
            &program,
            SOCKET_CHANNEL,
            "read(Ljava/nio/ByteBuffer;)I",
            vec![channel.clone(), more]
        ),
        -1
    );
    nio_void(
        &program,
        "Ljava/nio/channels/spi/AbstractInterruptibleChannel;",
        "close()V",
        vec![channel],
    );
}

#[test]
fn selector_wakeup_ends_a_parked_select_without_waiting_out_the_timeout() {
    // cite: libcore Selector.java#wakeup
    // cite: libcore PollSelectorImpl.java#doSelect, wakeup
    let program = DexProgram::new(Vec::new());
    let selector = nio_value(
        &program,
        SELECTOR,
        "open()Ljava/nio/channels/Selector;",
        vec![],
    );
    let worker = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:worker"));
    let started = std::time::Instant::now();
    let timeout = DexValue::Long(20_000);
    let parked = program.with_current_guest_thread(worker.clone(), || {
        nio_call(
            &program,
            SELECTOR,
            "select(J)I",
            vec![selector.clone(), timeout.clone(), timeout.clone()],
        )
    });
    let Some(DexExecutionResult::Parked(execution)) = parked else {
        panic!("an idle select on a worker thread must park, got {parked:?}");
    };
    nio_value(
        &program,
        SELECTOR,
        "wakeup()Ljava/nio/channels/Selector;",
        vec![selector.clone()],
    );
    let finished = program
        .with_current_guest_thread(worker, || program.complete_parked_call(execution, 0))
        .expect("the woken select finishes");
    assert_eq!(finished, DexExecutionResult::Int(0));
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "wakeup must end the select long before its timeout"
    );
    nio_void(&program, SELECTOR, "close()V", vec![selector]);
}

struct ParkedRead {
    peer: std::thread::JoinHandle<()>,
    channel: DexValue,
    worker: DexValue,
    execution: DexParkedExecution,
}

fn read_parked_on_worker(program: &DexProgram) -> ParkedRead {
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).expect("wait for close");
    });
    let channel = nio_value(
        program,
        SOCKET_CHANNEL,
        "open(Ljava/net/SocketAddress;)Ljava/nio/channels/SocketChannel;",
        vec![loopback_address(program, port)],
    );
    let (buffer, _) = wrapped_buffer(program, b"", 16);
    let worker = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:worker"));
    let parked = program.with_current_guest_thread(worker.clone(), || {
        nio_call(
            program,
            SOCKET_CHANNEL,
            "read(Ljava/nio/ByteBuffer;)I",
            vec![channel.clone(), buffer.clone()],
        )
    });
    let Some(DexExecutionResult::Parked(execution)) = parked else {
        panic!("an idle read on a worker thread must park, got {parked:?}");
    };
    ParkedRead {
        peer,
        channel,
        worker,
        execution,
    }
}

fn finish_parked_read(program: &DexProgram, read: ParkedRead) -> String {
    let finished = program
        .with_current_guest_thread(read.worker, || {
            program.complete_parked_call(read.execution, 0)
        })
        .expect("the read finishes");
    read.peer.join().expect("peer thread");
    thrown_class(Some(finished))
}

#[test]
fn closing_a_channel_from_another_thread_ends_a_parked_read() {
    // cite: libcore SocketChannelImpl.java#read, implCloseSelectableChannel
    // cite: libcore AbstractInterruptibleChannel.java#end
    let program = DexProgram::new(Vec::new());
    let read = read_parked_on_worker(&program);
    nio_void(
        &program,
        "Ljava/nio/channels/spi/AbstractInterruptibleChannel;",
        "close()V",
        vec![read.channel.clone()],
    );
    assert_eq!(
        finish_parked_read(&program, read),
        "Ljava/nio/channels/AsynchronousCloseException;"
    );
}

#[test]
fn interrupting_a_thread_closes_the_channel_it_is_blocked_on() {
    // cite: libcore Thread.java#interrupt, blockedOn
    // cite: libcore AbstractInterruptibleChannel.java#begin, end
    let program = DexProgram::new(Vec::new());
    let read = read_parked_on_worker(&program);
    nio_void(
        &program,
        "Ljava/lang/Thread;",
        "interrupt()V",
        vec![read.worker.clone()],
    );
    assert_eq!(
        finish_parked_read(&program, read),
        "Ljava/nio/channels/ClosedByInterruptException;"
    );
}

#[test]
fn channels_without_an_engine_implementation_say_so() {
    // cite: libcore SelectorProvider.java#openServerSocketChannel, openDatagramChannel, openPipe
    let program = DexProgram::new(Vec::new());
    for (class, signature) in [
        (
            "Ljava/nio/channels/ServerSocketChannel;",
            "open()Ljava/nio/channels/ServerSocketChannel;",
        ),
        (
            "Ljava/nio/channels/DatagramChannel;",
            "open()Ljava/nio/channels/DatagramChannel;",
        ),
        ("Ljava/nio/channels/Pipe;", "open()Ljava/nio/channels/Pipe;"),
    ] {
        assert_eq!(
            thrown_class(nio_call(&program, class, signature, vec![])),
            "Ljava/lang/UnsupportedOperationException;",
            "{class}"
        );
    }
}

#[test]
fn the_socket_view_of_a_channel_reports_its_peer_and_streams_bytes() {
    // cite: libcore SocketAdaptor.java#getPort, setTcpNoDelay, getTcpNoDelay, getInputStream, getOutputStream
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; 4];
        stream.read_exact(&mut request).expect("request");
        assert_eq!(&request, b"ping");
        stream.write_all(b"pong").expect("reply");
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).expect("wait for close");
    });
    let channel = nio_value(
        &program,
        SOCKET_CHANNEL,
        "open(Ljava/net/SocketAddress;)Ljava/nio/channels/SocketChannel;",
        vec![loopback_address(&program, port)],
    );
    let socket = nio_value(
        &program,
        SOCKET_CHANNEL,
        "socket()Ljava/net/Socket;",
        vec![channel.clone()],
    );
    assert_eq!(
        nio_int(
            &program,
            "Ljava/net/Socket;",
            "getPort()I",
            vec![socket.clone()]
        ),
        i32::from(port)
    );
    nio_void(
        &program,
        "Ljava/net/Socket;",
        "setTcpNoDelay(Z)V",
        vec![socket.clone(), DexValue::Int(1)],
    );
    assert_eq!(
        nio_int(
            &program,
            "Ljava/net/Socket;",
            "getTcpNoDelay()Z",
            vec![socket.clone()]
        ),
        1
    );
    let output = nio_value(
        &program,
        "Ljava/net/Socket;",
        "getOutputStream()Ljava/io/OutputStream;",
        vec![socket.clone()],
    );
    assert_eq!(
        write_all(&program, &output, b"ping"),
        Some(DexExecutionResult::Void)
    );
    let input = nio_value(
        &program,
        "Ljava/net/Socket;",
        "getInputStream()Ljava/io/InputStream;",
        vec![socket.clone()],
    );
    assert_eq!(read_into(&program, &input, 16), (4, b"pong".to_vec()));
    nio_void(&program, "Ljava/net/Socket;", "close()V", vec![socket]);
    peer.join().expect("peer thread");
}

#[test]
fn channel_connect_to_a_closed_port_throws_connect_exception() {
    // cite: libcore SocketChannelImpl.java#connect
    let program = DexProgram::new(Vec::new());
    let (listener, port) = local_listener();
    drop(listener);
    let result = nio_call(
        &program,
        SOCKET_CHANNEL,
        "open(Ljava/net/SocketAddress;)Ljava/nio/channels/SocketChannel;",
        vec![loopback_address(&program, port)],
    );
    assert_eq!(thrown_class(result), "Ljava/net/ConnectException;");
}
