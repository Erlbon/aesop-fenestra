use std::io::{Cursor, Read};

use rustls::pki_types::{alg_id, AlgorithmIdentifier, SignatureVerificationAlgorithm};
use sha2::{Digest, Sha256, Sha384, Sha512};
use zip::ZipArchive;

use crate::apk_signature::{expect_der, read_der, DER_INTEGER, DER_SEQUENCE, DER_SET};
use crate::framework::android::util::base64::base64_decode;
use crate::framework::state::provider;

const DER_OBJECT_ID: u8 = 0x06;
const DER_OCTET_STRING: u8 = 0x04;
const DER_BIT_STRING: u8 = 0x03;
const DER_CONTEXT_0: u8 = 0xa0;
const DER_CONTEXT_1: u8 = 0xa1;
const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_SHA384: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02];
const OID_SHA512: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];
const OID_MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];
const MANIFEST_PATH: &str = "META-INF/MANIFEST.MF";
const DIGEST_PREFERENCE: [&str; 3] = ["SHA-512", "SHA-384", "SHA-256"];

pub(crate) type CertificateChain = Vec<Vec<u8>>;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum JarVerification {
    Unsigned,
    Signed(Vec<CertificateChain>),
}

#[derive(Clone, Copy)]
enum Digester {
    Sha256,
    Sha384,
    Sha512,
}

impl Digester {
    fn from_oid(oid: &[u8]) -> Option<Self> {
        match oid {
            OID_SHA256 => Some(Self::Sha256),
            OID_SHA384 => Some(Self::Sha384),
            OID_SHA512 => Some(Self::Sha512),
            _ => None,
        }
    }

    fn from_attribute_prefix(prefix: &str) -> Option<Self> {
        match prefix {
            "SHA-256" => Some(Self::Sha256),
            "SHA-384" => Some(Self::Sha384),
            "SHA-512" => Some(Self::Sha512),
            _ => None,
        }
    }

    fn digest(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha256 => Sha256::digest(data).to_vec(),
            Self::Sha384 => Sha384::digest(data).to_vec(),
            Self::Sha512 => Sha512::digest(data).to_vec(),
        }
    }
}

struct Section<'a> {
    raw: &'a [u8],
    attributes: Vec<(String, String)>,
}

impl Section<'_> {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

struct SignerInfo {
    issuer: Vec<u8>,
    serial: Vec<u8>,
    digest_oid: Vec<u8>,
    authenticated_attributes: Option<Vec<u8>>,
    signature: Vec<u8>,
}

struct SignedData {
    certificates: Vec<Vec<u8>>,
    signers: Vec<SignerInfo>,
}

struct CertificateFields {
    serial: Vec<u8>,
    issuer: Vec<u8>,
    subject: Vec<u8>,
    key_algorithm: Vec<u8>,
    public_key: Vec<u8>,
}

pub(crate) struct VerifiedEntry {
    pub(crate) bytes: Vec<u8>,
    pub(crate) chains: Vec<CertificateChain>,
}

pub(crate) fn verify_entry(archive: &[u8], entry_name: &str) -> Result<JarVerification, String> {
    Ok(match read_verified_entry(archive, entry_name)? {
        Some(entry) => JarVerification::Signed(entry.chains),
        None => JarVerification::Unsigned,
    })
}

// cite: libcore StrictJarVerifier.java#verify, verifyCertificate, readCertificates
// cite: libcore JarFile.java#getInputStream
pub(crate) fn read_verified_entry(
    archive: &[u8],
    entry_name: &str,
) -> Result<Option<VerifiedEntry>, String> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).map_err(|error| error.to_string())?;
    let Some(manifest) = read_member(&mut zip, MANIFEST_PATH)? else {
        return Ok(None);
    };
    let blocks = signature_block_names(&zip);
    if blocks.is_empty() {
        return Ok(None);
    }
    let manifest_sections = parse_sections(&manifest);
    let Some(entry_section) = manifest_sections
        .iter()
        .skip(1)
        .find(|section| section.attribute("Name") == Some(entry_name))
    else {
        return Ok(None);
    };
    let entry = read_member(&mut zip, entry_name)?
        .ok_or_else(|| format!("{entry_name} is missing from the archive"))?;
    verify_entry_digest(entry_name, entry_section, &entry)?;

    let mut chains = Vec::new();
    for (block_name, signature_file_name) in blocks {
        let signature_file = read_member(&mut zip, &signature_file_name)?
            .ok_or_else(|| format!("{signature_file_name} is missing from the archive"))?;
        let block = read_member(&mut zip, &block_name)?
            .ok_or_else(|| format!("{block_name} is missing from the archive"))?;
        verify_signature_file(
            &signature_file_name,
            &signature_file,
            &manifest,
            entry_name,
            entry_section,
        )?;
        chains.extend(signer_chains(&block_name, &block, &signature_file)?);
    }
    Ok(Some(VerifiedEntry {
        bytes: entry,
        chains,
    }))
}

