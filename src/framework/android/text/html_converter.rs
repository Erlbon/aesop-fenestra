use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::HtmlConverterState;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

use super::html::decode_html_entities;

const FROM_HTML_SEPARATOR_LINE_BREAK_PARAGRAPH: i32 = 0x1;
const FROM_HTML_SEPARATOR_LINE_BREAK_HEADING: i32 = 0x2;
const FROM_HTML_SEPARATOR_LINE_BREAK_LIST_ITEM: i32 = 0x4;
const FROM_HTML_SEPARATOR_LINE_BREAK_LIST: i32 = 0x8;
const FROM_HTML_SEPARATOR_LINE_BREAK_DIV: i32 = 0x10;
const FROM_HTML_SEPARATOR_LINE_BREAK_BLOCKQUOTE: i32 = 0x20;

const INLINE_TAGS: &[&str] = &[
    "span", "strong", "b", "em", "cite", "dfn", "i", "big", "small", "font", "tt", "a", "u", "del",
    "s", "strike", "sup", "sub",
];
const VOID_TAGS: &[&str] = &[
    "br", "img", "hr", "input", "meta", "link", "area", "base", "col", "embed", "source", "track",
    "wbr",
];

// cite: libcore XMLReader.java#getContentHandler, setContentHandler
// cite: frameworks-base HtmlToSpannedConverter.java#HtmlToSpannedConverter
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Lorg/ccil/cowan/tagsoup/Parser;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Lorg/xml/sax/XMLReader;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getContentHandler",
                proto: "()Lorg/xml/sax/ContentHandler;",
                handler: reader_get_content_handler,
            },
            MethodSpec {
                name: "setContentHandler",
                proto: "(Lorg/xml/sax/ContentHandler;)V",
                handler: reader_set_content_handler,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/text/HtmlToSpannedConverter;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Lorg/xml/sax/ContentHandler;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "startDocument",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "endDocument",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "startElement",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Lorg/xml/sax/Attributes;)V",
                handler: converter_start_element,
            },
            MethodSpec {
                name: "endElement",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                handler: converter_end_element,
            },
            MethodSpec {
                name: "characters",
                proto: "([CII)V",
                handler: converter_characters,
            },
            MethodSpec {
                name: "ignorableWhitespace",
                proto: "([CII)V",
                handler: noop_void,
            },
        ],
    },
];

fn noop_void(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn reader_content_handler_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Lorg/ccil/cowan/tagsoup/Parser;".to_owned(),
        type_descriptor: "Lorg/xml/sax/ContentHandler;".to_owned(),
        name: "contentHandler".to_owned(),
    }
}

fn reader_get_content_handler(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.read_field(receiver, &reader_content_handler_field())
            .unwrap_or(DexValue::Null),
    )))
}

fn reader_set_content_handler(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, handler]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &reader_content_handler_field(), handler.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

fn string_argument(value: &DexValue) -> Option<&str> {
    match value {
        DexValue::String(text) => Some(text.as_ref()),
        _ => None,
    }
}

