use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

const STRING: &str = "Ljava/lang/String;";
const READER: &str = "Ljava/io/Reader;";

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
                handler: parse_stream,
            },
            MethodSpec {
                name: "parse",
                proto: "(Ljava/io/Reader;Lorg/xml/sax/ContentHandler;)V",
                handler: parse_reader,
            },
            MethodSpec {
                name: "parse",
                proto: "(Ljava/lang/String;Lorg/xml/sax/ContentHandler;)V",
                handler: parse_text,
            },
            // cite: frameworks-base Xml.java#newSerializer
            MethodSpec {
                name: "newSerializer",
                proto: "()Lorg/xmlpull/v1/XmlSerializer;",
                handler: new_serializer,
            },
        ],
    },
    // cite: frameworks-base Xml.java#Encoding
    FrameworkClassSpec {
        descriptor: "Landroid/util/Xml$Encoding;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &["US_ASCII", "UTF_8", "UTF_16", "ISO_8859_1"],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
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
    let (vm, depth) = (call.vm(), call.depth());
    let parser = vm.new_java_object("Lcom/android/org/kxml2/io/KXmlParser;", &[], &[], depth)?;
    for feature in ["process-docdecl", "process-namespaces"] {
        let feature = format!("http://xmlpull.org/v1/doc/features.html#{feature}");
        let arguments = [DexValue::String(feature.into()), DexValue::Int(1)];
        vm.call_java_method(
            &parser,
            "setFeature",
            &[STRING, "Z"],
            "V",
            &arguments,
            depth,
        )?;
    }
    Ok(Some(DexExecutionResult::Value(parser)))
}

fn new_serializer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let serializer = "Lcom/android/org/kxml2/io/KXmlSerializer;";
    call.vm()
        .new_java_object(serializer, &[], &[], call.depth())
        .map(|serializer| Some(DexExecutionResult::Value(serializer)))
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

fn parse_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([stream, encoding, handler]) = call.args() else {
        return Ok(None);
    };
    let Some(encoding) = call.vm().enum_name_value(encoding) else {
        return Ok(None);
    };
    let encoding = match encoding.as_str() {
        "US_ASCII" => "US-ASCII",
        "UTF_16" => "UTF-16",
        "ISO_8859_1" => "ISO-8859-1",
        _ => "UTF-8",
    };
    parse(
        call,
        "Ljava/io/InputStream;",
        stream,
        Some(encoding),
        handler,
    )
}

fn parse_reader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([reader, handler]) = call.args() else {
        return Ok(None);
    };
    parse(call, READER, reader, None, handler)
}

fn parse_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([text, handler]) = call.args() else {
        return Ok(None);
    };
    let text = std::slice::from_ref(text);
    let reader =
        call.vm()
            .new_java_object("Ljava/io/StringReader;", &[STRING], text, call.depth())?;
    parse(call, READER, &reader, None, handler)
}

fn parse(
    call: &FrameworkCall<'_>,
    kind: &str,
    input: &DexValue,
    encoding: Option<&str>,
    handler: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    const SOURCE: &str = "Lorg/xml/sax/InputSource;";
    const HANDLER: &str = "Lorg/xml/sax/ContentHandler;";
    let (vm, depth) = (call.vm(), call.depth());
    let source = vm.new_java_object(SOURCE, &[kind], std::slice::from_ref(input), depth)?;
    if let Some(encoding) = encoding {
        let encoding = [DexValue::String(encoding.into())];
        vm.call_java_method(&source, "setEncoding", &[STRING], "V", &encoding, depth)?;
    }
    let reader = vm.new_java_object("Lorg/apache/harmony/xml/ExpatReader;", &[], &[], depth)?;
    let handler = std::slice::from_ref(handler);
    vm.call_java_method(
        &reader,
        "setContentHandler",
        &[HANDLER],
        "V",
        handler,
        depth,
    )?;
    export!(vm.try_java_method(&reader, "parse", &[SOURCE], "V", &[source], depth));
    Ok(Some(DexExecutionResult::Void))
}
