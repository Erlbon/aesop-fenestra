use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use flate2::read::MultiGzDecoder;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::framework::state::provider;

use super::Failure;

const HOST: &str = "f-droid.org";
const PORT: u16 = 443;
const REPOSITORY: &str = "/repo";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_HEAD_BYTES: u64 = 16 * 1024;
const MAX_CHUNK_LINE_BYTES: u64 = 1024;

pub(super) fn get(name: &str) -> Result<Box<dyn Read>, Failure> {
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let stream = connect().map_err(|error| {
        Failure::new("offline", format!("{HOST} could not be reached: {error}"))
    })?;
    exchange(stream, HOST, roots, name)
}

fn connect() -> io::Result<TcpStream> {
    let mut failure = io::Error::from(ErrorKind::NotFound);
    for address in (HOST, PORT).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => {
                stream.set_read_timeout(Some(TRANSFER_TIMEOUT))?;
                stream.set_write_timeout(Some(TRANSFER_TIMEOUT))?;
                return Ok(stream);
            }
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

pub(super) fn exchange(
    stream: TcpStream,
    host: &'static str,
    roots: RootCertStore,
    name: &str,
) -> Result<Box<dyn Read>, Failure> {
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(tls_failure)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let server = ServerName::try_from(host).expect("the host is a valid name");
    let connection = ClientConnection::new(Arc::new(config), server).map_err(tls_failure)?;
    let mut stream = StreamOwned::new(connection, stream);
    let request = format!(
        "GET {REPOSITORY}{name} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: aesopfenestra/{}\r\nAccept-Encoding: gzip\r\nConnection: close\r\n\r\n",
        env!("CARGO_PKG_VERSION")
    );
    stream
        .write_all(request.as_bytes())
        .and_then(|()| stream.flush())
        .map_err(read_failure)?;
    read_response(BufReader::new(stream))
}

fn tls_failure(error: rustls::Error) -> Failure {
    Failure::new("server", format!("no secure connection to {HOST}: {error}"))
}

pub(super) fn read_failure(error: io::Error) -> Failure {
    match error.kind() {
        ErrorKind::UnexpectedEof => Failure::new(
            "truncated",
            format!("{HOST} closed the connection before everything had arrived"),
        ),
        ErrorKind::InvalidData | ErrorKind::InvalidInput => Failure::new(
            "server",
            format!("{HOST} gave an answer that cannot be trusted or read: {error}"),
        ),
        _ => Failure::new(
            "offline",
            format!("the connection to {HOST} was lost: {error}"),
        ),
    }
}

pub(super) fn read_response(mut stream: impl BufRead + 'static) -> Result<Box<dyn Read>, Failure> {
    let head = read_head(&mut stream).map_err(read_failure)?;
    let status = head
        .first()
        .filter(|line| line.starts_with("HTTP/1."))
        .and_then(|line| line.split(' ').nth(1))
        .unwrap_or("something that is not HTTP");
    match status {
        "200" => {}
        "404" | "410" => {
            return Err(Failure::new(
                "gone",
                format!("{HOST} no longer has this file"),
            ));
        }
        _ => return Err(Failure::new("server", format!("{HOST} answered {status}"))),
    }

    let unreadable = || read_failure(ErrorKind::InvalidData.into());
    let body: Box<dyn Read> = match (
        header(&head, "Transfer-Encoding"),
        header(&head, "Content-Length"),
    ) {
        (Some("chunked"), _) => Box::new(Body {
            stream,
            left: 0,
            chunked: true,
        }),
        (Some(_), _) => return Err(unreadable()),
        (None, Some(length)) => Box::new(Body {
            stream,
            left: length.parse().map_err(|_| unreadable())?,
            chunked: false,
        }),
        (None, None) => Box::new(stream),
    };
    match header(&head, "Content-Encoding") {
        None => Ok(body),
        Some("gzip") => Ok(Box::new(MultiGzDecoder::new(body))),
        Some(_) => Err(unreadable()),
    }
}

fn read_head(stream: &mut impl BufRead) -> io::Result<Vec<String>> {
    let mut stream = stream.take(MAX_HEAD_BYTES);
    let mut lines = Vec::new();
    loop {
        let line = read_line(&mut stream)?;
        if line.is_empty() {
            return Ok(lines);
        }
        lines.push(line);
    }
}

fn read_line(stream: &mut impl BufRead) -> io::Result<String> {
    let mut line = Vec::new();
    stream.read_until(b'\n', &mut line)?;
    if line.pop() != Some(b'\n') {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_owned())
}

fn header<'a>(head: &'a [String], name: &str) -> Option<&'a str> {
    head.iter()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}

struct Body<R> {
    stream: R,
    left: u64,
    chunked: bool,
}

impl<R: BufRead> Body<R> {
    fn start_chunk(&mut self) -> io::Result<()> {
        let mut line = read_line(&mut self.stream.by_ref().take(MAX_CHUNK_LINE_BYTES))?;
        if line.is_empty() {
            line = read_line(&mut self.stream.by_ref().take(MAX_CHUNK_LINE_BYTES))?;
        }
        let size = line.split(';').next().unwrap_or_default().trim();
        self.left =
            u64::from_str_radix(size, 16).map_err(|_| io::Error::from(ErrorKind::InvalidData))?;
        self.chunked = self.left > 0;
        Ok(())
    }
}

impl<R: BufRead> Read for Body<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 && self.chunked {
            self.start_chunk()?;
        }
        if self.left == 0 || buffer.is_empty() {
            return Ok(0);
        }
        let count = self.stream.by_ref().take(self.left).read(buffer)?;
        if count == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        self.left -= count as u64;
        Ok(count)
    }
}