// cite: frameworks-base Html.java#HtmlToSpannedConverter, startElement
fn converter_start_element(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([converter, _, local_name, _, _]) = call.args() else {
        return Ok(None);
    };
    let Some(tag) = string_argument(local_name) else {
        return Ok(None);
    };
    handle_start_tag(call, converter, tag)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Html.java#HtmlToSpannedConverter, endElement
fn converter_end_element(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([converter, _, local_name, _]) = call.args() else {
        return Ok(None);
    };
    let Some(tag) = string_argument(local_name) else {
        return Ok(None);
    };
    handle_end_tag(call, converter, tag)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Html.java#characters
fn converter_characters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([converter, chars, DexValue::Int(start), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let Some(units) = call.vm().array_to_vec(chars) else {
        return Ok(None);
    };
    let (Ok(start), Ok(length)) = (usize::try_from(*start), usize::try_from(*length)) else {
        return Ok(None);
    };
    let Some(slice) = units.get(start..start + length) else {
        return Ok(None);
    };
    let text: Vec<u16> = slice
        .iter()
        .map(|unit| match unit {
            DexValue::Int(value) => *value as u16,
            _ => 0,
        })
        .collect();
    handle_characters(call, converter, &String::from_utf16_lossy(&text));
    Ok(Some(DexExecutionResult::Void))
}

fn converter_state(call: &FrameworkCall<'_>, converter: &DexValue) -> Option<HtmlConverterState> {
    let key = call.value_identity_key(converter);
    call.text().html_converters.get(&key).cloned()
}

fn builder_text(call: &FrameworkCall<'_>, builder: &DexValue) -> String {
    let key = call.value_identity_key(builder);
    call.text()
        .string_values
        .get(&key)
        .cloned()
        .unwrap_or_default()
}

fn append_text(call: &FrameworkCall<'_>, builder: &DexValue, suffix: &str) {
    let key = call.value_identity_key(builder);
    call.text_mut()
        .string_values
        .entry(key)
        .or_default()
        .push_str(suffix);
}

// cite: frameworks-base Html.java#appendNewlines
fn append_newlines(call: &FrameworkCall<'_>, builder: &DexValue, min_newlines: usize) {
    let text = builder_text(call, builder);
    if text.is_empty() {
        return;
    }
    let existing = text.chars().rev().take_while(|ch| *ch == '\n').count();
    append_text(
        call,
        builder,
        &"\n".repeat(min_newlines.saturating_sub(existing)),
    );
}

// cite: frameworks-base Html.java#getMargin
fn margin(flags: i32, flag: i32) -> usize {
    if flags & flag != 0 {
        1
    } else {
        2
    }
}

fn is_heading(tag: &str) -> bool {
    let bytes = tag.as_bytes();
    bytes.len() == 2 && bytes[0].eq_ignore_ascii_case(&b'h') && (b'1'..=b'6').contains(&bytes[1])
}

// cite: frameworks-base Html.java#startBlockElement
fn start_block(
    call: &FrameworkCall<'_>,
    converter: &DexValue,
    state: &HtmlConverterState,
    flag: i32,
) {
    let margin = margin(state.flags, flag);
    append_newlines(call, &state.builder, margin);
    let key = call.value_identity_key(converter);
    if let Some(live) = call.text_mut().html_converters.get_mut(&key) {
        live.newline_margins.push(margin);
    }
}

// cite: frameworks-base Html.java#endBlockElement
fn end_block(call: &FrameworkCall<'_>, converter: &DexValue, state: &HtmlConverterState) {
    let key = call.value_identity_key(converter);
    let pending = call
        .text_mut()
        .html_converters
        .get_mut(&key)
        .and_then(|live| live.newline_margins.pop());
    if let Some(margin) = pending {
        append_newlines(call, &state.builder, margin);
    }
}

fn call_tag_handler(
    call: &FrameworkCall<'_>,
    state: &HtmlConverterState,
    opening: bool,
    tag: &str,
) -> Result<()> {
    if is_null(&state.tag_handler) {
        return Ok(());
    }
    call.vm().dispatch_optional_object_void_method(
        &state.tag_handler,
        "handleTag",
        DexProto {
            shorty: "VZLLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Z".to_owned(),
                "Ljava/lang/String;".to_owned(),
                "Landroid/text/Editable;".to_owned(),
                "Lorg/xml/sax/XMLReader;".to_owned(),
            ],
        },
        vec![
            DexValue::Int(i32::from(opening)),
            DexValue::String(std::rc::Rc::from(tag)),
            state.builder.clone(),
            state.reader.clone(),
        ],
        call.depth(),
    )
}

// cite: frameworks-base Html.java#handleStartTag
fn handle_start_tag(call: &FrameworkCall<'_>, converter: &DexValue, tag: &str) -> Result<()> {
    let Some(state) = converter_state(call, converter) else {
        return Ok(());
    };
    let lower = tag.to_ascii_lowercase();
    match lower.as_str() {
        "br" => {}
        "p" => start_block(
            call,
            converter,
            &state,
            FROM_HTML_SEPARATOR_LINE_BREAK_PARAGRAPH,
        ),
        "ul" => start_block(call, converter, &state, FROM_HTML_SEPARATOR_LINE_BREAK_LIST),
        "li" => start_block(
            call,
            converter,
            &state,
            FROM_HTML_SEPARATOR_LINE_BREAK_LIST_ITEM,
        ),
        "div" => start_block(call, converter, &state, FROM_HTML_SEPARATOR_LINE_BREAK_DIV),
        "blockquote" => start_block(
            call,
            converter,
            &state,
            FROM_HTML_SEPARATOR_LINE_BREAK_BLOCKQUOTE,
        ),
        "img" => append_text(call, &state.builder, "\u{fffc}"),
        _ if INLINE_TAGS.contains(&lower.as_str()) => {}
        _ if is_heading(&lower) => start_block(
            call,
            converter,
            &state,
            FROM_HTML_SEPARATOR_LINE_BREAK_HEADING,
        ),
        _ => call_tag_handler(call, &state, true, tag)?,
    }
    Ok(())
}

// cite: frameworks-base Html.java#handleEndTag
fn handle_end_tag(call: &FrameworkCall<'_>, converter: &DexValue, tag: &str) -> Result<()> {
    let Some(state) = converter_state(call, converter) else {
        return Ok(());
    };
    let lower = tag.to_ascii_lowercase();
    match lower.as_str() {
        "br" => append_text(call, &state.builder, "\n"),
        "p" | "ul" | "li" | "div" | "blockquote" => end_block(call, converter, &state),
        "img" => {}
        _ if INLINE_TAGS.contains(&lower.as_str()) => {}
        _ if is_heading(&lower) => end_block(call, converter, &state),
        _ => call_tag_handler(call, &state, false, tag)?,
    }
    Ok(())
}

// cite: frameworks-base Html.java#characters
fn handle_characters(call: &FrameworkCall<'_>, converter: &DexValue, text: &str) {
    let Some(state) = converter_state(call, converter) else {
        return;
    };
    let existing = builder_text(call, &state.builder);
    let mut collapsed = String::new();
    for ch in text.chars() {
        if ch == ' ' || ch == '\n' {
            let predecessor = collapsed
                .chars()
                .last()
                .or_else(|| existing.chars().last())
                .unwrap_or('\n');
            if predecessor != ' ' && predecessor != '\n' {
                collapsed.push(' ');
            }
        } else {
            collapsed.push(ch);
        }
    }
    append_text(call, &state.builder, &collapsed);
}

enum HtmlEvent {
    Start(String, Vec<(String, String)>),
    End(String),
    Text(String),
}

fn event_tag_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let known = matches!(
        lower.as_str(),
        "html" | "body" | "p" | "ul" | "li" | "div" | "blockquote" | "img"
    ) || VOID_TAGS.contains(&lower.as_str())
        || INLINE_TAGS.contains(&lower.as_str())
        || is_heading(&lower);
    if known {
        lower
    } else {
        name.to_owned()
    }
}

// cite: frameworks-base Html.java#fromHtml
fn html_events(html: &str) -> Vec<HtmlEvent> {
    let chars: Vec<char> = html.chars().collect();
    let mut events = vec![
        HtmlEvent::Start("html".to_owned(), Vec::new()),
        HtmlEvent::Start("body".to_owned(), Vec::new()),
    ];
    let mut text = String::new();
    let mut position = 0;
    let flush_text = |text: &mut String, events: &mut Vec<HtmlEvent>| {
        if !text.is_empty() {
            events.push(HtmlEvent::Text(decode_html_entities(text)));
            text.clear();
        }
    };

    while position < chars.len() {
        let ch = chars[position];
        let next = chars.get(position + 1).copied().unwrap_or(' ');
        if ch != '<' || !(next.is_ascii_alphabetic() || next == '/' || next == '!') {
            text.push(ch);
            position += 1;
            continue;
        }
        flush_text(&mut text, &mut events);
        if chars[position..].starts_with(&['<', '!', '-', '-']) {
            let rest: String = chars[position + 4..].iter().collect();
            position = rest.find("-->").map_or(chars.len(), |index| {
                position + 4 + rest[..index].chars().count() + 3
            });
            continue;
        }
        let close = chars[position..]
            .iter()
            .position(|c| *c == '>')
            .map_or(chars.len(), |index| position + index);
        let inner: String = chars[position + 1..close.min(chars.len())].iter().collect();
        position = close + 1;
        if let Some(name) = inner.strip_prefix('/') {
            events.push(HtmlEvent::End(event_tag_name(name.trim())));
            continue;
        }
        if inner.starts_with('!') {
            continue;
        }
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_end = inner
            .find(|c: char| c.is_whitespace())
            .unwrap_or(inner.len());
        let name = event_tag_name(&inner[..name_end]);
        let attributes = parse_attributes(&inner[name_end..]);
        let is_void = VOID_TAGS.contains(&name.as_str());
        events.push(HtmlEvent::Start(name.clone(), attributes));
        if self_closing || is_void {
            events.push(HtmlEvent::End(name));
        }
    }
    flush_text(&mut text, &mut events);
    events.push(HtmlEvent::End("body".to_owned()));
    events.push(HtmlEvent::End("html".to_owned()));
    events
}

fn parse_attributes(source: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let mut rest = source.trim_start();
    while !rest.is_empty() {
        let name_end = rest
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_owned();
        rest = rest[name_end..].trim_start();
        let mut value = String::new();
        if let Some(after_equals) = rest.strip_prefix('=') {
            let after_equals = after_equals.trim_start();
            let (raw, remaining) = match after_equals.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let body = &after_equals[1..];
                    let end = body.find(quote).unwrap_or(body.len());
                    (&body[..end], body.get(end + 1..).unwrap_or(""))
                }
                _ => {
                    let end = after_equals
                        .find(|c: char| c.is_whitespace())
                        .unwrap_or(after_equals.len());
                    (&after_equals[..end], &after_equals[end..])
                }
            };
            value = decode_html_entities(raw);
            rest = remaining.trim_start();
        }
        if !name.is_empty() {
            attributes.push((name, value));
        }
    }
    attributes
}

