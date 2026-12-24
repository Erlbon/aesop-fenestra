use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::streams::byte_array_input_stream;
use crate::framework::java_calls::{export, guest, GuestFlow};
use crate::framework::state::{SaxAttribute, SaxParser};
use crate::framework::{methods, FrameworkCall, HandlerResult, MethodSpec};

const STRING: &str = "Ljava/lang/String;";
const TOKENIZER: &str = "Lcom/android/org/kxml2/io/KXmlParser;";
const PROCESS_NAMESPACES: &str = "http://xmlpull.org/v1/doc/features.html#process-namespaces";

pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    // cite: libcore ExpatParser.java#initialize, appendString, appendChars, appendBytes, release, staticInitialize, line, column, cloneAttributes
    (
        "Lorg/apache/harmony/xml/ExpatParser;",
        methods![
            "staticInitialize" "(Ljava/lang/String;)V" => |_| Ok(Some(DexExecutionResult::Void)),
            "initialize" "(Ljava/lang/String;Z)J" => initialize,
            "appendString" "(JLjava/lang/String;Z)V" => append_string,
            "appendChars" "(J[CII)V" => append_chars,
            "appendBytes" "(J[BII)V" => append_bytes,
            "release" "(J)V" => release,
            "releaseParser" "(J)V" => release,
            "line" "(J)I" => |call| Ok(parser(call, |parser| parser.line).map(DexExecutionResult::Int)),
            "column" "(J)I" => |call| Ok(parser(call, |parser| parser.column).map(DexExecutionResult::Int)),
            "cloneAttributes" "(JI)J" => clone_attributes,
        ],
    ),
    // cite: libcore ExpatAttributes.java#getURI, getLocalName, getQName, getValueByIndex, getIndex, getIndexForQName, getValue, getValueForQName, freeAttributes
    (
        "Lorg/apache/harmony/xml/ExpatAttributes;",
        methods![
            "getURI" "(JJI)Ljava/lang/String;" => |call| by_index(call, 2, 4, |attribute| &attribute.uri),
            "getLocalName" "(JJI)Ljava/lang/String;" => |call| by_index(call, 2, 4, |attribute| &attribute.local_name),
            "getQName" "(JJI)Ljava/lang/String;" => |call| by_index(call, 2, 4, |attribute| &attribute.qualified_name),
            "getValueByIndex" "(JI)Ljava/lang/String;" => |call| by_index(call, 0, 2, |attribute| &attribute.value),
            "getIndex" "(JLjava/lang/String;Ljava/lang/String;)I" => |call| index_of(call, by_uri_and_name),
            "getIndexForQName" "(JLjava/lang/String;)I" => |call| index_of(call, by_qualified_name),
            "getValue" "(JLjava/lang/String;Ljava/lang/String;)Ljava/lang/String;" => |call| value_of(call, by_uri_and_name),
            "getValueForQName" "(JLjava/lang/String;)Ljava/lang/String;" => |call| value_of(call, by_qualified_name),
            "freeAttributes" "(J)V" => free_attributes,
        ],
    ),
];

fn pointer(call: &FrameworkCall<'_>, index: usize) -> Option<i64> {
    match call.arg(index)? {
        DexValue::Long(pointer) => Some(*pointer),
        _ => None,
    }
}

fn text(value: &str) -> DexValue {
    DexValue::String(value.into())
}

fn initialize(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, encoding, DexValue::Int(namespaces)]) = call.args() else {
        return Ok(None);
    };
    let id = call.vm().alloc_object_id() as i64;
    let parser = SaxParser {
        encoding: encoding.clone(),
        namespaces: *namespaces != 0,
        bytes: Vec::new(),
        chars: Vec::new(),
        line: 0,
        column: 0,
    };
    call.io_net_mut().sax_parsers.insert(id, parser);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(id))))
}

fn release(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(DexValue::Long(id)) = call.args().and_then(|arguments| arguments.last()) else {
        return Ok(None);
    };
    call.io_net_mut().sax_parsers.remove(id);
    Ok(Some(DexExecutionResult::Void))
}

fn parser<T>(call: &FrameworkCall<'_>, read: impl Fn(&SaxParser) -> T) -> Option<T> {
    let id = pointer(call, 0)?;
    call.io_net().sax_parsers.get(&id).map(read)
}

fn append_bytes(call: &mut FrameworkCall<'_>) -> HandlerResult {
    append_array(call, |parser, value| parser.bytes.push(value as u8))
}

fn append_chars(call: &mut FrameworkCall<'_>) -> HandlerResult {
    append_array(call, |parser, value| parser.chars.push(value as u16))
}

