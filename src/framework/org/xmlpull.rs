use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_INTERFACE, ACC_PUBLIC};

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Lorg/xmlpull/v1/XmlPullParser;",
    superclass: None,
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_INTERFACE,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "setInput",
            proto: "(Ljava/io/InputStream;Ljava/lang/String;)V",
            handler: set_input,
        },
        MethodSpec {
            name: "getEventType",
            proto: "()I",
            handler: get_event_type,
        },
        MethodSpec {
            name: "next",
            proto: "()I",
            handler: next,
        },
        MethodSpec {
            name: "getName",
            proto: "()Ljava/lang/String;",
            handler: get_name,
        },
        // cite: libcore XmlPullParser.java#require
        MethodSpec {
            name: "require",
            proto: "(ILjava/lang/String;Ljava/lang/String;)V",
            handler: require,
        },
        MethodSpec {
            name: "getDepth",
            proto: "()I",
            handler: get_depth,
        },
        MethodSpec {
            name: "getAttributeValue",
            proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            handler: get_attribute_value,
        },
    ],
}];

// a namespace to check is left unsupported: the parser keeps none
fn require(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [_, DexValue::Int(expected), DexValue::Null | DexValue::Int(0), name] =
        invocation.arguments.as_slice()
    else {
        return Ok(None);
    };
    let mut receiver = invocation.clone();
    receiver.arguments.truncate(1);
    let Some(event) = call.vm().xml_pull_parser_event_type(&receiver) else {
        return Ok(None);
    };
    let name_matches = match name {
        DexValue::String(name) => {
            call.vm()
                .xml_pull_parser_name(&receiver)
                .and_then(|actual| call.vm().string_text(&actual))
                .as_deref()
                == Some(name)
        }
        _ => true,
    };
    if event == *expected && name_matches {
        return Ok(Some(DexExecutionResult::Void));
    }
    Ok(Some(DexExecutionResult::Throw(
        call.alloc_object("Lorg/xmlpull/v1/XmlPullParserException;"),
    )))
}

fn set_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_set_input(invocation)
        .map(|()| DexExecutionResult::Void))
}

pub(crate) fn get_event_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_event_type(invocation)
        .map(DexExecutionResult::Int))
}

pub(crate) fn next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_next(invocation)
        .map(DexExecutionResult::Int))
}

pub(crate) fn get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_name(invocation)
        .map(DexExecutionResult::Value))
}

pub(crate) fn get_depth(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_depth(invocation)
        .map(DexExecutionResult::Int))
}

pub(crate) fn get_attribute_value(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_attribute_value(invocation)
        .map(DexExecutionResult::Value))
}
