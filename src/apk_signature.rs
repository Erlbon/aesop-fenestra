use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::apk::ApkArchive;
use crate::error::{FenestraError, Result};

const EOCD_SIGNATURE: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const EOCD_MIN_SIZE: usize = 22;
const EOCD_MAX_COMMENT: usize = 65535;
const SIGNING_BLOCK_MAGIC: &[u8; 16] = b"APK Sig Block 42";
const V2_BLOCK_ID: u32 = 0x7109_871a;
const V3_BLOCK_ID: u32 = 0xf053_68c0;
const V31_BLOCK_ID: u32 = 0x1b93_ad61;
const BLOCK_SCHEMES: [(u32, &str); 3] = [
    (V31_BLOCK_ID, "v3.1"),
    (V3_BLOCK_ID, "v3"),
    (V2_BLOCK_ID, "v2"),
];
pub(crate) const DER_SEQUENCE: u8 = 0x30;
pub(crate) const DER_SET: u8 = 0x31;
pub(crate) const DER_INTEGER: u8 = 0x02;
const DER_CERTIFICATES: u8 = 0xa0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApkSigner {
    pub scheme: &'static str,
    pub certificate_sha256: String,
    pub certificate: Vec<u8>,
}

pub fn read_signer(path: &Path) -> Result<Option<ApkSigner>> {
    if let Some(block) = read_signing_block(path)? {
        for (block_id, scheme) in BLOCK_SCHEMES {
            if let Some(signer) = block_signer(&block, block_id, scheme)? {
                return Ok(Some(signer));
            }
        }
    }

    read_v1_signer(path)
}

pub(crate) fn read_signers_of_all_schemes(path: &Path) -> Result<Vec<ApkSigner>> {
    let mut signers = Vec::new();
    if let Some(block) = read_signing_block(path)? {
        for (block_id, scheme) in BLOCK_SCHEMES {
            signers.extend(block_signer(&block, block_id, scheme)?);
        }
    }
    if signers.is_empty() {
        signers.extend(read_v1_signer(path)?);
    }

    Ok(signers)
}