fn string_value(text: &str) -> DexValue {
    DexValue::String(std::rc::Rc::from(text))
}

fn char_array_proto() -> DexProto {
    DexProto {
        shorty: "VLII".to_owned(),
        return_type: "V".to_owned(),
        parameters: vec!["[C".to_owned(), "I".to_owned(), "I".to_owned()],
    }
}

// cite: libcore AttributesImpl.java#AttributesImpl, addAttribute
fn sax_attributes(call: &FrameworkCall<'_>, attributes: &[(String, String)]) -> Result<DexValue> {
    const STRING: &str = "Ljava/lang/String;";
    let (vm, depth) = (call.vm(), call.depth());
    let object = vm.new_java_object("Lorg/xml/sax/helpers/AttributesImpl;", &[], &[], depth)?;
    for (name, value) in attributes {
        let [uri, name, kind, value] = ["", name, "CDATA", value].map(string_value);
        let arguments = [uri, name.clone(), name, kind, value];
        vm.call_java_method(
            &object,
            "addAttribute",
            &[STRING; 5],
            "V",
            &arguments,
            depth,
        )?;
    }
    Ok(object)
}

fn dispatch_event(
    call: &FrameworkCall<'_>,
    converter: &DexValue,
    handler: &DexValue,
    event: &HtmlEvent,
) -> Result<()> {
    let direct = call.value_identity_key(handler) == call.value_identity_key(converter);
    let string = || "Ljava/lang/String;".to_owned();
    match event {
        HtmlEvent::Start(name, attributes) => {
            if direct {
                return handle_start_tag(call, converter, name);
            }
            let attributes_object = sax_attributes(call, attributes)?;
            call.vm().dispatch_optional_object_void_method(
                handler,
                "startElement",
                DexProto {
                    shorty: "VLLLL".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec![
                        string(),
                        string(),
                        string(),
                        "Lorg/xml/sax/Attributes;".to_owned(),
                    ],
                },
                vec![
                    string_value(""),
                    string_value(name),
                    string_value(name),
                    attributes_object,
                ],
                call.depth(),
            )
        }
        HtmlEvent::End(name) => {
            if direct {
                return handle_end_tag(call, converter, name);
            }
            call.vm().dispatch_optional_object_void_method(
                handler,
                "endElement",
                DexProto {
                    shorty: "VLLL".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec![string(), string(), string()],
                },
                vec![string_value(""), string_value(name), string_value(name)],
                call.depth(),
            )
        }
        HtmlEvent::Text(text) => {
            if direct {
                handle_characters(call, converter, text);
                return Ok(());
            }
            let units: Vec<DexValue> = text
                .encode_utf16()
                .map(|unit| DexValue::Int(i32::from(unit)))
                .collect();
            let length = i32::try_from(units.len()).unwrap_or(i32::MAX);
            let array = call.vm().allocate_filled_array("[C".to_owned(), units);
            call.vm().dispatch_optional_object_void_method(
                handler,
                "characters",
                char_array_proto(),
                vec![array, DexValue::Int(0), DexValue::Int(length)],
                call.depth(),
            )
        }
    }
}

// cite: frameworks-base Html.java#fromHtml, convert
pub(super) fn from_html_with_handlers(
    call: &FrameworkCall<'_>,
    html: &str,
    flags: i32,
    tag_handler: &DexValue,
) -> Result<DexValue> {
    let builder = call.alloc_object("Landroid/text/SpannableStringBuilder;");
    let builder_key = call.value_identity_key(&builder);
    call.text_mut()
        .string_values
        .insert(builder_key, String::new());
    let converter = call.alloc_object("Landroid/text/HtmlToSpannedConverter;");
    let reader = call.alloc_object("Lorg/ccil/cowan/tagsoup/Parser;");
    call.write_field(&reader, &reader_content_handler_field(), converter.clone());
    call.text_mut().html_converters.insert(
        call.value_identity_key(&converter),
        HtmlConverterState {
            builder: builder.clone(),
            tag_handler: tag_handler.clone(),
            reader: reader.clone(),
            flags,
            newline_margins: Vec::new(),
        },
    );

    for event in &html_events(html) {
        let handler = call
            .read_field(&reader, &reader_content_handler_field())
            .unwrap_or_else(|| converter.clone());
        dispatch_event(call, &converter, &handler, event)?;
    }
    Ok(builder)
}
