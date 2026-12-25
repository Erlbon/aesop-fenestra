// cite: libcore URL.java#URL, isValidProtocol
// cite: libcore URLStreamHandler.java#parseURL
pub(crate) fn resolve_url(context: &str, spec: &str) -> Option<String> {
    let spec = spec.trim_matches(|character| character <= ' ');
    if has_protocol(spec) {
        return Some(spec.to_owned());
    }
    if !has_protocol(context) {
        return None;
    }
    let (context, _) = split_at_first(context, "#");
    if spec.is_empty() || spec.starts_with('#') {
        return Some(format!("{context}{spec}"));
    }
    let (protocol, rest) = context.split_once(':')?;
    if spec.starts_with("//") {
        return Some(format!("{protocol}:{spec}"));
    }
    let rest = rest.strip_prefix("//")?;
    let (authority, file) = split_at_first(rest, "/?");
    let (context_path, _) = split_at_first(file, "?");
    let (spec_path, spec_tail) = split_at_first(spec, "?#");
    let path = if spec_path.is_empty() {
        context_path.to_owned()
    } else if spec_path.starts_with('/') {
        spec_path.to_owned()
    } else {
        match context_path.rfind('/') {
            Some(index) => format!("{}{spec_path}", &context_path[..=index]),
            None => format!("/{spec_path}"),
        }
    };
    Some(format!(
        "{protocol}://{authority}{}{spec_tail}",
        remove_dot_segments(&path)
    ))
}

fn has_protocol(spec: &str) -> bool {
    let Some(colon) = spec.find([':', '/']) else {
        return false;
    };
    let protocol = &spec[..colon];
    spec[colon..].starts_with(':')
        && protocol.starts_with(|character: char| character.is_ascii_alphabetic())
        && protocol
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".+-".contains(character))
}

fn split_at_first<'a>(text: &'a str, separators: &str) -> (&'a str, &'a str) {
    let index = text
        .find(|character| separators.contains(character))
        .unwrap_or(text.len());
    text.split_at(index)
}

fn remove_dot_segments(path: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut segments = path.split('/').skip(1).peekable();
    while let Some(segment) = segments.next() {
        let is_last = segments.peek().is_none();
        match segment {
            "." | ".." => {
                if segment == ".." {
                    kept.pop();
                }
                if is_last {
                    kept.push("");
                }
            }
            _ => kept.push(segment),
        }
    }
    if kept.is_empty() {
        return String::new();
    }
    format!("/{}", kept.join("/"))
}

// cite: libcore URI.java#getHost, parseAuthority, parseServer
pub(crate) fn uri_host_from_string(uri: &str) -> Option<String> {
    let (_scheme, rest) = uri.split_once(':')?;
    let rest = rest.strip_prefix("//")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return None;
    }

    let host_port = match authority.split_once('@') {
        Some((_userinfo, host_port)) => host_port,
        None => authority,
    };

    if let Some(bracketed) = host_port.strip_prefix('[') {
        let end = bracketed.find(']')?;
        return Some(format!("[{}]", &bracketed[..end]));
    }

    let host = match host_port.split_once(':') {
        Some((host, _port)) => host,
        None => host_port,
    };
    if host.is_empty() {
        return None;
    }

    Some(host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::resolve_url;

    // cite: libcore URL.java#URL
    // cite: libcore URLStreamHandler.java#parseURL
    #[test]
    fn url_resolves_a_location_against_its_context_as_libcore_does() {
        let context = "https://example.com/a/b/c.mov?x=1#top";
        for (spec, expected) in [
            ("https://other.test/v?t=1", "https://other.test/v?t=1"),
            ("//cdn.test/v", "https://cdn.test/v"),
            (
                "/v/1.mov?sig=a/../b",
                "https://example.com/v/1.mov?sig=a/../b",
            ),
            ("d.mov", "https://example.com/a/b/d.mov"),
            ("../d.mov", "https://example.com/a/d.mov"),
            ("?y=2", "https://example.com/a/b/c.mov?y=2"),
        ] {
            assert_eq!(resolve_url(context, spec).as_deref(), Some(expected));
        }
        assert_eq!(resolve_url("no-protocol", "x"), None);
    }
}
