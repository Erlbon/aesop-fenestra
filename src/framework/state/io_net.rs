use crate::framework::reachability::{holds, holds_nothing, Pass};
use std::collections::HashMap;
use std::io::{ErrorKind, Read};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::dex_interpreter::DexValue;
use crate::framework::android::net::security_config::NetworkSecurityConfig;
use crate::framework::java::net::channels::NioDescriptors;
use crate::framework::java::net::http_exchange::{BodyStep, HttpExchange};

use super::{TlsSession, TlsStep, TrustAnchors};

pub(crate) type SharedTcpStream = Arc<Mutex<TcpStream>>;

pub(crate) struct IoNetState {
    pub(crate) input_stream_values: HashMap<String, InputStreamState>,
    pub(crate) unencoded_stream_bytes: HashMap<String, Vec<u8>>,
    pub(crate) json_readers:
        HashMap<String, crate::framework::android::util::json_reader::JsonReaderState>,
    pub(crate) sax_parsers: HashMap<i64, SaxParser>,
    pub(crate) sax_attributes: HashMap<i64, Vec<SaxAttribute>>,
    pub(crate) server_sockets: HashMap<String, TcpListener>,
    pub(crate) sockets: HashMap<String, SharedTcpStream>,
    pub(crate) socket_options: HashMap<String, SocketOptions>,
    pub(crate) socket_input_streams: HashMap<String, String>,
    pub(crate) socket_output_streams: HashMap<String, String>,
    pub(crate) pending_ops: HashMap<String, PendingOp>,
    pub(crate) nio_descriptors: NioDescriptors,
    pub(crate) pending_values: HashMap<String, DexValue>,
    pub(crate) tls_sessions: HashMap<String, TlsSession>,
    pub(crate) ssl_contexts: HashMap<String, SslContextState>,
    pub(crate) key_stores: HashMap<String, KeyStoreState>,
    pub(crate) trust_anchors: HashMap<String, TrustAnchors>,
    pub(crate) http_exchanges: HashMap<String, HttpExchange>,
    pub(crate) network_security: Option<Rc<NetworkSecurityConfig>>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct KeyStoreState {
    pub(crate) store_type: String,
    pub(crate) loaded: bool,
    pub(crate) certificates: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SslContextState {
    pub(crate) protocol: String,
    pub(crate) initialized: bool,
    pub(crate) trust_manager: Option<DexValue>,
}

pub(crate) struct SaxParser {
    pub(crate) encoding: DexValue,
    pub(crate) namespaces: bool,
    pub(crate) bytes: Vec<u8>,
    pub(crate) chars: Vec<u16>,
    pub(crate) line: i32,
    pub(crate) column: i32,
}

#[derive(Clone)]
pub(crate) struct SaxAttribute {
    pub(crate) uri: String,
    pub(crate) local_name: String,
    pub(crate) qualified_name: String,
    pub(crate) value: String,
}

impl IoNetState {
    pub(crate) fn new() -> Self {
        Self {
            input_stream_values: HashMap::new(),
            unencoded_stream_bytes: HashMap::new(),
            json_readers: HashMap::new(),
            sax_parsers: HashMap::new(),
            sax_attributes: HashMap::new(),
            server_sockets: HashMap::new(),
            sockets: HashMap::new(),
            socket_options: HashMap::new(),
            socket_input_streams: HashMap::new(),
            socket_output_streams: HashMap::new(),
            pending_ops: HashMap::new(),
            nio_descriptors: NioDescriptors::default(),
            pending_values: HashMap::new(),
            tls_sessions: HashMap::new(),
            ssl_contexts: HashMap::new(),
            key_stores: HashMap::new(),
            trust_anchors: HashMap::new(),
            http_exchanges: HashMap::new(),
            network_security: None,
        }
    }

    pub(crate) fn socket_is_closed(&self, socket_key: &str) -> bool {
        self.socket_options
            .get(socket_key)
            .map_or(true, |options| options.closed)
    }

    pub(crate) fn close_socket(&mut self, socket_key: &str) {
        if let Some(options) = self.socket_options.get_mut(socket_key) {
            options.closed = true;
        }
        if let Some(mut session) = self.tls_sessions.remove(socket_key) {
            session.shutdown();
        }
        if let Some(stream) = self.sockets.remove(socket_key) {
            if let Ok(guard) = stream.lock() {
                let _ = guard.shutdown(Shutdown::Both);
            }
        }
        self.pending_ops
            .retain(|key, _| !key.contains(&format!(":{socket_key}:")));
    }

    pub(crate) fn stream_is_live(&self, stream_key: &str) -> bool {
        self.socket_input_streams.contains_key(stream_key)
            || self.http_exchanges.contains_key(stream_key)
    }

    pub(crate) fn fill_step(&mut self, stream_key: &str) -> FillStep {
        let Some(exchange) = self.http_exchanges.get_mut(stream_key) else {
            return self.socket_fill_step(stream_key);
        };
        let bytes = match exchange.body_step() {
            BodyStep::Bytes(bytes) => bytes,
            BodyStep::Eof => return FillStep::Eof,
            BodyStep::WouldBlock => return FillStep::WouldBlock,
            BodyStep::Error(detail) => return FillStep::Error(detail),
        };
        let Some(buffer) = self.input_stream_values.get_mut(stream_key) else {
            return FillStep::Closed;
        };
        buffer.compact_consumed();
        buffer.bytes.extend_from_slice(&bytes);
        FillStep::Progress
    }

    fn socket_fill_step(&mut self, stream_key: &str) -> FillStep {
        let Some(socket_key) = self.socket_input_streams.get(stream_key).cloned() else {
            return FillStep::Eof;
        };
        let Some(options) = self.socket_options.get(&socket_key) else {
            return FillStep::Closed;
        };
        if options.closed {
            return FillStep::Closed;
        }
        if options.input_shutdown {
            return FillStep::Eof;
        }
        let Some(stream) = self.sockets.get(&socket_key).cloned() else {
            return FillStep::Closed;
        };
        let mut chunk = [0u8; 16 * 1024];
        let read = if let Some(session) = self.tls_sessions.get_mut(&socket_key) {
            if !session.is_established() {
                return FillStep::Error("TLS handshake is not complete".to_owned());
            }
            match session.fill_step(&mut chunk) {
                (TlsStep::Done, count) => Ok(count),
                (TlsStep::Eof, _) => Ok(0),
                (TlsStep::WouldBlock, _) => Err(ErrorKind::WouldBlock.into()),
                (TlsStep::Error(detail), _) => return FillStep::Error(detail),
            }
        } else {
            match stream.lock() {
                Ok(mut guard) => guard.read(&mut chunk),
                Err(_) => return FillStep::Error("socket stream lock poisoned".to_owned()),
            }
        };
        match read {
            Ok(0) => FillStep::Eof,
            Ok(count) => {
                let Some(buffer) = self.input_stream_values.get_mut(stream_key) else {
                    return FillStep::Closed;
                };
                buffer.compact_consumed();
                buffer.bytes.extend_from_slice(&chunk[..count]);
                FillStep::Progress
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => FillStep::WouldBlock,
            Err(error) if error.kind() == ErrorKind::Interrupted => FillStep::WouldBlock,
            Err(error) => FillStep::Error(error.to_string()),
        }
    }

    pub(crate) fn read_timeout_millis(&self, stream_key: &str) -> i32 {
        if let Some(exchange) = self.http_exchanges.get(stream_key) {
            return exchange.read_timeout_millis();
        }
        self.socket_input_streams
            .get(stream_key)
            .and_then(|socket_key| self.socket_options.get(socket_key))
            .map_or(0, |options| options.so_timeout_millis)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FillStep {
    Progress,
    Eof,
    WouldBlock,
    Closed,
    Error(String),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SocketOptions {
    pub(crate) so_timeout_millis: i32,
    pub(crate) tcp_no_delay: bool,
    pub(crate) connected: bool,
    pub(crate) closed: bool,
    pub(crate) input_shutdown: bool,
    pub(crate) output_shutdown: bool,
    pub(crate) remote: Option<SocketAddr>,
    pub(crate) local: Option<SocketAddr>,
    pub(crate) input_stream_ref: Option<String>,
    pub(crate) output_stream_ref: Option<String>,
}

pub(crate) enum PendingOp {
    Connect {
        outcome: Receiver<std::io::Result<TcpStream>>,
        deadline: Instant,
    },
    Resolve {
        outcome: Receiver<std::io::Result<Vec<IpAddr>>>,
    },
    ReadWait {
        since: Instant,
    },
    WriteProgress {
        written: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputStreamState {
    pub(crate) bytes: Vec<u8>,
    pub(crate) position: usize,
}

impl InputStreamState {
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes, position: 0 }
    }

    pub(crate) fn take(&mut self, limit: usize) -> Vec<u8> {
        let end = self.position + limit.min(self.buffered());
        let taken = self.bytes[self.position..end].to_vec();
        self.position = end;
        taken
    }

    pub(crate) fn buffered(&self) -> usize {
        self.bytes.len().saturating_sub(self.position)
    }

    pub(crate) fn compact_consumed(&mut self) {
        if self.position == 0 {
            return;
        }
        self.bytes.drain(..self.position);
        self.position = 0;
    }
}

holds_nothing!(HttpExchange);
holds!(SslContextState { trust_manager; protocol, initialized });
holds!(SocketOptions {
    input_stream_ref, output_stream_ref;
    so_timeout_millis, tcp_no_delay, connected, closed, input_shutdown, output_shutdown, remote,
    local,
});

impl IoNetState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            input_stream_values,
            unencoded_stream_bytes,
            json_readers,
            sax_parsers: _,
            sax_attributes: _,
            server_sockets,
            sockets,
            socket_options,
            socket_input_streams,
            socket_output_streams,
            pending_ops,
            nio_descriptors: _,
            pending_values,
            tls_sessions,
            ssl_contexts,
            key_stores,
            trust_anchors,
            http_exchanges,
            network_security: _,
        } = self;
        pass.owned_plain(input_stream_values);
        pass.owned_plain(unencoded_stream_bytes);
        pass.owned_plain(json_readers);
        pass.owned_plain(server_sockets);
        pass.owned_plain(sockets);
        pass.owned(socket_options);
        pass.owned(socket_input_streams);
        pass.owned(socket_output_streams);
        pass.owned_plain(pending_ops);
        pass.owned(pending_values);
        pass.owned(tls_sessions);
        pass.owned(ssl_contexts);
        pass.owned_plain(key_stores);
        pass.owned_plain(trust_anchors);
        pass.owned(http_exchanges);
    }
}
