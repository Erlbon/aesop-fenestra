use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::java_calls::{export, guest, GuestFlow};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ENUM, ACC_FINAL,
    ACC_PUBLIC,
};

const JSON_TOKEN: &str = "Landroid/util/JsonToken;";
const MALFORMED: &str = "Landroid/util/MalformedJsonException;";
const READ_CHUNK: usize = 1024;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum JsonEvent {
    BeginArray,
    EndArray,
    BeginObject,
    EndObject,
    Name(String),
    Text(String),
    Number(String),
    Boolean(bool),
    Null,
    Malformed,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct JsonReaderState {
    events: Vec<JsonEvent>,
    position: usize,
}

impl JsonReaderState {
    fn peek(&self) -> Option<&JsonEvent> {
        self.events.get(self.position)
    }
}

// cite: frameworks-base JsonReader.java#JsonReader, peek, beginArray, endArray, beginObject, endObject, hasNext, nextName, nextString, nextBoolean, nextDouble, nextLong, nextInt, skipValue, close
// cite: frameworks-base JsonToken.java#JsonToken
// cite: frameworks-base MalformedJsonException.java#MalformedJsonException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: JSON_TOKEN,
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: &[
            "BEGIN_ARRAY",
            "END_ARRAY",
            "BEGIN_OBJECT",
            "END_OBJECT",
            "NAME",
            "STRING",
            "NUMBER",
            "BOOLEAN",
            "NULL",
            "END_DOCUMENT",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: MALFORMED,
        superclass: Some("Ljava/io/IOException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/util/JsonReader;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/Reader;)V",
                handler: init,
            },
            MethodSpec {
                name: "peek",
                proto: "()Landroid/util/JsonToken;",
                handler: peek,
            },
            MethodSpec {
                name: "hasNext",
                proto: "()Z",
                handler: has_next,
            },
            MethodSpec {
                name: "beginArray",
                proto: "()V",
                handler: begin_array,
            },
            MethodSpec {
                name: "endArray",
                proto: "()V",
                handler: end_array,
            },
            MethodSpec {
                name: "beginObject",
                proto: "()V",
                handler: begin_object,
            },
            MethodSpec {
                name: "endObject",
                proto: "()V",
                handler: end_object,
            },
            MethodSpec {
                name: "nextName",
                proto: "()Ljava/lang/String;",
                handler: next_name,
            },
            MethodSpec {
                name: "nextString",
                proto: "()Ljava/lang/String;",
                handler: next_string,
            },
            MethodSpec {
                name: "nextBoolean",
                proto: "()Z",
                handler: next_boolean,
            },
            MethodSpec {
                name: "nextInt",
                proto: "()I",
                handler: next_int,
            },
            MethodSpec {
                name: "nextLong",
                proto: "()J",
                handler: next_long,
            },
            MethodSpec {
                name: "nextDouble",
                proto: "()D",
                handler: next_double,
            },
            MethodSpec {
                name: "skipValue",
                proto: "()V",
                handler: skip_value,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: close,
            },
        ],
    },
];

pub(crate) fn tokenize(text: &str) -> Vec<JsonEvent> {
    let mut events = Vec::new();
    let mut scanner = Scanner {
        text: text.as_bytes(),
        position: 0,
    };
    let complete = scanner.value(&mut events, 0).is_some() && {
        scanner.skip_whitespace();
        scanner.position == scanner.text.len()
    };
    if !complete {
        events.push(JsonEvent::Malformed);
    }
    events
}

struct Scanner<'a> {
    text: &'a [u8],
    position: usize,
}

