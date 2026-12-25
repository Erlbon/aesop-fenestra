use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::util::base64::base64_decode;
use crate::framework::java::net::errors;
use crate::framework::java_calls::{export, guest, GuestFlow};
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
    let input = export!(read_certificate_bytes(call, stream));
    let der = match read_one_certificate(&input) {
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
    Ok(Some(DexExecutionResult::Value(new_certificate(call, &der))))
}

fn read_certificate_bytes(
    call: &FrameworkCall<'_>,
    stream: &DexValue,
) -> Result<GuestFlow<Vec<u8>>> {
    let mut input = Vec::new();
    while !holds_one_certificate(&input) {
        let byte = guest!(call
            .vm()
            .try_java_method(stream, "read", &[], "I", &[], call.depth()));
        match byte {
            DexValue::Int(byte) if byte >= 0 => input.push(byte as u8),
            _ => break,
        }
        if input.len() == 1 && input[0].is_ascii_whitespace() {
            input.clear();
        }
    }
    Ok(Ok(input))
}

fn holds_one_certificate(input: &[u8]) -> bool {
    if input.starts_with(b"-") {
        return input
            .strip_suffix(b"\n")
            .is_some_and(|text| text.trim_ascii_end().ends_with(PEM_END));
    }
    first_element_len(input).is_some()
}

// cite: frameworks-base ResourceCertificateSource.java#ensureInitialized
pub(crate) fn read_certificates(input: &[u8]) -> std::result::Result<Vec<Vec<u8>>, String> {
    let mut remaining = input.trim_ascii();
    let mut certificates = Vec::new();
    while !remaining.is_empty() {
        let length = certificate_len(remaining)?;
        certificates.push(read_one_certificate(&remaining[..length])?);
        remaining = remaining[length..].trim_ascii_start();
    }
    Ok(certificates)
}

fn certificate_len(body: &[u8]) -> std::result::Result<usize, String> {
    if !body.starts_with(PEM_BEGIN) {
        return first_element_len(body)
            .ok_or_else(|| "Could not parse certificate: truncated DER".to_owned());
    }
    body.windows(PEM_END.len())
        .position(|window| window == PEM_END)
        .map(|end| end + PEM_END.len())
        .ok_or_else(|| "Could not parse certificate: missing PEM end line".to_owned())
}

fn read_one_certificate(body: &[u8]) -> std::result::Result<Vec<u8>, String> {
    if body.is_empty() {
        return Err("Could not parse certificate: empty input".to_owned());
    }
    let length = certificate_len(body)?;
    if !body.starts_with(PEM_BEGIN) {
        return Ok(body[..length].to_vec());
    }
    base64_decode(&body[PEM_BEGIN.len()..length - PEM_END.len()], 0)
        .map_err(|()| "Could not parse certificate: bad PEM base64".to_owned())
}
