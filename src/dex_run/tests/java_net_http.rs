use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;

use super::super::*;
use super::helpers::*;

const STRING: &str = "Ljava/lang/String;";
const INPUT_STREAM: &str = "Ljava/io/InputStream;";

fn string(text: &str) -> DexValue {
    DexValue::String(Rc::from(text))
}

fn open(program: &DexProgram, spec: &str) -> DexValue {
    let url = construct(program, "Ljava/net/URL;", &[STRING], &[string(spec)]);
    call(
        program,
        &url,
        "openConnection",
        &[],
        "Ljava/net/URLConnection;",
        &[],
    )
}

fn header(program: &DexProgram, connection: &DexValue, name: &str) -> DexValue {
    call(
        program,
        connection,
        "getHeaderField",
        &[STRING],
        STRING,
        &[string(name)],
    )
}

fn response_code(program: &DexProgram, connection: &DexValue) -> DexValue {
    call(program, connection, "getResponseCode", &[], "I", &[])
}

fn input_stream(program: &DexProgram, connection: &DexValue) -> DexValue {
    call(
        program,
        connection,
        "getInputStream",
        &[],
        INPUT_STREAM,
        &[],
    )
}

fn read(program: &DexProgram, stream: &DexValue) -> std::result::Result<Vec<u8>, DexValue> {
    let buffer = program
        .allocate_array("[B".to_owned(), 64)
        .expect("byte array");
    match program.invoke_method(
        &test_method(INPUT_STREAM, "read", "I", &["[B"]),
        Some(&test_invocation(vec![stream.clone(), buffer.clone()])),
    ) {
        Some(DexExecutionResult::Int(count)) => Ok((0..count.max(0) as usize)
            .map(|index| match program.array_get(&buffer, index) {
                Some(DexValue::Int(value)) => value as u8,
                other => panic!("unexpected array element {other:?}"),
            })
            .collect()),
        Some(DexExecutionResult::Throw(exception)) => Err(exception),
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
    call(
        &program,
        &connection,
        "setRequestProperty",
        &[STRING, STRING],
        "V",
        &[string("Range"), string("bytes=100-107")],
    );
    assert_eq!(response_code(&program, &connection), DexValue::Int(206));
    assert_eq!(
        header(&program, &connection, "content-range"),
        string("bytes 100-107/200")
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
    call(
        &program,
        &stopped,
        "setInstanceFollowRedirects",
        &["Z"],
        "V",
        &[DexValue::Int(0)],
    );
    assert_eq!(response_code(&program, &stopped), DexValue::Int(302));
    assert_eq!(header(&program, &stopped, "Location"), string("../new"));

    let followed = open(&program, &format!("{origin}/old/a"));
    assert_eq!(response_code(&program, &followed), DexValue::Int(200));
    let stream = input_stream(&program, &followed);
    assert_eq!(read(&program, &stream), Ok(b"new".to_vec()));
    peer.join().expect("server");
}

// cite: libcore InputStreamReader.java#read
// cite: libcore StreamDecoder.java#implRead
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
    let reader = construct(
        &program,
        "Ljava/io/InputStreamReader;",
        &[INPUT_STREAM, STRING],
        &[stream, string("UTF-8")],
    );
    let characters = program
        .allocate_array("[C".to_owned(), 4)
        .expect("char array");
    let read_chars = |offset: i32, length: i32| {
        call(
            &program,
            &reader,
            "read",
            &["[C", "I", "I"],
            "I",
            &[
                characters.clone(),
                DexValue::Int(offset),
                DexValue::Int(length),
            ],
        )
    };
    assert_eq!(read_chars(0, 4), DexValue::Int(1));
    first_part_read.send(()).expect("signal server");
    assert_eq!(read_chars(1, 3), DexValue::Int(1));
    assert_eq!(program.array_get(&characters, 1), Some(DexValue::Int(0xF8)));
    peer.join().expect("server");
}
