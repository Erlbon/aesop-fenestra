use super::super::*;
use super::helpers::*;

const HANDLER: &str = "Lorg/xml/sax/ContentHandler;";
const XML: &str = "Landroid/util/Xml;";
const INPUT_SOURCE: &str = "Lorg/xml/sax/InputSource;";
const READER: &str = "Ljava/io/Reader;";
const PARSER: &str = "Lorg/xmlpull/v1/XmlPullParser;";
const FEED: &str = "<?xml version='1.0'?><!-- c --><a:feed xmlns:a='urn:a'>\
    <item id='1' a:lang='nb'>K&amp;K <![CDATA[<b>]]></item><item id='2'/></a:feed>";

fn text_of(value: DexValue) -> String {
    match value {
        DexValue::String(text) => text.to_string(),
        other => panic!("expected a text, got {other}"),
    }
}

fn reader(program: &DexProgram, source: &str) -> DexValue {
    let source = [string_value(source)];
    construct(program, "Ljava/io/StringReader;", &[STRING], &source)
}

// cite: libcore ExpatReader.java#parse
// cite: frameworks-base Xml.java#parse
#[test]
fn a_sax_handler_hears_elements_names_and_text() {
    let dex = crate::dex::parse_dex_file(
        "sax_events.dex",
        include_bytes!("fixtures/sax_events.dex").to_vec(),
    );
    let program = DexProgram::new(vec![dex.unwrap()]);
    let parse = |source: &str| {
        let handler = construct(&program, "LSaxEvents;", &[], &[]);
        let method = test_method(XML, "parse", "V", &[STRING, HANDLER]);
        let arguments = test_invocation(vec![string_value(source), handler.clone()]);
        let result = program.invoke_method(&method, Some(&arguments));
        (result, handler)
    };
    let (result, handler) = parse(FEED);
    assert_eq!(result, Some(DexExecutionResult::Void));
    assert_eq!(
        text_of(call(&program, &handler, "toString", &[], STRING, &[])),
        "a=urn:a <urn:a|feed|a:feed>null<|item|item id=1 a:lang=nb>1K&K <b></item>\
         <|item|item id=2>2</item></a:feed>"
    );
    assert_eq!(
        thrown_class(parse("<a><stop/></a>").0),
        "Lorg/xml/sax/SAXException;"
    );
    assert_eq!(
        thrown_class(parse("<a>").0),
        "Lorg/apache/harmony/xml/ExpatParser$ParseException;"
    );
}

// cite: frameworks-base Xml.java#newPullParser, newSerializer
#[test]
fn the_pull_parser_reads_text_and_the_serializer_writes_it() {
    let program = DexProgram::new(Vec::new());
    let parser = call_static(&program, XML, "newPullParser", &[], PARSER, &[]);
    let input = [reader(&program, FEED)];
    call(&program, &parser, "setInput", &[READER], "V", &input);
    let mut items = Vec::new();
    while call(&program, &parser, "next", &[], "I", &[]) != DexValue::Int(1) {
        let is_start = call(&program, &parser, "getEventType", &[], "I", &[]) == DexValue::Int(2);
        let name = call(&program, &parser, "getName", &[], STRING, &[]);
        if is_start && name == string_value("item") {
            let id = [DexValue::Null, string_value("id")];
            let types = [STRING, STRING];
            let id = call(&program, &parser, "getAttributeValue", &types, STRING, &id);
            let text = call(&program, &parser, "nextText", &[], STRING, &[]);
            items.push([text_of(id), text_of(text)]);
        }
    }
    assert_eq!(items, [["1", "K&K <b>"], ["2", ""]]);

    const SERIALIZER: &str = "Lorg/xmlpull/v1/XmlSerializer;";
    let serializer = call_static(&program, XML, "newSerializer", &[], SERIALIZER, &[]);
    let writer = construct(&program, "Ljava/io/StringWriter;", &[], &[]);
    let output = std::slice::from_ref(&writer);
    call(
        &program,
        &serializer,
        "setOutput",
        &["Ljava/io/Writer;"],
        "V",
        output,
    );
    let tag = [DexValue::Null, string_value("item")];
    let attribute = [DexValue::Null, string_value("id"), string_value("<1>")];
    let text = [string_value("K&K")];
    call(
        &program,
        &serializer,
        "startTag",
        &[STRING; 2],
        SERIALIZER,
        &tag,
    );
    call(
        &program,
        &serializer,
        "attribute",
        &[STRING; 3],
        SERIALIZER,
        &attribute,
    );
    call(&program, &serializer, "text", &[STRING], SERIALIZER, &text);
    call(
        &program,
        &serializer,
        "endTag",
        &[STRING; 2],
        SERIALIZER,
        &tag,
    );
    call(&program, &serializer, "endDocument", &[], "V", &[]);
    assert_eq!(
        text_of(call(&program, &writer, "toString", &[], STRING, &[])),
        "<item id=\"&lt;1&gt;\">K&amp;K</item>"
    );
}

// cite: libcore DocumentBuilderImpl.java#parse
// cite: libcore XMLUtils.java#load
#[test]
fn a_document_is_built_from_xml() {
    const FACTORY: &str = "Ljavax/xml/parsers/DocumentBuilderFactory;";
    const BUILDER: &str = "Ljavax/xml/parsers/DocumentBuilder;";
    const DOCUMENT: &str = "Lorg/w3c/dom/Document;";
    const NODES: &str = "Lorg/w3c/dom/NodeList;";
    let program = DexProgram::new(Vec::new());
    let factory = call_static(&program, FACTORY, "newInstance", &[], FACTORY, &[]);
    let builder = call(&program, &factory, "newDocumentBuilder", &[], BUILDER, &[]);
    let source = [reader(&program, FEED)];
    let source = [construct(&program, INPUT_SOURCE, &[READER], &source)];
    let document = call(
        &program,
        &builder,
        "parse",
        &[INPUT_SOURCE],
        DOCUMENT,
        &source,
    );
    let name = [string_value("item")];
    let items = call(
        &program,
        &document,
        "getElementsByTagName",
        &[STRING],
        NODES,
        &name,
    );
    assert_eq!(
        call(&program, &items, "getLength", &[], "I", &[]),
        DexValue::Int(2)
    );
    let first = [DexValue::Int(0)];
    let item = call(
        &program,
        &items,
        "item",
        &["I"],
        "Lorg/w3c/dom/Node;",
        &first,
    );
    assert_eq!(
        text_of(call(&program, &item, "getTextContent", &[], STRING, &[])),
        "K&K <b>"
    );

    let properties = construct(&program, "Ljava/util/Properties;", &[], &[]);
    let source = "<!DOCTYPE properties SYSTEM 'http://java.sun.com/dtd/properties.dtd'>\
        <properties><entry key='name'>K&amp;K</entry></properties>";
    let source = [string_value(source)];
    let bytes = [call(&program, &source[0], "getBytes", &[], "[B", &[])];
    let stream = [construct(
        &program,
        "Ljava/io/ByteArrayInputStream;",
        &["[B"],
        &bytes,
    )];
    let types = ["Ljava/io/InputStream;"];
    call(&program, &properties, "loadFromXML", &types, "V", &stream);
    let name = [string_value("name")];
    assert_eq!(
        call(
            &program,
            &properties,
            "getProperty",
            &[STRING],
            STRING,
            &name
        ),
        string_value("K&K")
    );
}