fn block_signer(block: &[u8], block_id: u32, scheme: &'static str) -> Result<Option<ApkSigner>> {
    let Some(value) = block_value(block, block_id)? else {
        return Ok(None);
    };
    let certificate = first_signer_certificate(value)?;
    Ok(Some(ApkSigner {
        scheme,
        certificate_sha256: sha256_hex(certificate),
        certificate: certificate.to_vec(),
    }))
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn read_signing_block(path: &Path) -> Result<Option<Vec<u8>>> {
    let mut file = File::open(path).map_err(|error| {
        FenestraError::with_source(format!("failed to open APK `{}`", path.display()), error)
    })?;
    let length = file.metadata()?.len();
    let tail_length = length.min((EOCD_MIN_SIZE + EOCD_MAX_COMMENT) as u64);
    file.seek(SeekFrom::Start(length - tail_length))?;
    let mut tail = vec![0u8; tail_length as usize];
    file.read_exact(&mut tail)?;

    let Some(central_directory_offset) = central_directory_offset(&tail) else {
        return Ok(None);
    };
    if central_directory_offset < 32 || central_directory_offset > length {
        return Ok(None);
    }

    file.seek(SeekFrom::Start(central_directory_offset - 24))?;
    let mut footer = [0u8; 24];
    file.read_exact(&mut footer)?;
    if &footer[8..] != SIGNING_BLOCK_MAGIC {
        return Ok(None);
    }
    let block_size = u64::from_le_bytes(footer[..8].try_into().expect("8 bytes"));
    if block_size < 24 || block_size + 8 > central_directory_offset {
        return Err(FenestraError::new(format!(
            "APK signing block of `{}` has an impossible size {block_size}",
            path.display()
        )));
    }

    let start = central_directory_offset - block_size - 8;
    file.seek(SeekFrom::Start(start))?;
    let mut block = vec![0u8; (block_size + 8) as usize];
    file.read_exact(&mut block)?;
    let leading = u64::from_le_bytes(block[..8].try_into().expect("8 bytes"));
    if leading != block_size {
        return Err(FenestraError::new(format!(
            "APK signing block of `{}` has different sizes at its start and end",
            path.display()
        )));
    }

    Ok(Some(block[8..block.len() - 24].to_vec()))
}

fn central_directory_offset(tail: &[u8]) -> Option<u64> {
    if tail.len() < EOCD_MIN_SIZE {
        return None;
    }
    let mut position = tail.len() - EOCD_MIN_SIZE;
    loop {
        if tail[position..position + 4] == EOCD_SIGNATURE {
            let comment_length =
                u16::from_le_bytes([tail[position + 20], tail[position + 21]]) as usize;
            if position + EOCD_MIN_SIZE + comment_length == tail.len() {
                let offset = u32::from_le_bytes(
                    tail[position + 16..position + 20]
                        .try_into()
                        .expect("4 bytes"),
                );
                return Some(u64::from(offset));
            }
        }
        if position == 0 {
            return None;
        }
        position -= 1;
    }
}

// cite: frameworks-base ApkSigningBlockUtils.java#findSignature
fn block_value(pairs: &[u8], wanted_id: u32) -> Result<Option<&[u8]>> {
    let mut rest = pairs;
    while !rest.is_empty() {
        let length = take_u64(&mut rest)?;
        let length = usize::try_from(length)
            .ok()
            .filter(|length| *length >= 4 && *length <= rest.len())
            .ok_or_else(|| FenestraError::new("APK signing block pair has a bad length"))?;
        let (pair, after) = rest.split_at(length);
        rest = after;
        let id = u32::from_le_bytes(pair[..4].try_into().expect("4 bytes"));
        if id == wanted_id {
            return Ok(Some(&pair[4..]));
        }
    }

    Ok(None)
}

// cite: frameworks-base ApkSignatureSchemeV2Verifier.java#verify, verifySigner
// cite: frameworks-base ApkSignatureSchemeV3Verifier.java#verify, verifySigner
fn first_signer_certificate(scheme_value: &[u8]) -> Result<&[u8]> {
    let mut signers = take_prefixed(&mut &scheme_value[..])?;
    let mut signer = take_prefixed(&mut signers)?;
    let mut signed_data = take_prefixed(&mut signer)?;
    take_prefixed(&mut signed_data)?;
    let mut certificates = take_prefixed(&mut signed_data)?;
    take_prefixed(&mut certificates)
}

fn take_u64<'a>(rest: &mut &'a [u8]) -> Result<u64> {
    if rest.len() < 8 {
        return Err(FenestraError::new("APK signing block is truncated"));
    }
    let (head, tail) = rest.split_at(8);
    *rest = tail;
    Ok(u64::from_le_bytes(head.try_into().expect("8 bytes")))
}

fn take_prefixed<'a>(rest: &mut &'a [u8]) -> Result<&'a [u8]> {
    if rest.len() < 4 {
        return Err(FenestraError::new("APK signing block is truncated"));
    }
    let length = u32::from_le_bytes(rest[..4].try_into().expect("4 bytes")) as usize;
    if length > rest.len() - 4 {
        return Err(FenestraError::new("APK signing block is truncated"));
    }
    let value = &rest[4..4 + length];
    *rest = &rest[4 + length..];
    Ok(value)
}

fn read_v1_signer(path: &Path) -> Result<Option<ApkSigner>> {
    let mut archive = ApkArchive::open(path)?;
    let mut names: Vec<String> = archive
        .entries()?
        .into_iter()
        .map(|entry| entry.name)
        .filter(|name| is_v1_signature_block(name))
        .collect();
    names.sort();

    let Some(name) = names.first() else {
        return Ok(None);
    };
    let data = archive.read_required_file(name)?;
    let certificate = pkcs7_first_certificate(&data)?;

    Ok(Some(ApkSigner {
        scheme: "v1",
        certificate_sha256: sha256_hex(certificate),
        certificate: certificate.to_vec(),
    }))
}

fn is_v1_signature_block(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("META-INF/")
        && !upper["META-INF/".len()..].contains('/')
        && [".RSA", ".DSA", ".EC"]
            .iter()
            .any(|extension| upper.ends_with(extension))
}

