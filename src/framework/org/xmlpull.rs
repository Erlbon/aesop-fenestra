use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::java::io::streams::read_to_end;
use crate::framework::java_calls::export;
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

fn set_input(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(parser), Some(stream)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let bytes = export!(read_to_end(call, stream));
    Ok(call
        .vm()
        .xml_pull_parser_set_input(parser, &bytes)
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
