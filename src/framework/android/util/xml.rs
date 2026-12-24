use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::streams::read_to_end;
use crate::framework::java_calls::export;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_INTERFACE, ACC_PUBLIC};

// cite: frameworks-base AttributeSet.java#AttributeSet
// cite: frameworks-base Xml.java#Xml
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/util/AttributeSet;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AttributeSet.java#getClassAttribute, getAttributeCount, getAttributeNameResource, getAttributeBooleanValue
            // cite: frameworks-base XmlBlock.java#getClassAttribute, getAttributeCount, getAttributeNameResource, getAttributeBooleanValue
            MethodSpec {
                name: "getClassAttribute",
                proto: "()Ljava/lang/String;",
                handler: attribute_set_get_class_attribute,
            },
            MethodSpec {
                name: "getAttributeCount",
                proto: "()I",
                handler: attribute_set_get_attribute_count,
            },
            MethodSpec {
                name: "getAttributeNameResource",
                proto: "(I)I",
                handler: attribute_set_get_attribute_name_resource,
            },
            MethodSpec {
                name: "getAttributeBooleanValue",
                proto: "(IZ)Z",
                handler: attribute_set_get_attribute_boolean_value,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/util/Xml;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Xml.java#newPullParser
            MethodSpec {
                name: "newPullParser",
                proto: "()Lorg/xmlpull/v1/XmlPullParser;",
                handler: new_pull_parser,
            },
            // cite: frameworks-base Xml.java#asAttributeSet
            MethodSpec {
                name: "asAttributeSet",
                proto: "(Lorg/xmlpull/v1/XmlPullParser;)Landroid/util/AttributeSet;",
                handler: as_attribute_set,
            },
            // cite: frameworks-base Xml.java#parse
            MethodSpec {
                name: "parse",
                proto: "(Ljava/io/InputStream;Landroid/util/Xml$Encoding;Lorg/xml/sax/ContentHandler;)V",
                handler: parse,
            },
        ],
    },
];

fn attribute_set_get_class_attribute(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_attribute_set_class_attribute(invocation)
        .map(DexExecutionResult::Value))
}

fn attribute_set_get_attribute_count(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_attribute_set_count(invocation)
        .map(DexExecutionResult::Int))
}

fn attribute_set_get_attribute_name_resource(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_attribute_set_name_resource(invocation)
        .map(DexExecutionResult::Int))
}

fn attribute_set_get_attribute_boolean_value(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_attribute_set_boolean_value(invocation)
        .map(DexExecutionResult::Int))
}

fn new_pull_parser(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().xml_new_pull_parser(),
    )))
}

fn as_attribute_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    match &args[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {
            Ok(Some(DexExecutionResult::Value(args[0].clone())))
        }
        _ => Ok(None),
    }
}

fn parse(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(stream), Some(handler)) = (call.arg(0), call.arg(2)) else {
        return Ok(None);
    };
    let bytes = export!(read_to_end(call, stream));
    call.vm().sax_parse(&bytes, handler, call.depth())?;
    Ok(Some(DexExecutionResult::Void))
}