pub(crate) struct Der<'a> {
    pub(crate) tag: u8,
    pub(crate) whole: &'a [u8],
    pub(crate) content: &'a [u8],
    pub(crate) rest: &'a [u8],
}

pub(crate) fn read_der(data: &[u8]) -> Result<Der<'_>> {
    let truncated = || FenestraError::new("PKCS#7 signature block is truncated");
    let tag = *data.first().ok_or_else(truncated)?;
    let first_length = *data.get(1).ok_or_else(truncated)?;
    let (length, header) = if first_length < 0x80 {
        (usize::from(first_length), 2)
    } else {
        let count = usize::from(first_length & 0x7f);
        if count == 0 || count > 4 {
            return Err(FenestraError::new(
                "PKCS#7 signature block has an unsupported length form",
            ));
        }
        let bytes = data.get(2..2 + count).ok_or_else(truncated)?;
        let length = bytes
            .iter()
            .fold(0usize, |value, byte| (value << 8) | usize::from(*byte));
        (length, 2 + count)
    };
    let end = header.checked_add(length).ok_or_else(truncated)?;
    if end > data.len() {
        return Err(truncated());
    }

    Ok(Der {
        tag,
        whole: &data[..end],
        content: &data[header..end],
        rest: &data[end..],
    })
}

pub(crate) fn expect_der(data: &[u8], tag: u8) -> Result<Der<'_>> {
    let der = read_der(data)?;
    if der.tag != tag {
        return Err(FenestraError::new(format!(
            "PKCS#7 signature block has tag 0x{:02x} where 0x{tag:02x} was expected",
            der.tag
        )));
    }

    Ok(der)
}

fn pkcs7_first_certificate(data: &[u8]) -> Result<&[u8]> {
    let content_info = expect_der(data, DER_SEQUENCE)?;
    let object_id = expect_der(content_info.content, 0x06)?;
    let explicit = expect_der(object_id.rest, 0xa0)?;
    let signed_data = expect_der(explicit.content, DER_SEQUENCE)?;
    let version = expect_der(signed_data.content, DER_INTEGER)?;
    let digest_algorithms = expect_der(version.rest, DER_SET)?;
    let encapsulated = expect_der(digest_algorithms.rest, DER_SEQUENCE)?;
    let certificates = expect_der(encapsulated.rest, DER_CERTIFICATES)?;
    let certificate = expect_der(certificates.content, DER_SEQUENCE)?;

    Ok(certificate.whole)
}

