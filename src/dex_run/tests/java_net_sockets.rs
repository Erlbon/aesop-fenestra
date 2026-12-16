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
    program.invoke_builtin_method(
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
    let entries = program
        .framework()
        .collections
        .borrow()
        .list_entries
        .get_value(&proxies)
        .cloned()
        .expect("proxy list");
    assert_eq!(entries.len(), 1);
    let proxy_type = value_of(invoke(
        &program,
        "Ljava/net/Proxy;",
        "type",
        "Ljava/net/Proxy$Type;",
        &[],
        vec![entries[0].clone()],
    ));
    assert!(
        matches!(&proxy_type, DexValue::Reference(name) if name.ends_with("DIRECT")),
        "{proxy_type:?}"
    );
}

#[test]
fn math_floor_div_and_mod_take_wide_long_arguments_like_libcore() {
    // cite: libcore Math.java#floorDiv, floorMod
    let program = DexProgram::new(Vec::new());
    let wide = |x: i64, y: i64| {
        vec![
            DexValue::Long(x),
            DexValue::Long(x),
            DexValue::Long(y),
            DexValue::Long(y),
        ]
    };
    let div = value_of(invoke(
        &program,
        "Ljava/lang/Math;",
        "floorDiv",
        "J",
        &["J", "J"],
        wide(-7, 2),
    ));
    let modulo = value_of(invoke(
        &program,
        "Ljava/lang/Math;",
        "floorMod",
        "J",
        &["J", "J"],
        wide(-7, 2),
    ));
    assert_eq!(div, DexValue::Long(-4));
    assert_eq!(modulo, DexValue::Long(1));
    assert_eq!(
        thrown_class(invoke(
            &program,
            "Ljava/lang/Math;",
            "floorDiv",
            "J",
            &["J", "J"],
            wide(1, 0)
        )),
        "Ljava/lang/ArithmeticException;"
    );
}

#[test]
fn linked_blocking_queue_poll_with_zero_timeout_and_drain_to() {
    // cite: libcore LinkedBlockingQueue.java#poll, drainTo
    let program = DexProgram::new(Vec::new());
    let queue = program.allocate_object("Ljava/util/concurrent/LinkedBlockingQueue;".to_owned());
    let target = program.allocate_object("Ljava/util/ArrayList;".to_owned());
    for (class, receiver) in [
        ("Ljava/util/concurrent/LinkedBlockingQueue;", &queue),
        ("Ljava/util/ArrayList;", &target),
    ] {
        invoke(&program, class, "<init>", "V", &[], vec![receiver.clone()]);
    }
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
    let unit = DexValue::Reference(std::rc::Rc::from(
        "Ljava/util/concurrent/TimeUnit;.MILLISECONDS",
    ));
    let polled = |queue: &DexValue| {
        value_of(invoke(
            &program,
            "Ljava/util/concurrent/LinkedBlockingQueue;",
            "poll",
            "Ljava/lang/Object;",
            &["J", "Ljava/util/concurrent/TimeUnit;"],
            vec![
                queue.clone(),
                DexValue::Long(0),
                DexValue::Long(0),
                unit.clone(),
            ],
        ))
    };
    assert_eq!(polled(&queue), string("c"));
    assert_eq!(polled(&queue), DexValue::Null);
}
