use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::net::uri_parts::{encode_uri_component, split_uri};
use crate::framework::android::view::impls::helpers::uri_string_field;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

const BUILDER: &str = "Landroid/net/Uri$Builder;";

// cite: frameworks-base Uri.java#Builder, buildUpon, scheme, authority, encodedAuthority, path, encodedPath, appendEncodedPath, appendPath, appendQueryParameter, clearQuery, build
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: BUILDER,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init,
        },
        MethodSpec {
            name: "appendEncodedPath",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: append_encoded_path,
        },
        MethodSpec {
            name: "appendPath",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: append_path,
        },
        MethodSpec {
            name: "scheme",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: set_scheme,
        },
        MethodSpec {
            name: "authority",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: set_authority,
        },
        MethodSpec {
            name: "encodedAuthority",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: set_encoded_authority,
        },
        MethodSpec {
            name: "path",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: set_path,
        },
        MethodSpec {
            name: "encodedPath",
            proto: "(Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: set_encoded_path,
        },
        MethodSpec {
            name: "appendQueryParameter",
            proto: "(Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri$Builder;",
            handler: append_query_parameter,
        },
        MethodSpec {
            name: "clearQuery",
            proto: "()Landroid/net/Uri$Builder;",
            handler: clear_query,
        },
        MethodSpec {
            name: "build",
            proto: "()Landroid/net/Uri;",
            handler: build,
        },
    ],
}];

pub(crate) fn build_upon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(uri) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::String(text)) = call.read_field(uri, &uri_string_field()) else {
        return Ok(None);
    };
    let parts = split_uri(&text);
    let builder = call.alloc_object(BUILDER);
    let opaque_part = parts.opaque.then(|| match parts.query {
        Some(query) => format!("{}?{query}", parts.path),
        None => parts.path.to_owned(),
    });
    let components = [
        ("scheme", parts.scheme.map(str::to_owned)),
        ("authority", parts.authority.map(str::to_owned)),
        ("path", (!parts.opaque).then(|| parts.path.to_owned())),
        (
            "query",
            if parts.opaque {
                None
            } else {
                parts.query.map(str::to_owned)
            },
        ),
        ("fragment", parts.fragment.map(str::to_owned)),
        ("opaquePart", opaque_part),
    ];
    for (name, value) in components {
        write_component(call, &builder, name, value.as_deref());
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn set_component(
    call: &mut FrameworkCall<'_>,
    name: &str,
    encode: fn(&str) -> String,
    hierarchical: bool,
) -> Result<Option<DexExecutionResult>> {
    let (Some(builder), Some(value)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let value = match value {
        DexValue::Null => None,
        value => match call.vm().string_text(&value) {
            Some(text) => Some(encode(&text)),
            None => return Ok(None),
        },
    };
    write_component(call, &builder, name, value.as_deref());
    if hierarchical {
        write_component(call, &builder, "opaquePart", None);
    }
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn encode_path(path: &str) -> String {
    path.split('/')
        .map(encode_uri_component)
        .collect::<Vec<_>>()
        .join("/")
}

fn set_scheme(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_component(call, "scheme", str::to_owned, false)
}

fn set_authority(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_component(call, "authority", encode_uri_component, true)
}

fn set_encoded_authority(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_component(call, "authority", str::to_owned, true)
}

fn set_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_component(call, "path", encode_path, true)
}

fn set_encoded_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_component(call, "path", str::to_owned, true)
}

fn append_query_parameter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(builder), Some(key), Some(value)) = (
        call.arg(0).cloned(),
        call.arg(1).cloned(),
        call.arg(2).cloned(),
    ) else {
        return Ok(None);
    };
    let Some(key) = call.vm().string_text(&key) else {
        return Ok(None);
    };
    let value = match value {
        DexValue::Null => "null".to_owned(),
        value => match call.vm().string_text(&value) {
            Some(text) => text,
            None => return Ok(None),
        },
    };
    let parameter = format!(
        "{}={}",
        encode_uri_component(&key),
        encode_uri_component(&value)
    );
    let query = match read_component(call, &builder, "query") {
        Some(old) if !old.is_empty() => format!("{old}&{parameter}"),
        _ => parameter,
    };
    write_component(call, &builder, "query", Some(&query));
    write_component(call, &builder, "opaquePart", None);
    Ok(Some(DexExecutionResult::Value(builder)))
}

fn clear_query(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    write_component(call, &builder, "query", None);
    Ok(Some(DexExecutionResult::Value(builder)))
}

// cite: frameworks-base Uri.java#appendEncodedSegment
fn append_encoded_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    append_segment(call, false)
}

// cite: frameworks-base Uri.java#appendPath, encode
fn append_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    append_segment(call, true)
}

fn append_segment(
    call: &mut FrameworkCall<'_>,
    encode: bool,
) -> Result<Option<DexExecutionResult>> {
    let (Some(builder), Some(segment)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let Some(segment) = call.vm().string_text(&segment) else {
        return Ok(None);
    };
    let segment = if encode {
        encode_uri_component(&segment)
    } else {
        segment
    };
    let path = match read_component(call, &builder, "path") {
        None => format!("/{segment}"),
        Some(old) if old.is_empty() => format!("/{segment}"),
        Some(old) if old.ends_with('/') => format!("{old}{segment}"),
        Some(old) => format!("{old}/{segment}"),
    };
    write_component(call, &builder, "path", Some(&path));
    write_component(call, &builder, "opaquePart", None);
    Ok(Some(DexExecutionResult::Value(builder)))
}

// cite: frameworks-base Uri.java#build, makeAbsolute, makeUriString
fn build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let scheme = read_component(call, &builder, "scheme");
    let fragment = read_component(call, &builder, "fragment");
    let mut text = String::new();
    if let Some(scheme) = &scheme {
        text.push_str(scheme);
        text.push(':');
    }
    if let Some(opaque_part) = read_component(call, &builder, "opaquePart") {
        if scheme.is_none() {
            return Ok(None);
        }
        text.push_str(&opaque_part);
    } else {
        let authority = read_component(call, &builder, "authority");
        let path = read_component(call, &builder, "path").unwrap_or_default();
        let query = read_component(call, &builder, "query").unwrap_or_default();
        let has_scheme_or_authority = scheme.is_some() || authority.is_some();
        if let Some(authority) = &authority {
            text.push_str("//");
            text.push_str(authority);
        }
        if has_scheme_or_authority && !path.is_empty() && !path.starts_with('/') {
            text.push('/');
        }
        text.push_str(&path);
        if !query.is_empty() {
            text.push('?');
            text.push_str(&query);
        }
    }
    if let Some(fragment) = fragment.filter(|fragment| !fragment.is_empty()) {
        text.push('#');
        text.push_str(&fragment);
    }

    let uri = call.alloc_object("Landroid/net/Uri;");
    call.write_field(&uri, &uri_string_field(), DexValue::String(Rc::from(text)));
    Ok(Some(DexExecutionResult::Value(uri)))
}

fn component_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: BUILDER.to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: name.to_owned(),
    }
}

fn read_component(call: &FrameworkCall<'_>, builder: &DexValue, name: &str) -> Option<String> {
    match call.read_field(builder, &component_field(name))? {
        DexValue::String(text) => Some(text.to_string()),
        _ => None,
    }
}

fn write_component(call: &FrameworkCall<'_>, builder: &DexValue, name: &str, value: Option<&str>) {
    let value = match value {
        Some(text) => DexValue::String(Rc::from(text)),
        None => DexValue::Null,
    };
    call.write_field(builder, &component_field(name), value);
}
