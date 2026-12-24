use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;

use super::super::*;
use super::helpers::*;

const URL: &str = "Ljava/net/URL;";
const CONNECTION: &str = "Ljava/net/HttpURLConnection;";
const STRING: &str = "Ljava/lang/String;";
const INPUT_STREAM: &str = "Ljava/io/InputStream;";

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexExecutionResult {
    program
        .invoke_builtin_method(
            &test_method(class, name, return_type, parameters),
            Some(&test_invocation(arguments)),
        )
        .unwrap_or_else(|| panic!("{class}.{name} is not implemented"))
}

fn string(text: &str) -> DexValue {
    DexValue::String(Rc::from(text))
}

fn open(program: &DexProgram, spec: &str) -> DexValue {
    let url = program.allocate_object(URL.to_owned());
    invoke(
        program,
        URL,
        "<init>",
        "V",
        &[STRING],
        vec![url.clone(), string(spec)],
    );
    match invoke(
        program,
        URL,
        "openConnection",
        "Ljava/net/URLConnection;",
        &[],
        vec![url],
    ) {
        DexExecutionResult::Value(connection) => connection,
        other => panic!("expected a connection, got {other:?}"),
    }
}

fn header(program: &DexProgram, connection: &DexValue, name: &str) -> DexExecutionResult {
    invoke(
        program,
        CONNECTION,
        "getHeaderField",
        STRING,
        &[STRING],
        vec![connection.clone(), string(name)],
    )
}

fn response_code(program: &DexProgram, connection: &DexValue) -> DexExecutionResult {
    invoke(
        program,
        CONNECTION,
        "getResponseCode",
        "I",
        &[],
        vec![connection.clone()],
    )
}

fn input_stream(program: &DexProgram, connection: &DexValue) -> DexValue {
    match invoke(
        program,
        CONNECTION,
        "getInputStream",
        INPUT_STREAM,
        &[],
        vec![connection.clone()],
    ) {
        DexExecutionResult::Value(stream) => stream,
        other => panic!("expected a stream, got {other:?}"),
    }
}

fn read(program: &DexProgram, stream: &DexValue) -> std::result::Result<Vec<u8>, DexValue> {
    let buffer = program
        .allocate_array("[B".to_owned(), 64)
        .expect("byte array");
    match invoke(
        program,
        INPUT_STREAM,
        "read",
        "I",
        &["[B"],
        vec![stream.clone(), buffer.clone()],
    ) {
        DexExecutionResult::Int(count) => Ok((0..count.max(0) as usize)
            .map(|index| match program.array_get(&buffer, index) {
                Some(DexValue::Int(value)) => value as u8,
                other => panic!("unexpected array element {other:?}"),
            })
            .collect()),
        DexExecutionResult::Throw(exception) => Err(exception),
        other => panic!("expected a read result, got {other:?}"),
    }
}

fn read_request(peer: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut byte = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") {
        peer.read_exact(&mut byte).expect("request byte");
        request.push(byte[0]);
    }
    String::from_utf8(request).expect("request text")
}

fn serve<T: Send + 'static>(
    peer: impl FnOnce(TcpListener) -> T + Send + 'static,
) -> (String, std::thread::JoinHandle<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("local addr").port();
    (
        format!("http://127.0.0.1:{port}"),
        std::thread::spawn(move || peer(listener)),
    )
}

// cite: libcore URLConnection.java#setRequestProperty, getInputStream, getHeaderField
// cite: libcore InputStream.java#read
#[test]
fn http_range_answer_is_readable_before_the_server_has_sent_all_of_it() {
    let program = DexProgram::new(Vec::new());
    let (first_part_read, wait_for_reader) = std::sync::mpsc::channel::<()>();
    let (origin, peer) = serve(move |listener| {
        let (mut peer, _) = listener.accept().expect("accept");
        let request = read_request(&mut peer);
        peer.write_all(
            b"HTTP/1.1 206 Partial Content\r\nContent-Length: 8\r\nContent-Range: bytes 100-107/200\r\n\r\nabcd",
        )
        .expect("first part");
        wait_for_reader.recv().expect("reader signal");
        peer.write_all(b"efgh").expect("second part");
        request
    });

    let connection = open(&program, &format!("{origin}/video.mov"));
    invoke(
        &program,
        CONNECTION,
        "setRequestProperty",
        "V",
        &[STRING, STRING],
        vec![connection.clone(), string("Range"), string("bytes=100-107")],
    );
    assert_eq!(
        response_code(&program, &connection),
        DexExecutionResult::Int(206)
    );
    assert_eq!(
        header(&program, &connection, "content-range"),
        DexExecutionResult::Value(string("bytes 100-107/200"))
    );
    let stream = input_stream(&program, &connection);
    assert_eq!(read(&program, &stream), Ok(b"abcd".to_vec()));
    first_part_read.send(()).expect("signal server");
    assert_eq!(read(&program, &stream), Ok(b"efgh".to_vec()));
    assert_eq!(read(&program, &stream), Ok(Vec::new()));

    let request = peer.join().expect("server");
    assert!(request.contains("Range: bytes=100-107\r\n"), "{request}");
}

