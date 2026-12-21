use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::net::uri_parts::encode_uri_component;
use crate::framework::android::view::impls::helpers::uri_string_field;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: frameworks-base Uri.java#Uri, parse, fromParts, getScheme, getSchemeSpecificPart, getQuery, getFragment, getHost, getAuthority, getPath, getLastPathSegment, getPathSegments, getQueryParameterNames, getQueryParameters, getQueryParameter, toString
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/net/Uri;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/Parcelable;", "Ljava/lang/Comparable;"],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "parse",
            proto: "(Ljava/lang/String;)Landroid/net/Uri;",
            handler: parse,
        },
        MethodSpec {
            name: "fromParts",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri;",
            handler: from_parts,
        },
        MethodSpec {
            name: "buildUpon",
            proto: "()Landroid/net/Uri$Builder;",
            handler: crate::framework::android::net::uri_builder::build_upon,
        },
        MethodSpec {
            name: "getScheme",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getSchemeSpecificPart",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getQuery",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getFragment",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getHost",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getAuthority",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getPath",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getLastPathSegment",
            proto: "()Ljava/lang/String;",
            handler: get_component,
        },
        MethodSpec {
            name: "getPathSegments",
            proto: "()Ljava/util/List;",
            handler: get_path_segments,
        },
        MethodSpec {
            name: "getQueryParameterNames",
            proto: "()Ljava/util/Set;",
            handler: get_query_parameter_names,
        },
        MethodSpec {
            name: "getQueryParameters",
            proto: "(Ljava/lang/String;)Ljava/util/List;",
            handler: get_query_parameters,
        },
        MethodSpec {
            name: "getQueryParameter",
            proto: "(Ljava/lang/String;)Ljava/lang/String;",
            handler: get_query_parameter,
        },
        MethodSpec {
            name: "toString",
            proto: "()Ljava/lang/String;",
            handler: to_string,
        },
    ],
}];

fn parse(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .parse_uri(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Uri.java#fromParts, OpaqueUri, toString
fn from_parts(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(scheme), Some(specific_part), Some(fragment)) = (
        call.arg(0).cloned(),
        call.arg(1).cloned(),
        call.arg(2).cloned(),
    ) else {
        return Ok(None);
    };
    let (Some(scheme), Some(specific_part)) = (
        call.vm().string_text(&scheme),
        call.vm().string_text(&specific_part),
    ) else {
        let exception = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(exception)));
    };
    let mut text = format!("{scheme}:{}", encode_uri_component(&specific_part));
    if let Some(fragment) = call.vm().string_text(&fragment) {
        text.push('#');
        text.push_str(&encode_uri_component(&fragment));
    }
    let uri = call.alloc_object("Landroid/net/Uri;");
    call.write_field(&uri, &uri_string_field(), DexValue::String(Rc::from(text)));
    Ok(Some(DexExecutionResult::Value(uri)))
}

fn get_component(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let component = match call.method().name.as_str() {
        "getScheme" => "scheme",
        "getSchemeSpecificPart" => "schemeSpecificPart",
        "getQuery" => "query",
        "getFragment" => "fragment",
        "getHost" => "host",
        "getAuthority" => "authority",
        "getPath" => "path",
        "getLastPathSegment" => "lastPathSegment",
        _ => return Ok(None),
    };
    Ok(call
        .vm()
        .uri_component(invocation, component)
        .map(DexExecutionResult::Value))
}

fn get_path_segments(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .uri_path_segments(invocation)
        .map(DexExecutionResult::Value))
}

fn get_query_parameter_names(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(pairs) = call.vm().uri_query_pairs(invocation) else {
        return Ok(None);
    };
    let mut names = Vec::new();
    for (name, _) in pairs {
        let value = DexValue::String(Rc::from(name));
        if !names.contains(&value) {
            names.push(value);
        }
    }
    let set = call.alloc_object("Ljava/util/LinkedHashSet;");
    let key = call.value_identity_key(&set);
    call.collections_mut().list_entries.insert(key, names);
    Ok(Some(DexExecutionResult::Value(set)))
}

fn get_query_parameters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::String(wanted)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    let Some(pairs) = call.vm().uri_query_pairs(invocation) else {
        return Ok(None);
    };
    let values: Vec<DexValue> = pairs
        .into_iter()
        .filter(|(name, _)| name.as_str() == wanted.as_ref())
        .map(|(_, value)| DexValue::String(Rc::from(value)))
        .collect();
    let list = call.alloc_object("Ljava/util/ArrayList;");
    let key = call.value_identity_key(&list);
    call.collections_mut().list_entries.insert(key, values);
    Ok(Some(DexExecutionResult::Value(list)))
}

fn get_query_parameter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::String(wanted)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    let Some(pairs) = call.vm().uri_query_pairs(invocation) else {
        return Ok(None);
    };
    let value = pairs
        .into_iter()
        .find(|(name, _)| name.as_str() == wanted.as_ref())
        .map(|(_, value)| DexValue::String(Rc::from(value)))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .uri_to_string(invocation)
        .map(DexExecutionResult::Value))
}
