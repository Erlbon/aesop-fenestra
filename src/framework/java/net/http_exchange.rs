use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::time::{Duration, Instant};

use crate::framework::android::net::security_config::{CertificateSource, NetworkSecurityConfig};
use crate::framework::android::util::base64::base64_encode;
use crate::framework::java::security::cert::factory::read_certificates;
use crate::framework::javax::net::ssl::SSL_HANDSHAKE_EXCEPTION;

use super::errors::{
    CONNECT_EXCEPTION, IO_EXCEPTION, SOCKET_TIMEOUT_EXCEPTION, UNKNOWN_HOST_EXCEPTION,
};
use super::url_resolve::{resolve_url, uri_host_from_string};
use super::PROTOCOL_EXCEPTION;

const CHUNK_BYTES: usize = 64 * 1024;
const QUEUED_CHUNKS: usize = 16;
const MAX_REDIRECTS: usize = 20;
const HEAD_END: &[u8] = b"\r\n\r\n";
const CURL_HOST_NOT_RESOLVED: i32 = 6;
const CURL_CONNECT_FAILED: i32 = 7;
const CURL_TIMED_OUT: i32 = 28;
const CURL_SSL_CONNECT_ERROR: i32 = 35;
const CURL_CERTIFICATE_UNTRUSTED: i32 = 60;

#[derive(Debug, Clone)]
pub(crate) struct HttpRequest {
    pub(crate) url: String,
    pub(crate) method: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Option<Vec<u8>>,
    pub(crate) connect_timeout_millis: Option<i32>,
    pub(crate) read_timeout_millis: Option<i32>,
    pub(crate) follow_redirects: bool,
    pub(crate) proxy: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HttpHead {
    pub(crate) status_line: String,
    pub(crate) status_code: i32,
    pub(crate) fields: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HttpFailure {
    pub(crate) class_descriptor: &'static str,
    pub(crate) message: String,
}

pub(crate) enum HeadStep {
    Ready(HttpHead),
    WouldBlock,
    Failed(HttpFailure),
}

pub(crate) enum BodyStep {
    Bytes(Vec<u8>),
    Eof,
    WouldBlock,
    Error(String),
}

pub(crate) struct HttpExchange {
    request: HttpRequest,
    security: Rc<NetworkSecurityConfig>,
    untried_sources: VecDeque<CertificateSource>,
    transfer: Option<Transfer>,
    received: Vec<u8>,
    head: Option<HttpHead>,
    failure: Option<HttpFailure>,
    redirects: usize,
    waiting_since: Instant,
}

impl HttpExchange {
    pub(crate) fn start(request: HttpRequest, security: Rc<NetworkSecurityConfig>) -> Self {
        let mut exchange = Self {
            request,
            security,
            untried_sources: VecDeque::new(),
            transfer: None,
            received: Vec::new(),
            head: None,
            failure: None,
            redirects: 0,
            waiting_since: Instant::now(),
        };
        exchange.open_url();
        exchange
    }

    pub(crate) fn url(&self) -> &str {
        &self.request.url
    }

    pub(crate) fn redirected(&self) -> bool {
        self.redirects > 0
    }

    pub(crate) fn read_timeout_millis(&self) -> i32 {
        self.request.read_timeout_millis.unwrap_or(0)
    }

    pub(crate) fn close(&mut self) {
        self.transfer = None;
        self.received = Vec::new();
    }

    fn open_url(&mut self) {
        let is_http = self.request.url.split_once(':').is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        });
        if !is_http {
            self.fail(
                PROTOCOL_EXCEPTION,
                format!("unsupported URL scheme: {}", self.request.url),
            );
            return;
        }
        let host = uri_host_from_string(&self.request.url).unwrap_or_default();
        self.untried_sources = self.security.certificate_sources(&host).into();
        self.open_with_next_source();
    }

    // cite: frameworks-base NetworkSecurityConfig.java#findTrustAnchorByIssuerAndSignature
    fn open_with_next_source(&mut self) -> bool {
        let Some(source) = self.untried_sources.pop_front() else {
            return false;
        };
        self.received.clear();
        self.waiting_since = Instant::now();
        match Transfer::spawn(&self.request, &source) {
            Ok(transfer) => self.transfer = Some(transfer),
            Err(message) => self.fail(IO_EXCEPTION, message),
        }
        true
    }

    fn fail(&mut self, class_descriptor: &'static str, message: String) {
        self.transfer = None;
        self.failure = Some(HttpFailure {
            class_descriptor,
            message,
        });
    }