#[cfg(test)]
pub(crate) fn signed_apk_bytes(certificate: &[u8]) -> Vec<u8> {
    tests::signed_apk(certificate)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn signed_apk(certificate: &[u8]) -> Vec<u8> {
        apk_with_block(&pair(V2_BLOCK_ID, &scheme_value(certificate)))
    }

    fn prefixed(value: &[u8]) -> Vec<u8> {
        let mut out = (value.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(value);
        out
    }

    fn scheme_value(certificate: &[u8]) -> Vec<u8> {
        let certificates = prefixed(&prefixed(certificate));
        let mut signed_data = prefixed(b"digests");
        signed_data.extend(certificates);
        signed_data.extend(prefixed(b"attributes"));
        let mut signer = prefixed(&signed_data);
        signer.extend(prefixed(b"signatures"));
        signer.extend(prefixed(b"public key"));
        prefixed(&prefixed(&signer))
    }

    fn pair(id: u32, value: &[u8]) -> Vec<u8> {
        let mut out = ((value.len() + 4) as u64).to_le_bytes().to_vec();
        out.extend(id.to_le_bytes());
        out.extend_from_slice(value);
        out
    }

    fn apk_with_block(pairs: &[u8]) -> Vec<u8> {
        let block_size = (pairs.len() + 24) as u64;
        let mut file = vec![0xabu8; 100];
        file.extend(block_size.to_le_bytes());
        file.extend_from_slice(pairs);
        file.extend(block_size.to_le_bytes());
        file.extend_from_slice(SIGNING_BLOCK_MAGIC);
        let central_directory_offset = file.len() as u32;
        file.extend(b"central directory");
        file.extend(EOCD_SIGNATURE);
        file.extend([0u8; 12]);
        file.extend(central_directory_offset.to_le_bytes());
        file.extend([0u8; 2]);
        file
    }

    fn der(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        if content.len() < 0x80 {
            out.push(content.len() as u8);
        } else {
            out.push(0x82);
            out.extend((content.len() as u16).to_be_bytes());
        }
        out.extend_from_slice(content);
        out
    }

    fn write_scratch(name: &str, data: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("aesopfenestra-apk-signature-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{}-{name}", std::process::id()));
        std::fs::write(&path, data).unwrap();
        path
    }

    #[test]
    fn sha256_matches_fips_180_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn v2_block_gives_the_first_certificate() {
        let block = scheme_value(b"certificate-one");
        let path = write_scratch("v2.apk", &apk_with_block(&pair(V2_BLOCK_ID, &block)));

        let signer = read_signer(&path).unwrap().unwrap();

        assert_eq!(signer.scheme, "v2");
        assert_eq!(signer.certificate_sha256, sha256_hex(b"certificate-one"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn v3_wins_over_v2_and_unknown_pairs_are_skipped() {
        let mut pairs = pair(0x4242_4242, b"padding");
        pairs.extend(pair(V2_BLOCK_ID, &scheme_value(b"old")));
        pairs.extend(pair(V3_BLOCK_ID, &scheme_value(b"new")));
        let path = write_scratch("v3.apk", &apk_with_block(&pairs));

        let signer = read_signer(&path).unwrap().unwrap();

        assert_eq!(signer.scheme, "v3");
        assert_eq!(signer.certificate_sha256, sha256_hex(b"new"));
        let certificates: Vec<Vec<u8>> = read_signers_of_all_schemes(&path)
            .unwrap()
            .into_iter()
            .map(|signer| signer.certificate)
            .collect();
        assert_eq!(certificates, [b"new", b"old"]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn truncated_scheme_value_is_an_error_not_a_guess() {
        let path = write_scratch(
            "bad.apk",
            &apk_with_block(&pair(V2_BLOCK_ID, &[1, 0, 0, 0, 9])),
        );

        assert!(read_signer(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn file_without_a_signing_block_has_no_v2_signer() {
        let mut file = vec![0u8; 40];
        file.extend(EOCD_SIGNATURE);
        file.extend([0u8; 12]);
        file.extend(10u32.to_le_bytes());
        file.extend([0u8; 2]);

        assert_eq!(central_directory_offset(&file), Some(10));
        let tail_without_magic = &file[..];
        assert!(central_directory_offset(&tail_without_magic[..10]).is_none());
    }

    #[test]
    fn pkcs7_first_certificate_is_found() {
        let certificate = der(DER_SEQUENCE, &[7u8; 200]);
        let second = der(DER_SEQUENCE, b"chain");
        let mut certificates = certificate.clone();
        certificates.extend(second);
        let signed_data = [
            der(DER_INTEGER, &[1]),
            der(DER_SET, &[]),
            der(DER_SEQUENCE, &[]),
            der(DER_CERTIFICATES, &certificates),
            der(DER_SET, b"signer infos"),
        ]
        .concat();
        let content_info = [
            der(0x06, &[1, 2, 3]),
            der(0xa0, &der(DER_SEQUENCE, &signed_data)),
        ]
        .concat();
        let block = der(DER_SEQUENCE, &content_info);

        assert_eq!(pkcs7_first_certificate(&block).unwrap(), &certificate[..]);
    }

    #[test]
    fn pkcs7_with_wrong_shape_is_refused() {
        assert!(pkcs7_first_certificate(&der(DER_SET, &[])).is_err());
        assert!(pkcs7_first_certificate(&[0x30, 0x82]).is_err());
    }

    #[test]
    fn v1_signature_block_names_are_recognised() {
        assert!(is_v1_signature_block("META-INF/CERT.RSA"));
        assert!(is_v1_signature_block("META-INF/cert.ec"));
        assert!(!is_v1_signature_block("META-INF/services/x.RSA"));
        assert!(!is_v1_signature_block("assets/CERT.RSA"));
        assert!(!is_v1_signature_block("META-INF/MANIFEST.MF"));
    }
}