impl Scanner<'_> {
    fn skip_whitespace(&mut self) {
        while self
            .text
            .get(self.position)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.position += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.skip_whitespace();
        let found = self.text.get(self.position) == Some(&byte);
        self.position += usize::from(found);
        found
    }

    fn string(&mut self) -> Option<String> {
        self.skip_whitespace();
        let start = self.position;
        if !self.eat(b'"') {
            return None;
        }
        while let Some(byte) = self.text.get(self.position) {
            self.position += 1;
            match byte {
                b'\\' => self.position += 1,
                b'"' => return serde_json::from_slice(&self.text[start..self.position]).ok(),
                _ => {}
            }
        }
        None
    }

    fn value(&mut self, events: &mut Vec<JsonEvent>, depth: usize) -> Option<()> {
        if depth > 256 {
            return None;
        }
        if self.eat(b'{') {
            events.push(JsonEvent::BeginObject);
            if !self.eat(b'}') {
                loop {
                    events.push(JsonEvent::Name(self.string()?));
                    if !self.eat(b':') {
                        return None;
                    }
                    self.value(events, depth + 1)?;
                    if self.eat(b'}') {
                        break;
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            events.push(JsonEvent::EndObject);
        } else if self.eat(b'[') {
            events.push(JsonEvent::BeginArray);
            if !self.eat(b']') {
                loop {
                    self.value(events, depth + 1)?;
                    if self.eat(b']') {
                        break;
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            events.push(JsonEvent::EndArray);
        } else if self.text.get(self.position) == Some(&b'"') {
            events.push(JsonEvent::Text(self.string()?));
        } else {
            let start = self.position;
            while self.text.get(self.position).is_some_and(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')
            }) {
                self.position += 1;
            }
            let literal = std::str::from_utf8(&self.text[start..self.position]).ok()?;
            events.push(match literal {
                "true" => JsonEvent::Boolean(true),
                "false" => JsonEvent::Boolean(false),
                "null" => JsonEvent::Null,
                _ => {
                    serde_json::from_str::<serde_json::Number>(literal).ok()?;
                    JsonEvent::Number(literal.to_owned())
                }
            });
        }
        Some(())
    }
}

fn throw(call: &FrameworkCall<'_>, class: &str, message: &str) -> DexExecutionResult {
    DexExecutionResult::Throw(
        call.vm()
            .allocate_generated_exception(DexGeneratedException {
                class_descriptor: class.to_owned(),
                detail_message: Some(message.to_owned()),
            }),
    )
}

// cite: libcore Reader.java#read
fn read_text(call: &FrameworkCall<'_>, reader: &DexValue) -> Result<GuestFlow<String>> {
    let vm = call.vm();
    let buffer = call.alloc_filled_array("[C", vec![DexValue::Int(0); READ_CHUNK]);
    let arguments = [
        buffer.clone(),
        DexValue::Int(0),
        DexValue::Int(READ_CHUNK as i32),
    ];
    let mut units = Vec::new();
    loop {
        let count = guest!(vm.try_java_method(
            reader,
            "read",
            &["[C", "I", "I"],
            "I",
            &arguments,
            call.depth()
        ));
        let end = match count {
            DexValue::Int(count) if count >= 0 => count as usize,
            _ => return Ok(Ok(String::from_utf16_lossy(&units))),
        };
        let chunk = vm.array_slice_values(&buffer, 0, end).unwrap_or_default();
        units.extend(chunk.iter().map(|unit| match unit {
            DexValue::Int(unit) => *unit as u16,
            _ => 0,
        }));
    }
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(reader)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let text = export!(read_text(call, &reader));
    let key = call.value_identity_key(&receiver);
    call.io_net_mut().json_readers.insert(
        key,
        JsonReaderState {
            events: tokenize(&text),
            position: 0,
        },
    );
    Ok(Some(DexExecutionResult::Void))
}

fn state_key(call: &FrameworkCall<'_>) -> Option<String> {
    let key = call.value_identity_key(call.arg(0)?);
    call.io_net().json_readers.contains_key(&key).then_some(key)
}

fn current(call: &FrameworkCall<'_>, key: &str) -> Option<JsonEvent> {
    call.io_net().json_readers.get(key)?.peek().cloned()
}

fn advance(call: &mut FrameworkCall<'_>, key: &str) {
    if let Some(state) = call.io_net_mut().json_readers.get_mut(key) {
        state.position += 1;
    }
}

fn consume<T>(
    call: &mut FrameworkCall<'_>,
    expected: &str,
    accept: impl FnOnce(&JsonEvent) -> Option<T>,
    finish: impl FnOnce(&FrameworkCall<'_>, T) -> DexExecutionResult,
) -> Result<Option<DexExecutionResult>> {
    let Some(key) = state_key(call) else {
        return Ok(None);
    };
    let event = current(call, &key);
    if event == Some(JsonEvent::Malformed) {
        return Ok(Some(throw(call, MALFORMED, "Malformed JSON")));
    }
    let Some(value) = event.as_ref().and_then(accept) else {
        let message = format!("Expected {expected} but was {}", token_name(event.as_ref()));
        return Ok(Some(throw(
            call,
            "Ljava/lang/IllegalStateException;",
            &message,
        )));
    };
    advance(call, &key);
    Ok(Some(finish(call, value)))
}

fn token_name(event: Option<&JsonEvent>) -> &'static str {
    match event {
        Some(JsonEvent::BeginArray) => "BEGIN_ARRAY",
        Some(JsonEvent::EndArray) => "END_ARRAY",
        Some(JsonEvent::BeginObject) => "BEGIN_OBJECT",
        Some(JsonEvent::EndObject) => "END_OBJECT",
        Some(JsonEvent::Name(_)) => "NAME",
        Some(JsonEvent::Text(_)) => "STRING",
        Some(JsonEvent::Number(_)) => "NUMBER",
        Some(JsonEvent::Boolean(_)) => "BOOLEAN",
        Some(JsonEvent::Null) => "NULL",
        Some(JsonEvent::Malformed) | None => "END_DOCUMENT",
    }
}

fn peek(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = state_key(call) else {
        return Ok(None);
    };
    let event = current(call, &key);
    if event == Some(JsonEvent::Malformed) {
        return Ok(Some(throw(call, MALFORMED, "Malformed JSON")));
    }
    let constant = format!("{JSON_TOKEN}.{}", token_name(event.as_ref()));
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(constant),
    ))))
}