fn append_array(
    call: &mut FrameworkCall<'_>,
    append: impl Fn(&mut SaxParser, i32),
) -> HandlerResult {
    let Some([_, DexValue::Long(id), _, array, DexValue::Int(start), DexValue::Int(length)]) =
        call.args()
    else {
        return Ok(None);
    };
    let mut state = call.io_net_mut();
    let Some(parser) = state.sax_parsers.get_mut(id) else {
        return Ok(None);
    };
    for index in *start..start + length {
        match call.vm().array_get(array, index as usize) {
            Some(DexValue::Int(value)) => append(parser, value),
            _ => return Ok(None),
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn append_string(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([sax, DexValue::Long(id), _, DexValue::String(source), DexValue::Int(is_final)]) =
        call.args()
    else {
        return Ok(None);
    };
    if let Some(parser) = call.io_net_mut().sax_parsers.get_mut(id) {
        parser.chars.extend(source.encode_utf16());
    }
    if *is_final != 0 {
        export!(parse(call, sax, *id));
    }
    Ok(Some(DexExecutionResult::Void))
}

struct Tokens<'a, 'b> {
    call: &'a FrameworkCall<'b>,
    tokenizer: DexValue,
}

impl Tokens<'_, '_> {
    // cite: libcore ExpatException.java#ExpatException
    fn failure(&self, message: DexValue) -> Result<DexExecutionResult> {
        let exception = "Lorg/apache/harmony/xml/ExpatException;";
        let (vm, depth) = (self.call.vm(), self.call.depth());
        vm.new_java_object(exception, &[STRING], &[message], depth)
            .map(DexExecutionResult::Throw)
    }

    fn ask(
        &self,
        name: &str,
        parameters: &[&str],
        return_type: &str,
        arguments: &[DexValue],
    ) -> Result<GuestFlow<DexValue>> {
        let (vm, depth) = (self.call.vm(), self.call.depth());
        let answer = vm.try_java_method(
            &self.tokenizer,
            name,
            parameters,
            return_type,
            arguments,
            depth,
        )?;
        match answer {
            Err(DexExecutionResult::Throw(error)) => {
                let message = vm.call_java_method(&error, "getMessage", &[], STRING, &[], depth)?;
                self.failure(message).map(Err)
            }
            answer => Ok(answer),
        }
    }

    fn number(&self, name: &str) -> Result<GuestFlow<i32>> {
        Ok(Ok(match guest!(self.ask(name, &[], "I", &[])) {
            DexValue::Int(number) => number,
            _ => 0,
        }))
    }

    fn text(&self, name: &str) -> Result<GuestFlow<DexValue>> {
        Ok(Ok(match guest!(self.ask(name, &[], STRING, &[])) {
            DexValue::Null => text(""),
            value => value,
        }))
    }

    fn text_at(&self, name: &str, index: i32) -> Result<GuestFlow<String>> {
        let answer = guest!(self.ask(name, &["I"], STRING, &[DexValue::Int(index)]));
        Ok(Ok(self.call.vm().string_text(&answer).unwrap_or_default()))
    }

    // cite: libcore ExpatParser.java#startNamespace, endNamespace
    fn prefixes(&self) -> Result<GuestFlow<Vec<(DexValue, DexValue)>>> {
        let depth = guest!(self.number("getDepth"));
        let mut counts = [0; 2];
        for (count, depth) in counts.iter_mut().zip([depth - 1, depth]) {
            let argument = [DexValue::Int(depth)];
            if let DexValue::Int(answer) =
                guest!(self.ask("getNamespaceCount", &["I"], "I", &argument))
            {
                *count = answer;
            }
        }
        let mut prefixes = Vec::new();
        for index in counts[0]..counts[1] {
            let prefix = guest!(self.text_at("getNamespacePrefix", index));
            let uri = guest!(self.text_at("getNamespaceUri", index));
            prefixes.push((text(&prefix), text(&uri)));
        }
        Ok(Ok(prefixes))
    }

    fn attributes(&self) -> Result<GuestFlow<Vec<SaxAttribute>>> {
        let mut attributes = Vec::new();
        for index in 0..guest!(self.number("getAttributeCount")) {
            let local_name = guest!(self.text_at("getAttributeName", index));
            let prefix = guest!(self.text_at("getAttributePrefix", index));
            attributes.push(SaxAttribute {
                uri: guest!(self.text_at("getAttributeNamespace", index)),
                qualified_name: qualified(&prefix, &local_name),
                local_name,
                value: guest!(self.text_at("getAttributeValue", index)),
            });
        }
        Ok(Ok(attributes))
    }

    fn element_name(&self, namespaces: bool) -> Result<GuestFlow<[DexValue; 3]>> {
        let name = guest!(self.text("getName"));
        if !namespaces {
            return Ok(Ok([text(""), text(""), name]));
        }
        let text_of = |value: &DexValue| self.call.vm().string_text(value).unwrap_or_default();
        let prefix = guest!(self.text("getPrefix"));
        let qualified_name = text(&qualified(&text_of(&prefix), &text_of(&name)));
        let uri = guest!(self.text("getNamespace"));
        Ok(Ok([uri, name, qualified_name]))
    }
}

fn qualified(prefix: &str, name: &str) -> String {
    match prefix {
        "" => name.to_owned(),
        prefix => format!("{prefix}:{name}"),
    }
}

// cite: libcore ExpatParser.java#startElement, endElement, text, comment, startCdata, endCdata, startNamespace, endNamespace, startDtd, endDtd, processingInstruction
fn parse(call: &FrameworkCall<'_>, sax: &DexValue, id: i64) -> Result<GuestFlow<()>> {
    let (vm, depth) = (call.vm(), call.depth());
    let Some((encoding, namespaces, bytes, chars)) =
        call.io_net_mut().sax_parsers.get_mut(&id).map(|parser| {
            let bytes = std::mem::take(&mut parser.bytes);
            let chars = std::mem::take(&mut parser.chars);
            (parser.encoding.clone(), parser.namespaces, bytes, chars)
        })
    else {
        return Ok(Ok(()));
    };
    let tokens = Tokens {
        call,
        tokenizer: vm.new_java_object(TOKENIZER, &[], &[], depth)?,
    };
    let feature = [text(PROCESS_NAMESPACES), DexValue::Int(namespaces.into())];
    guest!(tokens.ask("setFeature", &[STRING, "Z"], "V", &feature));
    if chars.is_empty() {
        let types = ["Ljava/io/InputStream;", STRING];
        let input = [byte_array_input_stream(call, &bytes)?, encoding];
        guest!(tokens.ask("setInput", &types, "V", &input));
    } else {
        let source = [text(&String::from_utf16_lossy(&chars))];
        let reader = vm.new_java_object("Ljava/io/StringReader;", &[STRING], &source, depth)?;
        guest!(tokens.ask("setInput", &["Ljava/io/Reader;"], "V", &[reader]));
    }

    let tell = |name: &str, types: &[&str], arguments: &[DexValue]| {
        vm.try_java_method(sax, name, types, "V", arguments, depth)
    };
    let tell_characters = |name: &str| -> Result<GuestFlow<()>> {
        let characters = guest!(tokens.text("getText"));
        let characters: Vec<DexValue> = vm
            .string_text(&characters)
            .unwrap_or_default()
            .encode_utf16()
            .map(|unit| DexValue::Int(unit.into()))
            .collect();
        let length = DexValue::Int(characters.len() as i32);
        let characters = call.alloc_filled_array("[C", characters);
        guest!(tell(name, &["[C", "I"], &[characters, length]));
        Ok(Ok(()))
    };
    let mut has_root = false;
    loop {
        let token = guest!(tokens.number("nextToken"));
        let (line, column) = (
            guest!(tokens.number("getLineNumber")),
            guest!(tokens.number("getColumnNumber")),
        );
        if let Some(parser) = call.io_net_mut().sax_parsers.get_mut(&id) {
            (parser.line, parser.column) = (line, column);
        }
        match token {
            1 if has_root => return Ok(Ok(())),
            1 => return tokens.failure(text("no element found")).map(Err),
            2 => {
                has_root = true;
                if namespaces {
                    for (prefix, uri) in guest!(tokens.prefixes()) {
                        guest!(tell("startNamespace", &[STRING, STRING], &[prefix, uri]));
                    }
                }
                let attributes = guest!(tokens.attributes());
                let count = DexValue::Int(attributes.len() as i32);
                let pointer = vm.alloc_object_id() as i64;
                let [uri, local_name, name] = guest!(tokens.element_name(namespaces));
                call.io_net_mut().sax_attributes.insert(pointer, attributes);
                let told = tell(
                    "startElement",
                    &[STRING, STRING, STRING, "J", "I"],
                    &[uri, local_name, name, DexValue::Long(pointer), count],
                );
                call.io_net_mut().sax_attributes.remove(&pointer);
                guest!(told);
            }
            3 => {
                let name = guest!(tokens.element_name(namespaces));
                guest!(tell("endElement", &[STRING, STRING, STRING], &name));
                if namespaces {
                    for (prefix, _) in guest!(tokens.prefixes()).into_iter().rev() {
                        guest!(tell("endNamespace", &[STRING], &[prefix]));
                    }
                }
            }
            4 => guest!(tell_characters("text")),
            5 => {
                guest!(tell("startCdata", &[], &[]));
                guest!(tell_characters("text"));
                guest!(tell("endCdata", &[], &[]));
            }
            6 => {
                if guest!(tokens.ask("getText", &[], STRING, &[])) == DexValue::Null {
                    return tokens.failure(text("undefined entity")).map(Err);
                }
                guest!(tell_characters("text"));
            }
            8 => {
                let instruction = guest!(tokens.text("getText"));
                let instruction = vm.string_text(&instruction).unwrap_or_default();
                let (target, data) = instruction
                    .split_once(char::is_whitespace)
                    .unwrap_or((&instruction, ""));
                let arguments = [text(target), text(data.trim_start())];
                guest!(tell("processingInstruction", &[STRING, STRING], &arguments));
            }
            9 => guest!(tell_characters("comment")),
            10 => {
                let name = guest!(tokens.ask("getRootElementName", &[], STRING, &[]));
                let public_id = guest!(tokens.ask("getPublicId", &[], STRING, &[]));
                let system_id = guest!(tokens.ask("getSystemId", &[], STRING, &[]));
                guest!(tell(
                    "startDtd",
                    &[STRING, STRING, STRING],
                    &[name, public_id, system_id]
                ));
                guest!(tell("endDtd", &[], &[]));
            }
            _ => {}
        }
    }
}

fn clone_attributes(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let copy = pointer(call, 0).and_then(|id| call.io_net().sax_attributes.get(&id).cloned());
    let Some(copy) = copy else {
        return Ok(None);
    };
    let id = call.vm().alloc_object_id() as i64;
    call.io_net_mut().sax_attributes.insert(id, copy);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(id))))
}

