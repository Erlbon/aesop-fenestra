use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::util::base64::base64_decode;
use crate::framework::java::net::errors;
use crate::framework::javax::net::ssl::values::text_of;
use crate::framework::state::check_certificate_der;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

use super::der::first_element_len;
use super::{new_certificate, CERTIFICATE_EXCEPTION};

const CERTIFICATE_FACTORY: &str = "Ljava/security/cert/CertificateFactory;";
const PEM_BEGIN: &[u8] = b"-----BEGIN CERTIFICATE-----";
const PEM_END: &[u8] = b"-----END CERTIFICATE-----";

// cite: libcore CertificateFactory.java#getInstance, generateCertificate
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: CERTIFICATE_FACTORY,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "getInstance",
            proto: "(Ljava/lang/String;)Ljava/security/cert/CertificateFactory;",
            handler: factory_get_instance,
        },
        MethodSpec {
            name: "generateCertificate",
            proto: "(Ljava/io/InputStream;)Ljava/security/cert/Certificate;",
            handler: factory_generate_certificate,
        },
    ],
}];

fn factory_get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(certificate_type) = call.arg(0).and_then(|value| text_of(call, value)) else {
        return Ok(None);
    };
    if !certificate_type.eq_ignore_ascii_case("X.509")
        && !certificate_type.eq_ignore_ascii_case("X509")
    {
        return Ok(Some(errors::throw(
            call,
            CERTIFICATE_EXCEPTION,
            &format!("{certificate_type} not found"),
        )));
    }
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object(CERTIFICATE_FACTORY),
    )))
}

fn factory_generate_certificate(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(stream) = call.arg(1) else {
        return Ok(None);
    };
    let Some(remaining) = peek_input_stream(call, stream) else {
        return Ok(None);
    };
    let (der, consumed) = match read_one_certificate(&remaining) {
        Ok(parsed) => parsed,
        Err(detail) => return Ok(Some(errors::throw(call, CERTIFICATE_EXCEPTION, &detail))),
    };
    if let Err(detail) = check_certificate_der(&der) {
        return Ok(Some(errors::throw(
            call,
            CERTIFICATE_EXCEPTION,
            &format!("Could not parse certificate: {detail}"),
        )));
    }
    advance_input_stream(call, stream, consumed);
    Ok(Some(DexExecutionResult::Value(new_certificate(call, &der))))
}

// cite: frameworks-base ResourceCertificateSource.java#ensureInitialized
pub(crate) fn read_certificates(input: &[u8]) -> std::result::Result<Vec<Vec<u8>>, String> {
    let mut remaining = input.trim_ascii_end();
    let mut certificates = Vec::new();
    while !remaining.is_empty() {
        let (der, consumed) = read_one_certificate(remaining)?;
        certificates.push(der);
        remaining = &remaining[consumed..];
    }
    Ok(certificates)
}

fn read_one_certificate(input: &[u8]) -> std::result::Result<(Vec<u8>, usize), String> {
    let start = input
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .ok_or_else(|| "Could not parse certificate: empty input".to_owned())?;
    let body = &input[start..];
    if !body.starts_with(PEM_BEGIN) {
        let length = first_element_len(body)
            .ok_or_else(|| "Could not parse certificate: truncated DER".to_owned())?;
        return Ok((body[..length].to_vec(), start + length));
    }
    let text = &body[PEM_BEGIN.len()..];
    let end = text
        .windows(PEM_END.len())
        .position(|window| window == PEM_END)
        .ok_or_else(|| "Could not parse certificate: missing PEM end line".to_owned())?;
    let der = base64_decode(&text[..end], 0)
        .map_err(|()| "Could not parse certificate: bad PEM base64".to_owned())?;
    let mut consumed = start + PEM_BEGIN.len() + end + PEM_END.len();
    while input
        .get(consumed)
        .is_some_and(|byte| *byte == b'\r' || *byte == b'\n')
    {
        consumed += 1;
    }
    Ok((der, consumed))
}

fn peek_input_stream(call: &FrameworkCall<'_>, stream: &DexValue) -> Option<Vec<u8>> {
    let key = call.vm().resolve_input_stream_key(stream)?;
    crate::framework::java::net::socket_io::fill_to_end(call.vm(), &key);
    let io_net = call.io_net();
    let state = io_net.input_stream_values.get(&key)?;
    Some(
        state
            .bytes
            .get(state.position..)
            .unwrap_or_default()
            .to_vec(),
    )
}

fn advance_input_stream(call: &FrameworkCall<'_>, stream: &DexValue, count: usize) {
    let Some(key) = call.vm().resolve_input_stream_key(stream) else {
        return;
    };
    if let Some(state) = call.io_net_mut().input_stream_values.get_mut(&key) {
        state.position = (state.position + count).min(state.bytes.len());
    }
}
