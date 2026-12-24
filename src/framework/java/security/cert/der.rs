#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GeneralName {
    Rfc822(String),
    Dns(String),
    Uri(String),
    IpAddress(String),
}

impl GeneralName {
    pub(crate) fn type_code(&self) -> i32 {
        match self {
            GeneralName::Rfc822(_) => 1,
            GeneralName::Dns(_) => 2,
            GeneralName::Uri(_) => 6,
            GeneralName::IpAddress(_) => 7,
        }
    }

    pub(crate) fn text(&self) -> &str {
        match self {
            GeneralName::Rfc822(text)
            | GeneralName::Dns(text)
            | GeneralName::Uri(text)
            | GeneralName::IpAddress(text) => text,
        }
    }
}

struct Tlv<'a> {
    tag: u8,
    content: &'a [u8],
}

fn read_tlv(input: &[u8]) -> Option<(Tlv<'_>, &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first & 0x80 == 0 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let mut length = 0usize;
        for byte in &rest[..count] {
            length = (length << 8) | usize::from(*byte);
        }
        (length, &rest[count..])
    };
    if rest.len() < length {
        return None;
    }
    Some((
        Tlv {
            tag,
            content: &rest[..length],
        },
        &rest[length..],
    ))
}

const TAG_SEQUENCE: u8 = 0x30;
const TAG_OCTET_STRING: u8 = 0x04;
const TAG_BOOLEAN: u8 = 0x01;
const TAG_EXTENSIONS: u8 = 0xa3;
const SUBJECT_ALT_NAME_OID: [u8; 3] = [0x55, 0x1d, 0x11];

fn format_ip(bytes: &[u8]) -> Option<String> {
    match bytes.len() {
        4 => Some(std::net::Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]).to_string()),
        16 => {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(bytes);
            Some(std::net::Ipv6Addr::from(octets).to_string())
        }
        _ => None,
    }
}

fn general_names(content: &[u8]) -> Vec<GeneralName> {
    let mut names = Vec::new();
    let mut rest = content;
    while let Some((entry, next)) = read_tlv(rest) {
        rest = next;
        let name = match entry.tag {
            0x81 => std::str::from_utf8(entry.content)
                .ok()
                .map(|text| GeneralName::Rfc822(text.to_owned())),
            0x82 => std::str::from_utf8(entry.content)
                .ok()
                .map(|text| GeneralName::Dns(text.to_owned())),
            0x86 => std::str::from_utf8(entry.content)
                .ok()
                .map(|text| GeneralName::Uri(text.to_owned())),
            0x87 => format_ip(entry.content).map(GeneralName::IpAddress),
            _ => None,
        };
        names.extend(name);
    }
    names
}

fn field_of_certificate(certificate: &[u8], index: usize) -> Option<&[u8]> {
    let (outer, _) = read_tlv(certificate)?;
    let (tbs, _) = read_tlv(outer.content)?;
    let mut rest = tbs.content;
    if rest.first() == Some(&0xa0) {
        rest = read_tlv(rest)?.1;
    }
    for _ in 0..index {
        rest = read_tlv(rest)?.1;
    }
    let (_, after) = read_tlv(rest)?;
    Some(&rest[..rest.len() - after.len()])
}

// cite: libcore X509Certificate.java#getIssuerX500Principal
pub(crate) fn issuer_name(certificate: &[u8]) -> Option<&[u8]> {
    field_of_certificate(certificate, 2)
}

// cite: libcore X509Certificate.java#getSubjectX500Principal
pub(crate) fn subject_name(certificate: &[u8]) -> Option<&[u8]> {
    field_of_certificate(certificate, 4)
}

// cite: libcore Certificate.java#getPublicKey
pub(crate) fn subject_public_key_info(certificate: &[u8]) -> Option<&[u8]> {
    field_of_certificate(certificate, 5)
}

// cite: libcore X509Certificate.java#getSubjectAlternativeNames
pub(crate) fn first_element_len(input: &[u8]) -> Option<usize> {
    let (_, rest) = read_tlv(input)?;
    Some(input.len() - rest.len())
}

pub(crate) fn subject_alternative_names(certificate: &[u8]) -> Option<Vec<GeneralName>> {
    let (outer, _) = read_tlv(certificate)?;
    if outer.tag != TAG_SEQUENCE {
        return None;
    }
    let (tbs, _) = read_tlv(outer.content)?;
    if tbs.tag != TAG_SEQUENCE {
        return None;
    }
    let mut rest = tbs.content;
    let mut extensions = None;
    while let Some((field, next)) = read_tlv(rest) {
        rest = next;
        if field.tag == TAG_EXTENSIONS {
            extensions = Some(field.content);
        }
    }
    let Some(extensions) = extensions else {
        return Some(Vec::new());
    };
    let (list, _) = read_tlv(extensions)?;
    let mut rest = list.content;
    while let Some((extension, next)) = read_tlv(rest) {
        rest = next;
        let (oid, after_oid) = read_tlv(extension.content)?;
        if oid.content != SUBJECT_ALT_NAME_OID {
            continue;
        }
        let (mut value, after_value) = read_tlv(after_oid)?;
        if value.tag == TAG_BOOLEAN {
            value = read_tlv(after_value)?.0;
        }
        if value.tag != TAG_OCTET_STRING {
            return None;
        }
        let (names, _) = read_tlv(value.content)?;
        return Some(general_names(names.content));
    }
    Some(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: libcore X509Certificate.java#getPublicKey
    #[test]
    fn public_key_info_is_the_seventh_field_of_a_v3_certificate_rfc5280() {
        let certificate = [
            0x30, 0x13, 0x30, 0x11, 0xa0, 0x00, 0x02, 0x00, 0x30, 0x00, 0x30, 0x00, 0x30, 0x00,
            0x30, 0x00, 0x30, 0x03, 0x05, 0x01, 0x07,
        ];
        assert_eq!(
            subject_public_key_info(&certificate),
            Some(&[0x30, 0x03, 0x05, 0x01, 0x07][..])
        );
    }
}
