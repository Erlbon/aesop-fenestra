use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use super::super::*;
use super::helpers::*;

const TEST_ONLY_CERT_DER: &[u8] = include_bytes!("fixtures/tls/test_only_localhost_cert.der");
const TEST_ONLY_KEY_PKCS8_DER: &[u8] =
    include_bytes!("fixtures/tls/test_only_localhost_key_pkcs8.der");

const SSL_CONTEXT: &str = "Ljavax/net/ssl/SSLContext;";
const SSL_SOCKET_FACTORY: &str = "Ljavax/net/ssl/SSLSocketFactory;";
const SSL_SOCKET: &str = "Ljavax/net/ssl/SSLSocket;";
const SSL_SESSION: &str = "Ljavax/net/ssl/DefaultSSLSession;";
const ACCEPT_ANY_TRUST_MANAGER: &str = "Ltest/AcceptAnyTrustManager;";
const UNSUPPORTED_PROTOCOL: &str = "TLSv1.1";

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

fn text_of(value: DexValue) -> String {
    match value {
        DexValue::String(text) => text.to_string(),
        other => panic!("expected a string, got {other:?}"),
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

fn string_array(program: &DexProgram, items: &[&str]) -> DexValue {
    program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        items.iter().map(|item| string(item)).collect(),
    )
}

fn accept_any_trust_manager_dex() -> Vec<u8> {
    const DEX_HEADER_SIZE: usize = 0x70;
    const STRING_ID_SIZE: usize = 4;
    const TYPE_ID_SIZE: usize = 4;
    const PROTO_ID_SIZE: usize = 12;
    const METHOD_ID_SIZE: usize = 8;
    const CLASS_DEF_SIZE: usize = 32;
    const ACC_PUBLIC: u32 = 1;

    let strings = [
        ACCEPT_ANY_TRUST_MANAGER,
        "Ljava/lang/Object;",
        "Ljavax/net/ssl/X509TrustManager;",
        "[Ljava/security/cert/X509Certificate;",
        "Ljava/lang/String;",
        "V",
        "VLL",
        "checkServerTrusted",
    ];
    let string_ids_off = DEX_HEADER_SIZE;
    let type_ids_off = string_ids_off + STRING_ID_SIZE * strings.len();
    let proto_ids_off = type_ids_off + TYPE_ID_SIZE * 6;
    let method_ids_off = proto_ids_off + PROTO_ID_SIZE;
    let class_defs_off = method_ids_off + METHOD_ID_SIZE;
    let data_off = class_defs_off + CLASS_DEF_SIZE;
    let mut data = vec![0; data_off];

    let parameters_off = data.len() as u32;
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&3u16.to_le_bytes());
    data.extend_from_slice(&4u16.to_le_bytes());
    let interfaces_off = data.len() as u32;
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    while data.len() % 4 != 0 {
        data.push(0);
    }

    let mut string_offsets = Vec::new();
    for value in strings {
        string_offsets.push(data.len() as u32);
        write_test_uleb128(&mut data, value.len() as u32);
        data.extend_from_slice(value.as_bytes());
        data.push(0);
    }

    let class_data_off = data.len() as u32;
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, 1);
    write_test_uleb128(&mut data, 0);
    write_test_uleb128(&mut data, ACC_PUBLIC);
    let code_off_index = data.len();
    data.extend_from_slice(&[0, 0]);

    while data.len() % 4 != 0 {
        data.push(0);
    }
    let code_off = data.len() as u32;
    assert!((0x80..0x4000).contains(&code_off));
    data[code_off_index] = ((code_off & 0x7f) as u8) | 0x80;
    data[code_off_index + 1] = (code_off >> 7) as u8;
    data.extend_from_slice(&3u16.to_le_bytes());
    data.extend_from_slice(&3u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(&0x000eu16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());

    let file_size = data.len() as u32;
    data[0..8].copy_from_slice(b"dex\n035\0");
    write_test_u32(&mut data, 32, file_size);
    write_test_u32(&mut data, 36, DEX_HEADER_SIZE as u32);
    write_test_u32(&mut data, 40, 0x1234_5678);
    write_test_u32(&mut data, 56, strings.len() as u32);
    write_test_u32(&mut data, 60, string_ids_off as u32);
    write_test_u32(&mut data, 64, 6);
    write_test_u32(&mut data, 68, type_ids_off as u32);
    write_test_u32(&mut data, 72, 1);
    write_test_u32(&mut data, 76, proto_ids_off as u32);
    write_test_u32(&mut data, 88, 1);
    write_test_u32(&mut data, 92, method_ids_off as u32);
    write_test_u32(&mut data, 96, 1);
    write_test_u32(&mut data, 100, class_defs_off as u32);
    write_test_u32(&mut data, 104, file_size - data_off as u32);
    write_test_u32(&mut data, 108, data_off as u32);

    for (index, offset) in string_offsets.iter().enumerate() {
        write_test_u32(&mut data, string_ids_off + index * STRING_ID_SIZE, *offset);
    }
    for index in 0..6 {
        write_test_u32(&mut data, type_ids_off + index * TYPE_ID_SIZE, index as u32);
    }
    write_test_u32(&mut data, proto_ids_off, 6);
    write_test_u32(&mut data, proto_ids_off + 4, 5);
    write_test_u32(&mut data, proto_ids_off + 8, parameters_off);
    write_test_u16(&mut data, method_ids_off, 0);
    write_test_u16(&mut data, method_ids_off + 2, 0);
    write_test_u32(&mut data, method_ids_off + 4, 7);
    write_test_u32(&mut data, class_defs_off, 0);
    write_test_u32(&mut data, class_defs_off + 4, ACC_PUBLIC);
    write_test_u32(&mut data, class_defs_off + 8, 1);
    write_test_u32(&mut data, class_defs_off + 12, interfaces_off);
    write_test_u32(&mut data, class_defs_off + 16, u32::MAX);
    write_test_u32(&mut data, class_defs_off + 24, class_data_off);
    data
}