// cite: libcore JarFile.java#getManifest
// cite: libcore JarEntry.java#getAttributes
pub(crate) fn manifest_section_text(
    archive: &[u8],
    entry_name: &str,
) -> Result<Option<String>, String> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).map_err(|error| error.to_string())?;
    let Some(manifest) = read_member(&mut zip, MANIFEST_PATH)? else {
        return Ok(None);
    };
    Ok(parse_sections(&manifest)
        .iter()
        .skip(1)
        .find(|section| section.attribute("Name") == Some(entry_name))
        .map(|section| String::from_utf8_lossy(section.raw).into_owned()))
}

// cite: libcore Attributes.java#getValue, keySet
pub(crate) fn section_attribute_names(section_text: &str) -> Vec<String> {
    section_from(section_text.as_bytes())
        .attributes
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| !name.eq_ignore_ascii_case("Name"))
        .collect()
}

pub(crate) fn section_attribute(section_text: &str, name: &str) -> Option<String> {
    section_from(section_text.as_bytes())
        .attribute(name)
        .map(str::to_owned)
}

fn read_member(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Option<Vec<u8>>, String> {
    let mut member = match zip.by_name(name) {
        Ok(member) => member,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    member
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{name}: {error}"))?;
    Ok(Some(bytes))
}

fn signature_block_names(zip: &ZipArchive<Cursor<&[u8]>>) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    for name in zip.file_names() {
        let upper = name.to_ascii_uppercase();
        let Some(file) = upper.strip_prefix("META-INF/") else {
            continue;
        };
        if file.contains('/') {
            continue;
        }
        let Some((base, extension)) = file.rsplit_once('.') else {
            continue;
        };
        if !matches!(extension, "RSA" | "DSA" | "EC") {
            continue;
        }
        let signature_file = zip
            .file_names()
            .find(|candidate| candidate.eq_ignore_ascii_case(&format!("META-INF/{base}.SF")));
        if let Some(signature_file) = signature_file {
            blocks.push((name.to_owned(), signature_file.to_owned()));
        }
    }
    blocks
}

fn parse_sections(data: &[u8]) -> Vec<Section<'_>> {
    let mut sections = Vec::new();
    let mut start = 0;
    let mut offset = 0;
    while offset < data.len() {
        let line_end = data[offset..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(data.len(), |index| offset + index + 1);
        let line = &data[offset..line_end];
        let blank = line.iter().all(|byte| matches!(byte, b'\r' | b'\n'));
        offset = line_end;
        if blank {
            sections.push(section_from(&data[start..offset]));
            start = offset;
        }
    }
    if start < data.len() {
        sections.push(section_from(&data[start..]));
    }
    sections
}

fn section_from(raw: &[u8]) -> Section<'_> {
    let text = String::from_utf8_lossy(raw);
    let mut attributes: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(continuation) = line.strip_prefix(' ') {
            if let Some((_, value)) = attributes.last_mut() {
                value.push_str(continuation);
            }
        } else if let Some((key, value)) = line.split_once(": ") {
            attributes.push((key.to_owned(), value.to_owned()));
        }
    }
    Section { raw, attributes }
}

fn expected_digest(
    section: &Section<'_>,
    suffix: &str,
) -> Result<Option<(Digester, Vec<u8>)>, String> {
    for prefix in DIGEST_PREFERENCE {
        let Some(encoded) = section.attribute(&format!("{prefix}{suffix}")) else {
            continue;
        };
        let digester = Digester::from_attribute_prefix(prefix)
            .ok_or_else(|| format!("unsupported digest algorithm {prefix}"))?;
        let decoded = base64_decode(encoded.as_bytes(), 0)
            .map_err(|()| format!("{prefix}{suffix} is not valid base64"))?;
        return Ok(Some((digester, decoded)));
    }
    Ok(None)
}