// cite: libcore URLConnection.java#getInputStream
#[test]
fn http_answer_cut_short_is_an_error_and_not_an_end_of_stream() {
    let program = DexProgram::new(Vec::new());
    let (origin, peer) = serve(|listener| {
        let (mut peer, _) = listener.accept().expect("accept");
        read_request(&mut peer);
        peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\nabcd")
            .expect("half an answer");
    });

    let connection = open(&program, &origin);
    let stream = input_stream(&program, &connection);
    assert_eq!(read(&program, &stream), Ok(b"abcd".to_vec()));
    let exception = read(&program, &stream).expect_err("a cut answer must throw");
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/net/SocketException;")
    );
    peer.join().expect("server");
}

// cite: libcore URL.java#toString, toExternalForm
#[test]
fn url_text_is_its_address() {
    let program = DexProgram::new(Vec::new());
    let url = program.allocate_object(URL.to_owned());
    let spec = string("https://example.com/a/video.mov?x=1");
    invoke(
        &program,
        URL,
        "<init>",
        "V",
        &[STRING],
        vec![url.clone(), spec.clone()],
    );
    assert_eq!(
        invoke(&program, URL, "toString", STRING, &[], vec![url]),
        DexExecutionResult::Value(spec)
    );
}

// cite: libcore HttpURLConnection.java#setInstanceFollowRedirects
#[test]
fn http_redirect_is_followed_only_when_the_connection_asks_for_it() {
    let program = DexProgram::new(Vec::new());
    let (origin, peer) = serve(|listener| {
        for _ in 0..3 {
            let (mut peer, _) = listener.accept().expect("accept");
            let answer: &[u8] = if read_request(&mut peer).starts_with("GET /old/a ") {
                b"HTTP/1.1 302 Found\r\nLocation: ../new\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            } else {
                b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nnew"
            };
            peer.write_all(answer).expect("answer");
        }
    });

    let stopped = open(&program, &format!("{origin}/old/a"));
    invoke(
        &program,
        CONNECTION,
        "setInstanceFollowRedirects",
        "V",
        &["Z"],
        vec![stopped.clone(), DexValue::Int(0)],
    );
    assert_eq!(
        response_code(&program, &stopped),
        DexExecutionResult::Int(302)
    );
    assert_eq!(
        header(&program, &stopped, "Location"),
        DexExecutionResult::Value(string("../new"))
    );

    let followed = open(&program, &format!("{origin}/old/a"));
    assert_eq!(
        response_code(&program, &followed),
        DexExecutionResult::Int(200)
    );
    let stream = input_stream(&program, &followed);
    assert_eq!(read(&program, &stream), Ok(b"new".to_vec()));
    peer.join().expect("server");
}

// cite: libcore InputStreamReader.java#read
#[test]
fn http_text_split_inside_a_character_is_read_whole() {
    let program = DexProgram::new(Vec::new());
    let (first_part_read, wait_for_reader) = std::sync::mpsc::channel::<()>();
    let (origin, peer) = serve(move |listener| {
        let (mut peer, _) = listener.accept().expect("accept");
        read_request(&mut peer);
        peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\na\xC3")
            .expect("first part");
        wait_for_reader.recv().expect("reader signal");
        peer.write_all(b"\xB8").expect("second part");
    });

    let connection = open(&program, &origin);
    let stream = input_stream(&program, &connection);
    let characters = program
        .allocate_array("[C".to_owned(), 4)
        .expect("char array");
    assert_eq!(
        program
            .fw()
            .reader_read_char_buffer(&stream, &characters, 0, 4),
        Some(1)
    );
    first_part_read.send(()).expect("signal server");
    assert_eq!(
        program
            .fw()
            .reader_read_char_buffer(&stream, &characters, 1, 3),
        Some(1)
    );
    assert_eq!(program.array_get(&characters, 1), Some(DexValue::Int(0xF8)));
    peer.join().expect("server");
}