fn has_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = state_key(call) else {
        return Ok(None);
    };
    let more = !matches!(
        current(call, &key),
        Some(JsonEvent::EndArray | JsonEvent::EndObject)
    );
    Ok(Some(DexExecutionResult::Int(i32::from(more))))
}

fn structural(
    call: &mut FrameworkCall<'_>,
    event: JsonEvent,
) -> Result<Option<DexExecutionResult>> {
    let expected = token_name(Some(&event));
    consume(
        call,
        expected,
        |found| (*found == event).then_some(()),
        |_, ()| DexExecutionResult::Void,
    )
}

fn begin_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    structural(call, JsonEvent::BeginArray)
}

fn end_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    structural(call, JsonEvent::EndArray)
}

fn begin_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    structural(call, JsonEvent::BeginObject)
}

fn end_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    structural(call, JsonEvent::EndObject)
}

fn string_result(_: &FrameworkCall<'_>, text: String) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::String(Rc::from(text)))
}

fn next_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    consume(
        call,
        "a name",
        |event| match event {
            JsonEvent::Name(name) => Some(name.clone()),
            _ => None,
        },
        string_result,
    )
}

fn scalar_text(event: &JsonEvent) -> Option<String> {
    match event {
        JsonEvent::Text(text) | JsonEvent::Number(text) => Some(text.clone()),
        _ => None,
    }
}

fn next_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    consume(call, "a string", scalar_text, string_result)
}

fn next_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    consume(
        call,
        "a boolean",
        |event| match event {
            JsonEvent::Boolean(value) => Some(*value),
            _ => None,
        },
        |_, value| DexExecutionResult::Int(i32::from(value)),
    )
}

fn integral(text: &str) -> Option<i64> {
    text.parse::<i64>().ok().or_else(|| {
        let value = text.parse::<f64>().ok()?;
        ((value as i64) as f64 == value).then_some(value as i64)
    })
}

fn number_format(call: &FrameworkCall<'_>, text: &str) -> DexExecutionResult {
    throw(call, "Ljava/lang/NumberFormatException;", text)
}

fn next_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    consume(call, "an int", scalar_text, |call, text| {
        match integral(&text).and_then(|value| i32::try_from(value).ok()) {
            Some(value) => DexExecutionResult::Int(value),
            None => number_format(call, &text),
        }
    })
}

fn next_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    consume(call, "a long", scalar_text, |call, text| {
        match integral(&text) {
            Some(value) => DexExecutionResult::Value(DexValue::Long(value)),
            None => number_format(call, &text),
        }
    })
}

fn next_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    consume(call, "a double", scalar_text, |call, text| {
        match text.parse::<f64>() {
            Ok(value) => DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64)),
            Err(_) => number_format(call, &text),
        }
    })
}

fn skip_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = state_key(call) else {
        return Ok(None);
    };
    let mut depth = 0usize;
    loop {
        match current(call, &key) {
            Some(JsonEvent::Malformed) => {
                return Ok(Some(throw(call, MALFORMED, "Malformed JSON")));
            }
            Some(JsonEvent::BeginArray | JsonEvent::BeginObject) => depth += 1,
            Some(JsonEvent::EndArray | JsonEvent::EndObject) => depth = depth.saturating_sub(1),
            Some(_) => {}
            None => break,
        }
        advance(call, &key);
        if depth == 0 {
            break;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let key = call.value_identity_key(&receiver);
    call.io_net_mut().json_readers.remove(&key);
    Ok(Some(DexExecutionResult::Void))
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base JsonReader.java#peek, nextName
    #[test]
    fn tokenizes_in_document_order_and_flags_malformed_input_aosp_json_reader() {
        assert_eq!(
            tokenize(r#"{"b":[1.5,"x\n"],"a":null}"#),
            vec![
                JsonEvent::BeginObject,
                JsonEvent::Name("b".to_owned()),
                JsonEvent::BeginArray,
                JsonEvent::Number("1.5".to_owned()),
                JsonEvent::Text("x\n".to_owned()),
                JsonEvent::EndArray,
                JsonEvent::Name("a".to_owned()),
                JsonEvent::Null,
                JsonEvent::EndObject,
            ]
        );
        assert_eq!(tokenize(r#"{"a" 1}"#).last(), Some(&JsonEvent::Malformed));
    }
}