fn verify_entry_digest(
    entry_name: &str,
    section: &Section<'_>,
    entry: &[u8],
) -> Result<(), String> {
    let (digester, expected) = expected_digest(section, "-Digest")?
        .ok_or_else(|| format!("{entry_name} has no supported digest in {MANIFEST_PATH}"))?;
    if digester.digest(entry) != expected {
        return Err(format!(
            "{MANIFEST_PATH} has invalid digest for {entry_name} in {entry_name}"
        ));
    }
    Ok(())
}

fn verify_signature_file(
    signature_file_name: &str,
    signature_file: &[u8],
    manifest: &[u8],
    entry_name: &str,
    manifest_section: &Section<'_>,
) -> Result<(), String> {
    let sections = parse_sections(signature_file);
    let main = sections
        .first()
        .ok_or_else(|| format!("{signature_file_name} is empty"))?;
    if let Some((digester, expected)) = expected_digest(main, "-Digest-Manifest")? {
        if digester.digest(manifest) == expected {
            return Ok(());
        }
    }
    let entry_section = sections
        .iter()
        .skip(1)
        .find(|section| section.attribute("Name") == Some(entry_name))
        .ok_or_else(|| format!("{signature_file_name} has no digest for {entry_name}"))?;
    let (digester, expected) = expected_digest(entry_section, "-Digest")?
        .ok_or_else(|| format!("{signature_file_name} has no supported digest for {entry_name}"))?;
    if digester.digest(manifest_section.raw) != expected {
        return Err(format!(
            "{signature_file_name} has invalid digest for {entry_name} in {MANIFEST_PATH}"
        ));
    }
    Ok(())
}

fn signer_chains(
    block_name: &str,
    block: &[u8],
    signature_file: &[u8],
) -> Result<Vec<CertificateChain>, String> {
    let signed_data =
        parse_signed_data(block).map_err(|detail| format!("{block_name}: {detail}"))?;
    let mut chains = Vec::new();
    for signer in &signed_data.signers {
        let signer_certificate = signed_data
            .certificates
            .iter()
            .find(|der| {
                certificate_fields(der).is_some_and(|fields| {
                    fields.issuer == signer.issuer && fields.serial == signer.serial
                })
            })
            .ok_or_else(|| {
                format!("{block_name}: signer certificate is not in the signature block")
            })?;
        let fields = certificate_fields(signer_certificate)
            .ok_or_else(|| format!("{block_name}: signer certificate is malformed"))?;
        verify_signer(block_name, signer, &fields, signature_file)?;
        chains.push(build_chain(signer_certificate, &signed_data.certificates));
    }
    Ok(chains)
}

fn verify_signer(
    block_name: &str,
    signer: &SignerInfo,
    fields: &CertificateFields,
    signature_file: &[u8],
) -> Result<(), String> {
    let digester = Digester::from_oid(&signer.digest_oid)
        .ok_or_else(|| format!("{block_name}: unsupported digest algorithm"))?;
    let signed_message = match &signer.authenticated_attributes {
        None => signature_file.to_vec(),
        Some(attributes) => {
            let expected = message_digest_attribute(attributes)
                .ok_or_else(|| format!("{block_name}: no messageDigest attribute"))?;
            if digester.digest(signature_file) != expected {
                return Err(format!(
                    "{block_name}: signature file digest does not match the signed attributes"
                ));
            }
            let mut set = attributes.clone();
            set[0] = DER_SET;
            set
        }
    };
    let algorithm = signature_algorithm(&fields.key_algorithm, digester)
        .ok_or_else(|| format!("{block_name}: unsupported signature algorithm"))?;
    algorithm
        .verify_signature(&fields.public_key, &signed_message, &signer.signature)
        .map_err(|_| format!("{block_name}: signature does not verify"))
}

