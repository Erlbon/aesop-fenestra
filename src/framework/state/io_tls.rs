use crate::framework::reachability::holds;
use std::io::{ErrorKind, Read, Write};
use std::sync::{Arc, Mutex, OnceLock};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, Error as TlsError,
    RootCertStore, SignatureScheme, SupportedCipherSuite,
};

use crate::dex_interpreter::DexValue;

use super::SharedTcpStream;

pub(crate) const PROTOCOL_TLS13: &str = "TLSv1.3";
pub(crate) const PROTOCOL_TLS12: &str = "TLSv1.2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrustAnchors {
    Bundled,
    Certificates(Vec<Vec<u8>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrustMode {
    Native(TrustAnchors),
    Recorded,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TlsParams {
    pub(crate) protocols: Option<Vec<String>>,
    pub(crate) cipher_suites: Option<Vec<String>>,
    pub(crate) endpoint_identification: Option<String>,
    pub(crate) application_protocols: Vec<String>,
    pub(crate) server_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TlsPhase {
    Fresh,
    Handshaking,
    Verifying,
    Established,
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct NegotiatedSession {
    pub(crate) protocol: String,
    pub(crate) cipher_suite: String,
    pub(crate) application_protocol: Option<String>,
    pub(crate) peer_chain: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TlsStep {
    Done,
    WouldBlock,
    Eof,
    Error(String),
}

pub(crate) struct TlsSession {
    pub(crate) transport: SharedTcpStream,
    pub(crate) trust: TrustMode,
    pub(crate) host: String,
    pub(crate) port: i32,
    pub(crate) params: TlsParams,
    pub(crate) phase: TlsPhase,
    pub(crate) negotiated: Option<NegotiatedSession>,
    pub(crate) trust_manager: Option<DexValue>,
    connection: Option<ClientConnection>,
    captured_chain: Arc<Mutex<Vec<Vec<u8>>>>,
    transport_eof: bool,
}

type ProviderArc = Arc<CryptoProvider>;

#[allow(deprecated)]
pub(crate) fn provider() -> ProviderArc {
    static PROVIDER: OnceLock<ProviderArc> = OnceLock::new();
    PROVIDER
        .get_or_init(|| Arc::new(rustls::crypto::ring::default_provider()))
        .clone()
}

fn bundled_verifier() -> Result<Arc<WebPkiServerVerifier>, String> {
    static VERIFIER: OnceLock<Result<Arc<WebPkiServerVerifier>, String>> = OnceLock::new();
    VERIFIER
        .get_or_init(|| {
            let roots = RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
                .build()
                .map_err(|error| error.to_string())
        })
        .clone()
}

fn verifier_for(anchors: &TrustAnchors) -> Result<Arc<WebPkiServerVerifier>, String> {
    let TrustAnchors::Certificates(certificates) = anchors else {
        return bundled_verifier();
    };
    if certificates.is_empty() {
        return Err("Trust anchor for certification path not found.".to_owned());
    }
    let mut roots = RootCertStore::empty();
    for der in certificates {
        roots
            .add(CertificateDer::from(der.clone()))
            .map_err(|error| error.to_string())?;
    }
    WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .map_err(|error| error.to_string())
}

pub(crate) fn check_certificate_der(der: &[u8]) -> Result<(), String> {
    RootCertStore::empty()
        .add(CertificateDer::from(der))
        .map_err(|error| error.to_string())
}

pub(crate) fn java_cipher_suite_name(suite: SupportedCipherSuite) -> String {
    let name = format!("{:?}", suite.suite());
    match name.strip_prefix("TLS13_") {
        Some(rest) => format!("TLS_{rest}"),
        None => name,
    }
}

pub(crate) fn supported_cipher_suites() -> Vec<String> {
    provider()
        .cipher_suites
        .iter()
        .map(|suite| java_cipher_suite_name(*suite))
        .collect()
}

pub(crate) fn supported_protocols() -> Vec<String> {
    vec![PROTOCOL_TLS12.to_owned(), PROTOCOL_TLS13.to_owned()]
}

fn is_name_mismatch(error: &TlsError) -> bool {
    matches!(
        error,
        TlsError::InvalidCertificate(
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. }
        )
    )
}

#[derive(Debug)]
struct ChainVerifier {
    inner: Arc<WebPkiServerVerifier>,
    mode: TrustMode,
    require_hostname: bool,
    captured: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl ServerCertVerifier for ChainVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if let Ok(mut captured) = self.captured.lock() {
            captured.clear();
            captured.push(end_entity.as_ref().to_vec());
            for certificate in intermediates {
                captured.push(certificate.as_ref().to_vec());
            }
        }
        if self.mode == TrustMode::Recorded {
            return Ok(ServerCertVerified::assertion());
        }
        match self.inner.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        ) {
            Err(error) if is_name_mismatch(&error) && !self.require_hostname => {
                Ok(ServerCertVerified::assertion())
            }
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

pub(crate) fn verify_chain_native(
    chain: &[Vec<u8>],
    host: Option<&str>,
    anchors: &TrustAnchors,
) -> Result<(), String> {
    verify_chain_at(chain, host, anchors, UnixTime::now())
}

pub(crate) fn verify_chain_at(
    chain: &[Vec<u8>],
    host: Option<&str>,
    anchors: &TrustAnchors,
    now: UnixTime,
) -> Result<(), String> {
    let Some((end_entity, intermediates)) = chain.split_first() else {
        return Err("empty certificate chain".to_owned());
    };
    let verifier = verifier_for(anchors)?;
    let intermediates: Vec<CertificateDer<'_>> = intermediates
        .iter()
        .map(|der| CertificateDer::from(der.as_slice()))
        .collect();
    let name = server_name(host.unwrap_or("chain-check.invalid"))?;
    let result = verifier.verify_server_cert(
        &CertificateDer::from(end_entity.as_slice()),
        &intermediates,
        &name,
        &[],
        now,
    );
    match result {
        Ok(_) => Ok(()),
        Err(error) if host.is_none() && is_name_mismatch(&error) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn is_named_in(host: &str, certificate: &[u8]) -> bool {
    let certificate = CertificateDer::from(certificate);
    let certificate = rustls::server::ParsedCertificate::try_from(&certificate);
    certificate
        .ok()
        .zip(server_name(host).ok())
        .is_some_and(|(certificate, host)| {
            rustls::client::verify_server_name(&certificate, &host).is_ok()
        })
}

fn server_name(host: &str) -> Result<ServerName<'static>, String> {
    ServerName::try_from(host.to_owned()).map_err(|error| format!("invalid host name: {error}"))
}

fn protocol_versions(
    protocols: &Option<Vec<String>>,
) -> Result<Vec<&'static rustls::SupportedProtocolVersion>, String> {
    let wanted = protocols.clone().unwrap_or_else(supported_protocols);
    let mut versions = Vec::new();
    for protocol in &wanted {
        match protocol.as_str() {
            PROTOCOL_TLS13 => versions.push(&rustls::version::TLS13),
            PROTOCOL_TLS12 => versions.push(&rustls::version::TLS12),
            _ => {}
        }
    }
    if versions.is_empty() {
        return Err(
            "No appropriate protocol (protocol is disabled or cipher suites are inappropriate)"
                .to_owned(),
        );
    }
    Ok(versions)
}

fn selected_provider(params: &TlsParams) -> Result<ProviderArc, String> {
    let base = provider();
    let Some(wanted) = &params.cipher_suites else {
        return Ok(base);
    };
    let suites: Vec<SupportedCipherSuite> = base
        .cipher_suites
        .iter()
        .copied()
        .filter(|suite| wanted.contains(&java_cipher_suite_name(*suite)))
        .collect();
    if suites.is_empty() {
        return Err(
            "No appropriate protocol (protocol is disabled or cipher suites are inappropriate)"
                .to_owned(),
        );
    }
    let mut custom = (*base).clone();
    custom.cipher_suites = suites;
    Ok(Arc::new(custom))
}

impl TlsSession {
    pub(crate) fn new(
        transport: SharedTcpStream,
        trust: TrustMode,
        host: String,
        port: i32,
    ) -> Self {
        Self {
            transport,
            trust,
            host,
            port,
            params: TlsParams::default(),
            phase: TlsPhase::Fresh,
            negotiated: None,
            trust_manager: None,
            connection: None,
            captured_chain: Arc::new(Mutex::new(Vec::new())),
            transport_eof: false,
        }
    }

    fn build_connection(&self) -> Result<ClientConnection, String> {
        let versions = protocol_versions(&self.params.protocols)?;
        let provider = selected_provider(&self.params)?;
        let verifier = ChainVerifier {
            inner: match &self.trust {
                TrustMode::Native(anchors) => verifier_for(anchors)?,
                TrustMode::Recorded => bundled_verifier()?,
            },
            mode: self.trust.clone(),
            require_hostname: self
                .params
                .endpoint_identification
                .as_deref()
                .is_some_and(|algorithm| !algorithm.is_empty()),
            captured: self.captured_chain.clone(),
        };
        let mut config = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&versions)
            .map_err(|error| error.to_string())?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        config.alpn_protocols = self
            .params
            .application_protocols
            .iter()
            .map(|protocol| protocol.as_bytes().to_vec())
            .collect();
        let name_text = self.params.server_name.as_deref().unwrap_or(&self.host);
        let name = server_name(name_text)?;
        ClientConnection::new(Arc::new(config), name).map_err(|error| error.to_string())
    }

    pub(crate) fn begin_handshake(&mut self) -> Result<(), String> {
        if self.connection.is_some() {
            return Ok(());
        }
        self.connection = Some(self.build_connection()?);
        self.phase = TlsPhase::Handshaking;
        Ok(())
    }

    fn flush_writes(&mut self) -> Result<bool, String> {
        let Some(connection) = self.connection.as_mut() else {
            return Ok(false);
        };
        let mut progressed = false;
        let mut guard = self
            .transport
            .lock()
            .map_err(|_| "socket stream lock poisoned".to_owned())?;
        while connection.wants_write() {
            match connection.write_tls(&mut *guard) {
                Ok(0) => break,
                Ok(_) => progressed = true,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(progressed)
    }

    fn pull_records(&mut self) -> Result<bool, String> {
        if self.transport_eof {
            return Ok(false);
        }
        let Some(connection) = self.connection.as_mut() else {
            return Ok(false);
        };
        if !connection.wants_read() {
            return Ok(false);
        }
        let read = {
            let mut guard = self
                .transport
                .lock()
                .map_err(|_| "socket stream lock poisoned".to_owned())?;
            connection.read_tls(&mut *guard)
        };
        match read {
            Ok(0) => {
                self.transport_eof = true;
                Ok(true)
            }
            Ok(_) => {
                if let Err(error) = connection.process_new_packets() {
                    let _ = self.flush_writes();
                    return Err(error.to_string());
                }
                Ok(true)
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(false),
            Err(error) if error.kind() == ErrorKind::Interrupted => Ok(true),
            Err(error) => Err(error.to_string()),
        }
    }

    fn pump(&mut self) -> Result<bool, String> {
        let wrote = self.flush_writes()?;
        let read = self.pull_records()?;
        let wrote_after = if read { self.flush_writes()? } else { false };
        Ok(wrote || read || wrote_after)
    }

    pub(crate) fn handshake_step(&mut self) -> TlsStep {
        loop {
            let progressed = match self.pump() {
                Ok(progressed) => progressed,
                Err(error) => return TlsStep::Error(error),
            };
            let Some(connection) = self.connection.as_ref() else {
                return TlsStep::Error("handshake was not started".to_owned());
            };
            if !connection.is_handshaking() && !connection.wants_write() {
                self.record_negotiated();
                return TlsStep::Done;
            }
            if self.transport_eof {
                return TlsStep::Error("Connection closed by peer during handshake".to_owned());
            }
            if !progressed {
                return TlsStep::WouldBlock;
            }
        }
    }

    fn record_negotiated(&mut self) {
        let Some(connection) = self.connection.as_ref() else {
            return;
        };
        let protocol = match connection.protocol_version() {
            Some(rustls::ProtocolVersion::TLSv1_3) => PROTOCOL_TLS13,
            Some(rustls::ProtocolVersion::TLSv1_2) => PROTOCOL_TLS12,
            _ => "NONE",
        };
        let cipher_suite = connection
            .negotiated_cipher_suite()
            .map(java_cipher_suite_name)
            .unwrap_or_else(|| "SSL_NULL_WITH_NULL_NULL".to_owned());
        let application_protocol = connection
            .alpn_protocol()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        let peer_chain = self
            .captured_chain
            .lock()
            .map(|chain| chain.clone())
            .unwrap_or_default();
        self.negotiated = Some(NegotiatedSession {
            protocol: protocol.to_owned(),
            cipher_suite,
            application_protocol,
            peer_chain,
        });
    }

    pub(crate) fn fill_step(&mut self, chunk: &mut [u8]) -> (TlsStep, usize) {
        loop {
            let Some(connection) = self.connection.as_mut() else {
                return (TlsStep::Error("handshake was not started".to_owned()), 0);
            };
            match connection.reader().read(chunk) {
                Ok(0) => return (TlsStep::Eof, 0),
                Ok(count) => return (TlsStep::Done, count),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == ErrorKind::UnexpectedEof => return (TlsStep::Eof, 0),
                Err(error) => return (TlsStep::Error(error.to_string()), 0),
            }
            if self.transport_eof {
                return (TlsStep::Eof, 0);
            }
            match self.pump() {
                Ok(true) => {}
                Ok(false) => return (TlsStep::WouldBlock, 0),
                Err(error) => return (TlsStep::Error(error), 0),
            }
        }
    }

    pub(crate) fn write_step(&mut self, bytes: &[u8], written: &mut usize) -> TlsStep {
        loop {
            let Some(connection) = self.connection.as_mut() else {
                return TlsStep::Error("handshake was not started".to_owned());
            };
            let mut accepted = 0;
            while *written < bytes.len() {
                match connection.writer().write(&bytes[*written..]) {
                    Ok(0) => break,
                    Ok(count) => {
                        *written += count;
                        accepted += count;
                    }
                    Err(error) => return TlsStep::Error(error.to_string()),
                }
            }
            let flushed = match self.flush_writes() {
                Ok(progressed) => progressed,
                Err(error) => return TlsStep::Error(error),
            };
            let pending = self
                .connection
                .as_ref()
                .is_some_and(|connection| connection.wants_write());
            if *written == bytes.len() && !pending {
                return TlsStep::Done;
            }
            if accepted == 0 && !flushed {
                return TlsStep::WouldBlock;
            }
        }
    }

    pub(crate) fn shutdown(&mut self) {
        if let Some(connection) = self.connection.as_mut() {
            connection.send_close_notify();
        }
        let _ = self.flush_writes();
    }

    pub(crate) fn is_established(&self) -> bool {
        self.phase == TlsPhase::Established
    }
}

holds!(TlsSession {
    trust_manager;
    transport, trust, host, port, params, phase, negotiated, connection, captured_chain,
    transport_eof,
});