fn program_with_accept_any_trust_manager() -> DexProgram {
    let dex_file = crate::dex::parse_dex_file("classes.dex", accept_any_trust_manager_dex())
        .expect("test DEX should parse");
    DexProgram::new(vec![dex_file])
}

fn test_only_tls_server_config() -> Arc<rustls::ServerConfig> {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let key = rustls::pki_types::PrivateKeyDer::try_from(TEST_ONLY_KEY_PKCS8_DER.to_vec())
        .expect("test-only private key");
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("protocol versions")
        .with_no_client_auth()
        .with_single_cert(
            vec![rustls::pki_types::CertificateDer::from(
                TEST_ONLY_CERT_DER.to_vec(),
            )],
            key,
        )
        .expect("test-only certificate and key");
    Arc::new(config)
}

fn local_tls_server(
    script: impl FnOnce(&mut rustls::Stream<'_, rustls::ServerConnection, TcpStream>) + Send + 'static,
) -> (u16, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local listener");
    let port = listener.local_addr().expect("local addr").port();
    let config = test_only_tls_server_config();
    let handle = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().expect("accept");
        tcp.set_read_timeout(Some(Duration::from_secs(10)))
            .expect("server read timeout");
        let mut connection = rustls::ServerConnection::new(config).expect("server connection");
        let mut stream = rustls::Stream::new(&mut connection, &mut tcp);
        script(&mut stream);
    });
    (port, handle)
}

