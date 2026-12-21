pub(crate) struct UriParts<'a> {
    pub(crate) scheme: Option<&'a str>,
    pub(crate) authority: Option<&'a str>,
    pub(crate) path: &'a str,
    pub(crate) query: Option<&'a str>,
    pub(crate) fragment: Option<&'a str>,
    pub(crate) opaque: bool,
}

// cite: frameworks-base Uri.java#parse, findSchemeSeparator, findFragmentSeparator, parseAuthority, parsePath, parseQuery
pub(crate) fn split_uri(text: &str) -> UriParts<'_> {
    let (without_fragment, fragment) = match text.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (text, None),
    };
    let (without_query, query) = match without_fragment.split_once('?') {
        Some((rest, query)) => (rest, Some(query)),
        None => (without_fragment, None),
    };
    let (scheme, after_scheme) = match without_query.split_once(':') {
        Some((scheme, rest)) => (Some(scheme), rest),
        None => (None, without_query),
    };
    let (authority, path) = if let Some(rest) = after_scheme.strip_prefix("//") {
        match rest.find('/') {
            Some(index) => (Some(&rest[..index]), &rest[index..]),
            None => (Some(rest), ""),
        }
    } else {
        (None, after_scheme)
    };
    let opaque = scheme.is_some() && !after_scheme.starts_with('/');

    UriParts {
        scheme,
        authority,
        path,
        query,
        fragment,
        opaque,
    }
}

// cite: frameworks-base Uri.java#encode, isAllowed
pub(crate) fn encode_uri_component(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"_-!.~'()*".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