    // cite: libcore HttpURLConnection.java#getResponseCode
    pub(crate) fn head_step(&mut self) -> HeadStep {
        loop {
            if let Some(failure) = &self.failure {
                return HeadStep::Failed(failure.clone());
            }
            if let Some(head) = &self.head {
                return HeadStep::Ready(head.clone());
            }
            if let Some(end) = find(&self.received, HEAD_END) {
                let block: Vec<u8> = self.received.drain(..end + HEAD_END.len()).collect();
                self.accept_head(&String::from_utf8_lossy(&block[..end]));
                continue;
            }
            let Some(transfer) = &mut self.transfer else {
                self.fail(IO_EXCEPTION, "Connection closed".to_owned());
                continue;
            };
            match transfer.chunks.try_recv() {
                Ok(bytes) => {
                    self.received.extend_from_slice(&bytes);
                    self.waiting_since = Instant::now();
                }
                Err(TryRecvError::Empty) => {
                    if !self.head_timed_out() {
                        return HeadStep::WouldBlock;
                    }
                    self.fail(SOCKET_TIMEOUT_EXCEPTION, "timeout".to_owned());
                }
                Err(TryRecvError::Disconnected) => {
                    let (code, message) = transfer.finish();
                    self.fail_transfer(code, message);
                }
            }
        }
    }

    // cite: libcore URLConnection.java#setConnectTimeout, setReadTimeout
    fn head_timed_out(&self) -> bool {
        let (Some(connect), Some(read)) = (
            self.request.connect_timeout_millis,
            self.request.read_timeout_millis,
        ) else {
            return false;
        };
        self.waiting_since.elapsed() >= Duration::from_millis(connect as u64 + read as u64)
    }

    fn fail_transfer(&mut self, code: Option<i32>, message: String) {
        if code == Some(CURL_CERTIFICATE_UNTRUSTED) && self.open_with_next_source() {
            return;
        }
        let class_descriptor = match code {
            Some(CURL_SSL_CONNECT_ERROR | CURL_CERTIFICATE_UNTRUSTED) => SSL_HANDSHAKE_EXCEPTION,
            Some(CURL_HOST_NOT_RESOLVED) => UNKNOWN_HOST_EXCEPTION,
            Some(CURL_CONNECT_FAILED) => CONNECT_EXCEPTION,
            Some(CURL_TIMED_OUT) => SOCKET_TIMEOUT_EXCEPTION,
            _ => IO_EXCEPTION,
        };
        let message = if message.is_empty() {
            format!("unexpected end of stream on {}", self.request.url)
        } else {
            message
        };
        self.fail(class_descriptor, message);
    }

    fn accept_head(&mut self, block: &str) {
        let Some(head) = parse_head(block) else {
            self.fail(
                PROTOCOL_EXCEPTION,
                format!(
                    "Unexpected status line: {}",
                    block.lines().next().unwrap_or("")
                ),
            );
            return;
        };
        if (100..200).contains(&head.status_code) {
            return;
        }
        match self.redirect_target(&head) {
            Some(target) => self.follow_redirect(target, head.status_code),
            None => self.head = Some(head),
        }
    }

    // cite: libcore HttpURLConnection.java#setInstanceFollowRedirects
    fn redirect_target(&self, head: &HttpHead) -> Option<String> {
        if !self.request.follow_redirects || !matches!(head.status_code, 300..=303 | 307 | 308) {
            return None;
        }
        resolve_url(&self.request.url, head.field("Location")?)
    }

    fn follow_redirect(&mut self, target: String, status_code: i32) {
        self.redirects += 1;
        if self.redirects > MAX_REDIRECTS {
            self.fail(
                PROTOCOL_EXCEPTION,
                format!("Too many follow-up requests: {}", self.redirects),
            );
            return;
        }
        if uri_host_from_string(&target) != uri_host_from_string(&self.request.url) {
            self.request.headers.retain(|(name, _)| {
                !name.eq_ignore_ascii_case("Authorization") && !name.eq_ignore_ascii_case("Cookie")
            });
        }
        if status_code < 307 && self.request.method != "HEAD" {
            self.request.method = "GET".to_owned();
            self.request.body = None;
        }
        self.request.url = target;
        self.open_url();
    }