fn connected_plain_socket(program: &DexProgram, port: u16) -> DexValue {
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

fn socket_factory(program: &DexProgram, trust_manager: Option<DexValue>) -> DexValue {
    let trust_managers = match trust_manager {
        Some(manager) => {
            program.allocate_filled_array("[Ljavax/net/ssl/TrustManager;".to_owned(), vec![manager])
        }
        None => DexValue::Null,
    };
    socket_factory_with(program, trust_managers, DexValue::Null)
}

fn socket_factory_with(program: &DexProgram, trust_managers: DexValue, null: DexValue) -> DexValue {
    let context = value_of(invoke(
        program,
        SSL_CONTEXT,
        "getInstance",
        SSL_CONTEXT,
        &["Ljava/lang/String;"],
        vec![string("TLS")],
    ));
    assert_eq!(
        invoke(
            program,
            SSL_CONTEXT,
            "init",
            "V",
            &[
                "[Ljavax/net/ssl/KeyManager;",
                "[Ljavax/net/ssl/TrustManager;",
                "Ljava/security/SecureRandom;"
            ],
            vec![context.clone(), null.clone(), trust_managers, null],
        ),
        Some(DexExecutionResult::Void)
    );
    value_of(invoke(
        program,
        SSL_CONTEXT,
        "getSocketFactory",
        SSL_SOCKET_FACTORY,
        &[],
        vec![context],
    ))
}

fn tls_socket(program: &DexProgram, factory: &DexValue, port: u16) -> (DexValue, DexValue) {
    let plain = connected_plain_socket(program, port);
    let secure = value_of(invoke(
        program,
        SSL_SOCKET_FACTORY,
        "createSocket",
        "Ljava/net/Socket;",
        &["Ljava/net/Socket;", "Ljava/lang/String;", "I", "Z"],
        vec![
            factory.clone(),
            plain.clone(),
            string("localhost"),
            DexValue::Int(i32::from(port)),
            DexValue::Int(1),
        ],
    ));
    (plain, secure)
}

fn session_text(program: &DexProgram, session: &DexValue, name: &str) -> String {
    text_of(value_of(invoke(
        program,
        SSL_SESSION,
        name,
        "Ljava/lang/String;",
        &[],
        vec![session.clone()],
    )))
}

fn stream_of(program: &DexProgram, socket: &DexValue, output: bool) -> DexValue {
    let (name, return_type) = if output {
        ("getOutputStream", "Ljava/io/OutputStream;")
    } else {
        ("getInputStream", "Ljava/io/InputStream;")
    };
    value_of(invoke(
        program,
        "Ljava/net/Socket;",
        name,
        return_type,
        &[],
        vec![socket.clone()],
    ))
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
fn tls_client_with_guest_trust_manager_handshakes_and_streams_over_test_only_certificate() {
    // cite: libcore SSLSocket.java#startHandshake, getSession
    // cite: libcore X509TrustManager.java#checkServerTrusted
    // cite: libcore SSLSocketFactory.java#createSocket
    // cite: libcore HttpsURLConnection.java#getHostnameVerifier
    let program = program_with_accept_any_trust_manager();
    let (port, server) = local_tls_server(|stream| {
        let mut request = [0u8; 4];
        stream.read_exact(&mut request).expect("read request");
        assert_eq!(&request, b"ping");
        stream.write_all(b"pong").expect("write reply");
        stream.flush().expect("flush reply");
    });
    let trust_manager = program.allocate_object(ACCEPT_ANY_TRUST_MANAGER.to_owned());
    let factory = socket_factory(&program, Some(trust_manager));
    let (_, secure) = tls_socket(&program, &factory, port);
    assert_eq!(
        invoke(
            &program,
            SSL_SOCKET,
            "startHandshake",
            "V",
            &[],
            vec![secure.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    let session = value_of(invoke(
        &program,
        SSL_SOCKET,
        "getSession",
        "Ljavax/net/ssl/SSLSession;",
        &[],
        vec![secure.clone()],
    ));
    assert_eq!(session_text(&program, &session, "getProtocol"), "TLSv1.3");
    assert!(session_text(&program, &session, "getCipherSuite").starts_with("TLS_"));
    assert_eq!(session_text(&program, &session, "getPeerHost"), "localhost");
    let chain = value_of(invoke(
        &program,
        SSL_SESSION,
        "getPeerCertificates",
        "[Ljava/security/cert/Certificate;",
        &[],
        vec![session.clone()],
    ));
    assert_eq!(program.array_len(&chain), Some(1));
    let certificate = program.array_get(&chain, 0).expect("leaf certificate");
    let encoded = value_of(invoke(
        &program,
        "Ljava/security/cert/Certificate;",
        "getEncoded",
        "[B",
        &[],
        vec![certificate.clone()],
    ));
    assert_eq!(program.array_len(&encoded), Some(TEST_ONLY_CERT_DER.len()));
    let alternative_names = value_of(invoke(
        &program,
        "Ljava/security/cert/X509Certificate;",
        "getSubjectAlternativeNames",
        "Ljava/util/Collection;",
        &[],
        vec![certificate],
    ));
    let names = contents(&program, &alternative_names);
    assert_eq!(names.len(), 2);
    let address = [string("https://localhost/")];
    let url = construct(
        &program,
        "Ljava/net/URL;",
        &["Ljava/lang/String;"],
        &address,
    );
    let connection = "Ljava/net/URLConnection;";
    let connection = call(&program, &url, "openConnection", &[], connection, &[]);
    let verifier = "Ljavax/net/ssl/HostnameVerifier;";
    let verifier = call(
        &program,
        &connection,
        "getHostnameVerifier",
        &[],
        verifier,
        &[],
    );
    for (host, named) in [("localhost", 1), ("example.org", 0)] {
        let types = ["Ljava/lang/String;", "Ljavax/net/ssl/SSLSession;"];
        let arguments = [string(host), session.clone()];
        assert_eq!(
            call(&program, &verifier, "verify", &types, "Z", &arguments),
            DexValue::Int(named),
            "{host}"
        );
    }
    let output = stream_of(&program, &secure, true);
    let input = stream_of(&program, &secure, false);
    assert_eq!(
        write_all(&program, &output, b"ping"),
        Some(DexExecutionResult::Void)
    );
    let (count, bytes) = read_into(&program, &input, 16);
    assert_eq!((count, bytes.as_slice()), (4, b"pong".as_slice()));
    server.join().expect("server thread");
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/Socket;",
            "close",
            "V",
            &[],
            vec![secure]
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn tls_client_with_default_trust_manager_rejects_unknown_issuer() {
    // cite: libcore TrustManagerFactory.java#getTrustManagers
    // cite: libcore X509TrustManager.java#checkServerTrusted
    let program = DexProgram::new(Vec::new());
    let (port, server) = local_tls_server(|stream| {
        let mut request = [0u8; 1];
        let _ = stream.read(&mut request);
    });
    let factory = socket_factory(&program, None);
    let (_, secure) = tls_socket(&program, &factory, port);
    let output = stream_of(&program, &secure, true);
    let outcome = invoke(
        &program,
        SSL_SOCKET,
        "startHandshake",
        "V",
        &[],
        vec![secure.clone()],
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljavax/net/ssl/SSLHandshakeException;"
    );
    let after = write_all(&program, &output, b"x");
    assert_eq!(thrown_class(after), "Ljava/net/SocketException;");
    server.join().expect("server thread");
}

#[test]
fn tls_client_negotiates_only_the_enabled_protocol() {
    // cite: libcore SSLSocket.java#setEnabledProtocols, getEnabledProtocols
    let program = program_with_accept_any_trust_manager();
    let (port, server) = local_tls_server(|stream| {
        let mut request = [0u8; 1];
        let _ = stream.read(&mut request);
    });
    let trust_manager = program.allocate_object(ACCEPT_ANY_TRUST_MANAGER.to_owned());
    let factory = socket_factory(&program, Some(trust_manager));
    let (_, secure) = tls_socket(&program, &factory, port);
    assert_eq!(
        thrown_class(invoke(
            &program,
            SSL_SOCKET,
            "setEnabledProtocols",
            "V",
            &["[Ljava/lang/String;"],
            vec![
                secure.clone(),
                string_array(&program, &[UNSUPPORTED_PROTOCOL])
            ],
        )),
        "Ljava/lang/IllegalArgumentException;"
    );
    assert_eq!(
        invoke(
            &program,
            SSL_SOCKET,
            "setEnabledProtocols",
            "V",
            &["[Ljava/lang/String;"],
            vec![secure.clone(), string_array(&program, &["TLSv1.2"])],
        ),
        Some(DexExecutionResult::Void)
    );
    let session = value_of(invoke(
        &program,
        SSL_SOCKET,
        "getSession",
        "Ljavax/net/ssl/SSLSession;",
        &[],
        vec![secure.clone()],
    ));
    assert_eq!(session_text(&program, &session, "getProtocol"), "TLSv1.2");
    let output = stream_of(&program, &secure, true);
    assert_eq!(
        write_all(&program, &output, b"x"),
        Some(DexExecutionResult::Void)
    );
    server.join().expect("server thread");
}

#[test]
fn tls_handshake_on_worker_thread_parks_until_the_server_answers() {
    // cite: libcore LockSupport.java#parkNanos
    // cite: libcore SSLSocket.java#startHandshake
    let program = program_with_accept_any_trust_manager();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local listener");
    let port = listener.local_addr().expect("local addr").port();
    let config = test_only_tls_server_config();
    let (go_send, go_receive) = std::sync::mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().expect("accept");
        go_receive.recv().expect("go signal");
        let mut connection = rustls::ServerConnection::new(config).expect("server connection");
        while connection.is_handshaking() {
            connection.complete_io(&mut tcp).expect("server handshake");
        }
        let mut hold = [0u8; 1];
        let _ = tcp.read(&mut hold);
    });
    let trust_manager = program.allocate_object(ACCEPT_ANY_TRUST_MANAGER.to_owned());
    let factory = socket_factory(&program, Some(trust_manager));
    let (_, secure) = tls_socket(&program, &factory, port);
    let worker = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:worker"));
    let parked = program.with_current_guest_thread(worker.clone(), || {
        invoke(
            &program,
            SSL_SOCKET,
            "startHandshake",
            "V",
            &[],
            vec![secure.clone()],
        )
    });
    assert!(
        matches!(parked, Some(DexExecutionResult::Parked(_))),
        "a handshake waiting for the server on a worker thread must park, got {parked:?}"
    );
    go_send.send(()).expect("signal server");
    let mut completed = None;
    for _ in 0..400 {
        let attempt = program.with_current_guest_thread(worker.clone(), || {
            invoke(
                &program,
                SSL_SOCKET,
                "startHandshake",
                "V",
                &[],
                vec![secure.clone()],
            )
        });
        if !matches!(attempt, Some(DexExecutionResult::Parked(_))) {
            completed = attempt;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(completed, Some(DexExecutionResult::Void));
    assert_eq!(
        invoke(
            &program,
            "Ljava/net/Socket;",
            "close",
            "V",
            &[],
            vec![secure]
        ),
        Some(DexExecutionResult::Void)
    );
    server.join().expect("server thread");
}

#[test]
#[ignore = "real network: run by hand with --ignored"]
fn tls_default_trust_manager_fetches_https_page_from_real_server_by_hand() {
    // cite: libcore SSLSocketFactory.java#createSocket
    // cite: libcore TrustManagerFactory.java#getTrustManagers
    let program = DexProgram::new(Vec::new());
    let factory = socket_factory(&program, None);
    let secure = value_of(invoke(
        &program,
        SSL_SOCKET_FACTORY,
        "createSocket",
        "Ljava/net/Socket;",
        &["Ljava/lang/String;", "I"],
        vec![factory, string("f-droid.org"), DexValue::Int(443)],
    ));
    let session = value_of(invoke(
        &program,
        SSL_SOCKET,
        "getSession",
        "Ljavax/net/ssl/SSLSession;",
        &[],
        vec![secure.clone()],
    ));
    println!(
        "protocol {}",
        session_text(&program, &session, "getProtocol")
    );
    println!(
        "cipher {}",
        session_text(&program, &session, "getCipherSuite")
    );
    let chain = value_of(invoke(
        &program,
        SSL_SESSION,
        "getPeerCertificates",
        "[Ljava/security/cert/Certificate;",
        &[],
        vec![session],
    ));
    let certificate = program.array_get(&chain, 0).expect("leaf certificate");
    let alternative_names = value_of(invoke(
        &program,
        "Ljava/security/cert/X509Certificate;",
        "getSubjectAlternativeNames",
        "Ljava/util/Collection;",
        &[],
        vec![certificate],
    ));
    let names = contents(&program, &alternative_names);
    println!("subject alternative names: {}", names.len());
    let output = stream_of(&program, &secure, true);
    let input = stream_of(&program, &secure, false);
    let request = "GET /repo/entry.json HTTP/1.1\r\nHost: f-droid.org\r\nConnection: close\r\n\r\n";
    assert_eq!(
        write_all(&program, &output, request.as_bytes()),
        Some(DexExecutionResult::Void)
    );
    let (count, bytes) = read_into(&program, &input, 64);
    println!(
        "status line bytes {count}: {}",
        String::from_utf8_lossy(&bytes)
    );
    assert!(bytes.starts_with(b"HTTP/1.1 "));
}

#[test]
fn ssl_context_rejects_unknown_protocol_and_uninitialized_socket_factory() {
    // cite: libcore SSLContext.java#getInstance, getSocketFactory
    let program = DexProgram::new(Vec::new());
    assert_eq!(
        thrown_class(invoke(
            &program,
            SSL_CONTEXT,
            "getInstance",
            SSL_CONTEXT,
            &["Ljava/lang/String;"],
            vec![string("NoSuchProtocol")],
        )),
        "Ljava/security/NoSuchAlgorithmException;"
    );
    let context = value_of(invoke(
        &program,
        SSL_CONTEXT,
        "getInstance",
        SSL_CONTEXT,
        &["Ljava/lang/String;"],
        vec![string("TLSv1.3")],
    ));
    assert_eq!(
        thrown_class(invoke(
            &program,
            SSL_CONTEXT,
            "getSocketFactory",
            SSL_SOCKET_FACTORY,
            &[],
            vec![context],
        )),
        "Ljava/lang/IllegalStateException;"
    );
}

const FDROID_LEAF_DER: &[u8] =
    include_bytes!("fixtures/tls/public_f_droid_org_leaf_2026_11_26.der");
const LETS_ENCRYPT_YR2_DER: &[u8] = include_bytes!("fixtures/tls/public_lets_encrypt_yr2.der");
const ISRG_ROOT_YR_CROSS_DER: &[u8] =
    include_bytes!("fixtures/tls/public_isrg_root_yr_cross_x1.der");
const KEY_STORE: &str = "Ljava/security/KeyStore;";
const CERTIFICATE_FACTORY: &str = "Ljava/security/cert/CertificateFactory;";
const TRUST_MANAGER_FACTORY: &str = "Ljavax/net/ssl/TrustManagerFactory;";

fn signed_bytes(program: &DexProgram, bytes: &[u8]) -> DexValue {
    program.allocate_filled_array(
        "[B".to_owned(),
        bytes
            .iter()
            .map(|byte| DexValue::Int(i32::from(*byte as i8)))
            .collect(),
    )
}

fn byte_stream(program: &DexProgram, bytes: &[u8]) -> DexValue {
    let array = signed_bytes(program, bytes);
    let stream = program.allocate_object("Ljava/io/ByteArrayInputStream;".to_owned());
    invoke(
        program,
        "Ljava/io/ByteArrayInputStream;",
        "<init>",
        "V",
        &["[B"],
        vec![stream.clone(), array],
    );
    stream
}

fn generate_certificate(program: &DexProgram, bytes: &[u8]) -> Option<DexExecutionResult> {
    let stream = byte_stream(program, bytes);
    generate_certificate_from(program, stream)
}

fn generate_certificate_from(program: &DexProgram, stream: DexValue) -> Option<DexExecutionResult> {
    let factory = value_of(invoke(
        program,
        CERTIFICATE_FACTORY,
        "getInstance",
        CERTIFICATE_FACTORY,
        &["Ljava/lang/String;"],
        vec![string("X.509")],
    ));
    invoke(
        program,
        CERTIFICATE_FACTORY,
        "generateCertificate",
        "Ljava/security/cert/Certificate;",
        &["Ljava/io/InputStream;"],
        vec![factory, stream],
    )
}

fn loaded_key_store(program: &DexProgram, store_type: &str) -> DexValue {
    let store = value_of(invoke(
        program,
        KEY_STORE,
        "getInstance",
        KEY_STORE,
        &["Ljava/lang/String;"],
        vec![string(store_type)],
    ));
    assert_eq!(
        invoke(
            program,
            KEY_STORE,
            "load",
            "V",
            &["Ljava/io/InputStream;", "[C"],
            vec![store.clone(), DexValue::Int(0), DexValue::Int(0)],
        ),
        Some(DexExecutionResult::Void)
    );
    store
}

fn set_certificate_entry(program: &DexProgram, store: &DexValue, alias: &str, der: &[u8]) {
    let certificate = value_of(generate_certificate(program, der));
    assert_eq!(
        invoke(
            program,
            KEY_STORE,
            "setCertificateEntry",
            "V",
            &["Ljava/lang/String;", "Ljava/security/cert/Certificate;"],
            vec![store.clone(), string(alias), certificate],
        ),
        Some(DexExecutionResult::Void)
    );
}

fn trust_managers_for(program: &DexProgram, store: DexValue) -> DexValue {
    let factory = value_of(invoke(
        program,
        TRUST_MANAGER_FACTORY,
        "getInstance",
        TRUST_MANAGER_FACTORY,
        &["Ljava/lang/String;"],
        vec![string("PKIX")],
    ));
    assert_eq!(
        invoke(
            program,
            TRUST_MANAGER_FACTORY,
            "init",
            "V",
            &["Ljava/security/KeyStore;"],
            vec![factory.clone(), store],
        ),
        Some(DexExecutionResult::Void)
    );
    value_of(invoke(
        program,
        TRUST_MANAGER_FACTORY,
        "getTrustManagers",
        "[Ljavax/net/ssl/TrustManager;",
        &[],
        vec![factory],
    ))
}

fn handshake_with_trust_managers(
    program: &DexProgram,
    trust_managers: DexValue,
) -> Option<DexExecutionResult> {
    let (port, server) = local_tls_server(|stream| {
        let mut request = [0u8; 1];
        let _ = stream.read(&mut request);
    });
    let factory = socket_factory_with(program, trust_managers, DexValue::Int(0));
    let (_, secure) = tls_socket(program, &factory, port);
    let outcome = invoke(
        program,
        SSL_SOCKET,
        "startHandshake",
        "V",
        &[],
        vec![secure.clone()],
    );
    invoke(
        program,
        "Ljava/net/Socket;",
        "close",
        "V",
        &[],
        vec![secure],
    );
    server.join().expect("server thread");
    outcome
}

#[test]
fn tls_trust_manager_from_app_key_store_trusts_exactly_its_certificates() {
    // cite: libcore KeyStore.java#getInstance, load, setCertificateEntry
    // cite: libcore TrustManagerFactory.java#init, getTrustManagers
    // cite: libcore SSLContext.java#init
    let program = DexProgram::new(Vec::new());
    let app_store = loaded_key_store(&program, "BKS");
    set_certificate_entry(&program, &app_store, "local", TEST_ONLY_CERT_DER);
    let trusted = trust_managers_for(&program, app_store);
    assert_eq!(
        handshake_with_trust_managers(&program, trusted),
        Some(DexExecutionResult::Void)
    );

    let empty_store = loaded_key_store(&program, "PKCS12");
    let empty = trust_managers_for(&program, empty_store);
    assert_eq!(
        thrown_class(handshake_with_trust_managers(&program, empty)),
        "Ljavax/net/ssl/SSLHandshakeException;"
    );

    let system_store = loaded_key_store(&program, "AndroidCAStore");
    let system = trust_managers_for(&program, system_store);
    assert_eq!(
        thrown_class(handshake_with_trust_managers(&program, system)),
        "Ljavax/net/ssl/SSLHandshakeException;"
    );

    let null_store = trust_managers_for(&program, DexValue::Int(0));
    assert_eq!(
        thrown_class(handshake_with_trust_managers(&program, null_store)),
        "Ljavax/net/ssl/SSLHandshakeException;"
    );
}

#[test]
fn app_key_store_does_not_trust_a_bundled_root_it_does_not_hold() {
    // cite: libcore TrustManagerFactory.java#init
    // cite: libcore X509TrustManager.java#checkServerTrusted
    use crate::framework::state::{verify_chain_at, TrustAnchors};
    let chain = vec![
        FDROID_LEAF_DER.to_vec(),
        LETS_ENCRYPT_YR2_DER.to_vec(),
        ISRG_ROOT_YR_CROSS_DER.to_vec(),
    ];
    let inside_validity =
        rustls::pki_types::UnixTime::since_unix_epoch(Duration::from_secs(1_796_083_200));
    assert_eq!(
        verify_chain_at(
            &chain,
            Some("f-droid.org"),
            &TrustAnchors::Bundled,
            inside_validity
        ),
        Ok(())
    );
    assert!(verify_chain_at(
        &chain,
        Some("f-droid.org"),
        &TrustAnchors::Certificates(vec![TEST_ONLY_CERT_DER.to_vec()]),
        inside_validity
    )
    .is_err());
    assert_eq!(
        verify_chain_at(
            &chain[..2],
            Some("f-droid.org"),
            &TrustAnchors::Certificates(vec![ISRG_ROOT_YR_CROSS_DER.to_vec()]),
            inside_validity
        ),
        Ok(())
    );
}

#[test]
fn key_store_and_certificate_factory_report_their_contract_errors() {
    // cite: libcore KeyStore.java#getInstance, setCertificateEntry
    // cite: libcore CertificateFactory.java#getInstance, generateCertificate
    let program = DexProgram::new(Vec::new());
    assert_eq!(
        thrown_class(invoke(
            &program,
            KEY_STORE,
            "getInstance",
            KEY_STORE,
            &["Ljava/lang/String;"],
            vec![string("NoSuchStore")],
        )),
        "Ljava/security/KeyStoreException;"
    );
    let unloaded = value_of(invoke(
        &program,
        KEY_STORE,
        "getInstance",
        KEY_STORE,
        &["Ljava/lang/String;"],
        vec![string("BKS")],
    ));
    let certificate = value_of(generate_certificate(&program, TEST_ONLY_CERT_DER));
    assert_eq!(
        thrown_class(invoke(
            &program,
            KEY_STORE,
            "setCertificateEntry",
            "V",
            &["Ljava/lang/String;", "Ljava/security/cert/Certificate;"],
            vec![unloaded, string("local"), certificate.clone()],
        )),
        "Ljava/security/KeyStoreException;"
    );
    assert_eq!(
        thrown_class(generate_certificate(&program, b"not a certificate")),
        "Ljava/security/cert/CertificateException;"
    );
    let encoded = text_of(value_of(invoke(
        &program,
        "Landroid/util/Base64;",
        "encodeToString",
        "Ljava/lang/String;",
        &["[B", "I"],
        vec![signed_bytes(&program, TEST_ONLY_CERT_DER), DexValue::Int(0)],
    )));
    let pem = format!("-----BEGIN CERTIFICATE-----\n{encoded}-----END CERTIFICATE-----\n");
    let two_certificates = byte_stream(&program, pem.repeat(2).as_bytes());
    for _ in 0..2 {
        let from_pem = value_of(generate_certificate_from(
            &program,
            two_certificates.clone(),
        ));
        assert_eq!(
            invoke(
                &program,
                "Ljava/security/cert/Certificate;",
                "equals",
                "Z",
                &["Ljava/lang/Object;"],
                vec![from_pem, certificate.clone()],
            ),
            Some(DexExecutionResult::Int(1))
        );
    }
}