fn signature_algorithm(
    key_algorithm: &[u8],
    digester: Digester,
) -> Option<&'static dyn SignatureVerificationAlgorithm> {
    let signature_algorithm = if key_algorithm == identifier_bytes(&alg_id::RSA_ENCRYPTION) {
        match digester {
            Digester::Sha256 => alg_id::RSA_PKCS1_SHA256,
            Digester::Sha384 => alg_id::RSA_PKCS1_SHA384,
            Digester::Sha512 => alg_id::RSA_PKCS1_SHA512,
        }
    } else if key_algorithm == identifier_bytes(&alg_id::ECDSA_P256) {
        match digester {
            Digester::Sha256 => alg_id::ECDSA_SHA256,
            _ => return None,
        }
    } else if key_algorithm == identifier_bytes(&alg_id::ECDSA_P384) {
        match digester {
            Digester::Sha384 => alg_id::ECDSA_SHA384,
            _ => return None,
        }
    } else {
        return None;
    };
    provider()
        .signature_verification_algorithms
        .all
        .iter()
        .find(|algorithm| {
            identifier_bytes(&algorithm.public_key_alg_id()) == key_algorithm
                && identifier_bytes(&algorithm.signature_alg_id())
                    == identifier_bytes(&signature_algorithm)
        })
        .copied()
}

fn identifier_bytes(identifier: &AlgorithmIdentifier) -> &[u8] {
    identifier.as_ref()
}

fn message_digest_attribute(attributes: &[u8]) -> Option<Vec<u8>> {
    let set = read_der(attributes).ok()?;
    let mut cursor = set.content;
    while !cursor.is_empty() {
        let attribute = expect_der(cursor, DER_SEQUENCE).ok()?;
        cursor = attribute.rest;
        let object_id = expect_der(attribute.content, DER_OBJECT_ID).ok()?;
        if object_id.content != OID_MESSAGE_DIGEST {
            continue;
        }
        let values = expect_der(object_id.rest, DER_SET).ok()?;
        return Some(
            expect_der(values.content, DER_OCTET_STRING)
                .ok()?
                .content
                .to_vec(),
        );
    }
    None
}

fn parse_signed_data(data: &[u8]) -> Result<SignedData, String> {
    parse_signed_data_der(data).map_err(|error| error.to_string())
}

fn parse_signed_data_der(data: &[u8]) -> crate::error::Result<SignedData> {
    let content_info = expect_der(data, DER_SEQUENCE)?;
    let object_id = expect_der(content_info.content, DER_OBJECT_ID)?;
    let explicit = expect_der(object_id.rest, DER_CONTEXT_0)?;
    let signed_data = expect_der(explicit.content, DER_SEQUENCE)?;
    let version = expect_der(signed_data.content, DER_INTEGER)?;
    let digest_algorithms = expect_der(version.rest, DER_SET)?;
    let encapsulated = expect_der(digest_algorithms.rest, DER_SEQUENCE)?;
    let mut rest = encapsulated.rest;
    let mut certificates = Vec::new();
    if rest.first() == Some(&DER_CONTEXT_0) {
        let certificate_set = read_der(rest)?;
        let mut cursor = certificate_set.content;
        while !cursor.is_empty() {
            let certificate = expect_der(cursor, DER_SEQUENCE)?;
            certificates.push(certificate.whole.to_vec());
            cursor = certificate.rest;
        }
        rest = certificate_set.rest;
    }
    if rest.first() == Some(&DER_CONTEXT_1) {
        rest = read_der(rest)?.rest;
    }
    let signer_infos = expect_der(rest, DER_SET)?;
    let mut signers = Vec::new();
    let mut cursor = signer_infos.content;
    while !cursor.is_empty() {
        let info = expect_der(cursor, DER_SEQUENCE)?;
        signers.push(parse_signer_info(info.content)?);
        cursor = info.rest;
    }
    Ok(SignedData {
        certificates,
        signers,
    })
}

fn parse_signer_info(content: &[u8]) -> crate::error::Result<SignerInfo> {
    let version = expect_der(content, DER_INTEGER)?;
    let issuer_and_serial = expect_der(version.rest, DER_SEQUENCE)?;
    let issuer = expect_der(issuer_and_serial.content, DER_SEQUENCE)?;
    let serial = expect_der(issuer.rest, DER_INTEGER)?;
    let digest_algorithm = expect_der(issuer_and_serial.rest, DER_SEQUENCE)?;
    let digest_oid = expect_der(digest_algorithm.content, DER_OBJECT_ID)?;
    let mut rest = digest_algorithm.rest;
    let mut authenticated_attributes = None;
    if rest.first() == Some(&DER_CONTEXT_0) {
        let attributes = read_der(rest)?;
        authenticated_attributes = Some(attributes.whole.to_vec());
        rest = attributes.rest;
    }
    let encryption_algorithm = expect_der(rest, DER_SEQUENCE)?;
    let signature = expect_der(encryption_algorithm.rest, DER_OCTET_STRING)?;
    Ok(SignerInfo {
        issuer: issuer.whole.to_vec(),
        serial: serial.content.to_vec(),
        digest_oid: digest_oid.content.to_vec(),
        authenticated_attributes,
        signature: signature.content.to_vec(),
    })
}