fn free_attributes(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(id) = pointer(call, 1) else {
        return Ok(None);
    };
    call.io_net_mut().sax_attributes.remove(&id);
    Ok(Some(DexExecutionResult::Void))
}

fn by_index(
    call: &FrameworkCall<'_>,
    pointer_at: usize,
    index_at: usize,
    part: impl Fn(&SaxAttribute) -> &String,
) -> HandlerResult {
    let (Some(id), Some(DexValue::Int(index))) = (pointer(call, pointer_at), call.arg(index_at))
    else {
        return Ok(None);
    };
    let state = call.io_net();
    let attribute = state
        .sax_attributes
        .get(&id)
        .and_then(|attributes| attributes.get(*index as usize));
    Ok(attribute.map(|attribute| DexExecutionResult::Value(text(part(attribute)))))
}

fn by_uri_and_name(call: &FrameworkCall<'_>, attribute: &SaxAttribute) -> bool {
    let is = |index, value: &str| matches!(call.arg(index), Some(DexValue::String(text)) if **text == *value);
    is(2, &attribute.uri) && is(3, &attribute.local_name)
}

fn by_qualified_name(call: &FrameworkCall<'_>, attribute: &SaxAttribute) -> bool {
    matches!(call.arg(2), Some(DexValue::String(name)) if **name == *attribute.qualified_name)
}

fn position(
    call: &FrameworkCall<'_>,
    matches: fn(&FrameworkCall<'_>, &SaxAttribute) -> bool,
) -> Option<(i32, Option<String>)> {
    let state = call.io_net();
    let attributes = state.sax_attributes.get(&pointer(call, 0)?)?;
    let found = attributes
        .iter()
        .position(|attribute| matches(call, attribute));
    Some(match found {
        Some(index) => (index as i32, Some(attributes[index].value.clone())),
        None => (-1, None),
    })
}

fn index_of(
    call: &FrameworkCall<'_>,
    matches: fn(&FrameworkCall<'_>, &SaxAttribute) -> bool,
) -> HandlerResult {
    Ok(position(call, matches).map(|(index, _)| DexExecutionResult::Int(index)))
}

fn value_of(
    call: &FrameworkCall<'_>,
    matches: fn(&FrameworkCall<'_>, &SaxAttribute) -> bool,
) -> HandlerResult {
    Ok(position(call, matches).map(|(_, value)| {
        DexExecutionResult::Value(value.map_or(DexValue::Null, |value| text(&value)))
    }))
}