    pub(crate) fn body_step(&mut self) -> BodyStep {
        if !self.received.is_empty() {
            return BodyStep::Bytes(std::mem::take(&mut self.received));
        }
        let Some(transfer) = &mut self.transfer else {
            return BodyStep::Error("closed".to_owned());
        };
        match transfer.chunks.try_recv() {
            Ok(bytes) => BodyStep::Bytes(bytes),
            Err(TryRecvError::Empty) => BodyStep::WouldBlock,
            Err(TryRecvError::Disconnected) => match transfer.finish() {
                (Some(0), _) => BodyStep::Eof,
                (_, message) => BodyStep::Error(message),
            },
        }
    }
}

impl HttpHead {
    // cite: libcore URLConnection.java#getHeaderField
    pub(crate) fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .rev()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

// cite: libcore HttpURLConnection.java#getResponseCode
fn parse_head(block: &str) -> Option<HttpHead> {
    let mut lines = block.split("\r\n");
    let status_line = lines.next()?;
    if !status_line.starts_with("HTTP/") {
        return None;
    }
    let status_code = status_line.split(' ').nth(1)?.parse().ok()?;
    let fields = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
        .collect();
    Some(HttpHead {
        status_line: status_line.to_owned(),
        status_code,
        fields,
    })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

struct Transfer {
    child: Child,
    chunks: Receiver<Vec<u8>>,
    certificate_file: Option<CertificateFile>,
}

impl Transfer {
    fn spawn(request: &HttpRequest, source: &CertificateSource) -> Result<Self, String> {
        let certificate_file = match source {
            CertificateSource::System => None,
            CertificateSource::Resource(bytes) => Some(CertificateFile::write(bytes)?),
        };
        let mut command = Command::new("curl");
        command
            .args(["--silent", "--show-error", "--http1.1", "--no-buffer"])
            .args(["--globoff", "--suppress-connect-headers"]);
        if let Some(millis) = request.connect_timeout_millis {
            command
                .arg("--connect-timeout")
                .arg(format!("{:.3}", f64::from(millis) / 1000.0));
        }
        if let Some(proxy) = &request.proxy {
            command.arg("--proxy").arg(proxy);
        }
        if let Some(file) = &certificate_file {
            command.arg("--cacert").arg(&file.path);
        }
        match request.method.as_str() {
            "HEAD" => {
                command.arg("--head");
            }
            "GET" => {
                command.arg("--include");
            }
            method => {
                command.arg("--include").arg("--request").arg(method);
            }
        }
        for (name, value) in &request.headers {
            command.arg("--header").arg(format!("{name}: {value}"));
        }
        if request.body.is_some() {
            command.arg("--data-binary").arg("@-");
        }

        let transport_error =
            |error: std::io::Error| format!("host HTTP transport unavailable: {error}");
        let mut child = command
            .arg("--")
            .arg(&request.url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(transport_error)?;
        let (sender, chunks) = sync_channel(QUEUED_CHUNKS);
        if let Some(stdout) = child.stdout.take() {
            std::thread::spawn(move || forward_chunks(stdout, &sender));
        }
        let stdin = child.stdin.take();
        let transfer = Self {
            child,
            chunks,
            certificate_file,
        };
        if let (Some(mut stdin), Some(body)) = (stdin, &request.body) {
            stdin.write_all(body).map_err(transport_error)?;
        }
        Ok(transfer)
    }

    fn finish(&mut self) -> (Option<i32>, String) {
        let mut message = String::new();
        if let Some(mut stderr) = self.child.stderr.take() {
            let _ = stderr.read_to_string(&mut message);
        }
        let code = self.child.wait().ok().and_then(|status| status.code());
        self.certificate_file = None;
        (code, message.trim().to_owned())
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn forward_chunks(mut stdout: impl Read, sender: &SyncSender<Vec<u8>>) {
    let mut chunk = vec![0; CHUNK_BYTES];
    while let Ok(count @ 1..) = stdout.read(&mut chunk) {
        if sender.send(chunk[..count].to_vec()).is_err() {
            return;
        }
    }
}

struct CertificateFile {
    path: PathBuf,
}

impl CertificateFile {
    // cite: frameworks-base ResourceCertificateSource.java#ensureInitialized
    fn write(bytes: &[u8]) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut pem = Vec::new();
        for der in read_certificates(bytes)? {
            pem.extend_from_slice(b"-----BEGIN CERTIFICATE-----\n");
            pem.extend_from_slice(&base64_encode(&der, 0));
            pem.extend_from_slice(b"-----END CERTIFICATE-----\n");
        }
        let path = std::env::temp_dir().join(format!(
            "aesopfenestra-ca-{}-{}.pem",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, pem).map_err(|error| error.to_string())?;
        Ok(Self { path })
    }
}

impl Drop for CertificateFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