fn certificate_fields(der: &[u8]) -> Option<CertificateFields> {
    let certificate = expect_der(der, DER_SEQUENCE).ok()?;
    let tbs = expect_der(certificate.content, DER_SEQUENCE).ok()?;
    let mut cursor = tbs.content;
    if cursor.first() == Some(&DER_CONTEXT_0) {
        cursor = read_der(cursor).ok()?.rest;
    }
    let serial = expect_der(cursor, DER_INTEGER).ok()?;
    let signature_algorithm = expect_der(serial.rest, DER_SEQUENCE).ok()?;
    let issuer = expect_der(signature_algorithm.rest, DER_SEQUENCE).ok()?;
    let validity = expect_der(issuer.rest, DER_SEQUENCE).ok()?;
    let subject = expect_der(validity.rest, DER_SEQUENCE).ok()?;
    let key_info = expect_der(subject.rest, DER_SEQUENCE).ok()?;
    let key_algorithm = expect_der(key_info.content, DER_SEQUENCE).ok()?;
    let key_bits = expect_der(key_algorithm.rest, DER_BIT_STRING).ok()?;
    Some(CertificateFields {
        serial: serial.content.to_vec(),
        issuer: issuer.whole.to_vec(),
        subject: subject.whole.to_vec(),
        key_algorithm: key_algorithm.content.to_vec(),
        public_key: key_bits.content.get(1..)?.to_vec(),
    })
}

fn build_chain(signer: &[u8], certificates: &[Vec<u8>]) -> CertificateChain {
    let mut chain = vec![signer.to_vec()];
    loop {
        let Some(last) = chain.last().and_then(|der| certificate_fields(der)) else {
            break;
        };
        if last.issuer == last.subject {
            break;
        }
        let issuer = certificates.iter().find(|candidate| {
            !chain.contains(candidate)
                && certificate_fields(candidate).is_some_and(|fields| fields.subject == last.issuer)
        });
        match issuer {
            Some(issuer) => chain.push(issuer.clone()),
            None => break,
        }
    }
    chain
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY_JAR: &[u8] = include_bytes!("dex_run/tests/fixtures/jar/entry.jar");

    fn corrupted_entry_jar() -> Vec<u8> {
        let mut jar = ENTRY_JAR.to_vec();
        let mut zip = ZipArchive::new(Cursor::new(ENTRY_JAR)).expect("fixture is a zip");
        let member = zip.by_name("entry.json").expect("entry.json");
        let stored_at = usize::try_from(member.data_start()).expect("offset");
        drop(member);
        jar[stored_at + 5] ^= 0x01;
        jar
    }

    // cite: libcore StrictJarVerifier.java#verify, verifyCertificate
    #[test]
    fn real_index_jar_verifies_and_yields_one_single_certificate_chain() {
        let verification = verify_entry(ENTRY_JAR, "entry.json").expect("verifies");
        let JarVerification::Signed(chains) = verification else {
            panic!("entry.jar is signed");
        };
        assert_eq!(chains.len(), 1);
        assert_eq!(chains[0].len(), 1);
    }

    // cite: libcore StrictJarVerifier.java#verify
    #[test]
    fn changed_entry_bytes_fail_the_manifest_digest() {
        let error = verify_entry(&corrupted_entry_jar(), "entry.json");
        assert!(error.is_err(), "{error:?}");
    }

    // cite: libcore JarFile.java#getInputStream
    #[test]
    fn entry_missing_from_manifest_is_reported_unsigned() {
        assert_eq!(
            verify_entry(ENTRY_JAR, "META-INF/MANIFEST.MF"),
            Ok(JarVerification::Unsigned)
        );
    }
}
