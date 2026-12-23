use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn write_json_object_value(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let object = invocation.arguments[0].clone();
        let object_key = map_identity_key(&object);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = invocation.arguments[2].clone();

        self.framework()
            .collections
            .borrow_mut()
            .json_entries
            .insert((object_key, entry_key.clone().to_string()), value);

        Some(object)
    }

    // cite: libcore JSONObject.java#JSONObject, wrap
    pub(crate) fn initialize_json_object_from_map(
        &self,
        object: &DexValue,
        map: &DexValue,
    ) -> Option<()> {
        let entries: Vec<(DexValue, DexValue)> = self
            .framework()
            .collections
            .borrow()
            .map_entries
            .get_value(map)?
            .iter()
            .map(|(_, (key, value))| (key.clone(), value.clone()))
            .collect();
        let object_key = map_identity_key(object);
        for (key, value) in entries {
            let key = self.string_text(&key)?;
            let is_map = self
                .framework()
                .collections
                .borrow()
                .map_entries
                .get_value(&value)
                .is_some();
            let value = if is_map {
                let nested = self.allocate_object("Lorg/json/JSONObject;".to_owned());
                self.initialize_json_object_from_map(&nested, &value)?;
                nested
            } else {
                value
            };
            self.framework()
                .collections
                .borrow_mut()
                .json_entries
                .insert((object_key.clone(), key.to_string()), value);
        }
        Some(())
    }

    pub(crate) fn write_json_object_long(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let object = invocation.arguments[0].clone();
        let object_key = map_identity_key(&object);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let DexValue::Long(value) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
            return None;
        };

        if high_slot_value != value {
            return None;
        }

        self.framework()
            .collections
            .borrow_mut()
            .json_entries
            .insert(
                (object_key, entry_key.clone().to_string()),
                DexValue::Long(value),
            );

        Some(object)
    }

    pub(crate) fn json_object_length(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let object_key = map_identity_key(&invocation.arguments[0]);
        let count = self
            .framework()
            .collections
            .borrow()
            .json_entries
            .keys()
            .filter(|(json_key, _entry_key)| json_key == &object_key)
            .count();

        i32::try_from(count).ok()
    }

    pub(crate) fn json_object_is_null(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let object_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };
        let value = self
            .framework()
            .collections
            .borrow()
            .json_entries
            .get(&(object_key, entry_key.clone().to_string()))
            .cloned()
            .unwrap_or(DexValue::Null);

        Some(i32::from(value == DexValue::Null))
    }

    pub(crate) fn json_object_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let object_key = map_identity_key(&invocation.arguments[0]);
        self.json_object_to_string_by_key(&object_key, 0)
    }

    pub(crate) fn json_object_to_string_by_key(
        &self,
        object_key: &str,
        depth: usize,
    ) -> Option<String> {
        if depth > 16 {
            return None;
        }

        let mut entries = Vec::new();
        let runtime = self.framework().collections.borrow();

        for ((json_key, entry_key), value) in &runtime.json_entries {
            if json_key != object_key {
                continue;
            }

            entries.push((entry_key.clone(), value.clone()));
        }

        drop(runtime);

        entries.sort_by(|left, right| left.0.cmp(&right.0));

        let mut encoded_entries = Vec::new();
        for (entry_key, value) in entries {
            let encoded_key = json_quote(&entry_key);
            let encoded_value = self.json_value_to_string(&value, depth + 1)?;
            encoded_entries.push(format!("{encoded_key}:{encoded_value}"));
        }

        Some(format!("{{{}}}", encoded_entries.join(",")))
    }

    pub(crate) fn json_value_to_string(&self, value: &DexValue, depth: usize) -> Option<String> {
        match value {
            DexValue::Null => Some("null".to_owned()),
            DexValue::Int(value) => Some(value.to_string()),
            DexValue::Long(value) => Some(value.to_string()),
            DexValue::String(value) => Some(json_quote(value)),
            DexValue::Reference(reference) if reference.as_ref() == "Ljava/lang/Boolean;:true" => {
                Some("true".to_owned())
            }
            DexValue::Reference(reference) if reference.as_ref() == "Ljava/lang/Boolean;:false" => {
                Some("false".to_owned())
            }
            DexValue::Object(object)
                if object.class_descriptor == std::rc::Rc::from("Lorg/json/JSONObject;") =>
            {
                self.json_object_to_string_by_key(&map_identity_key(value), depth)
            }
            DexValue::Object(object)
                if object.class_descriptor == std::rc::Rc::from("Lorg/json/JSONArray;") =>
            {
                self.json_array_to_string_by_key(&map_identity_key(value), depth)
            }
            DexValue::Reference(reference) => json_boxed_value_text(reference),
            // cite: libcore JSONStringer.java#value
            DexValue::Object(_) => {
                if let Ok(Some(DexExecutionResult::Value(DexValue::String(text)))) =
                    self.invoke_virtual_to_string(value, depth + 1)
                {
                    Some(json_quote(&text))
                } else {
                    None
                }
            }
            DexValue::Uninitialized | DexValue::Float(_) => None,
        }
    }

    pub(crate) fn init_json_array_from_collection(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let collection_key = map_identity_key(&invocation.arguments[1]);
        let values = self
            .framework()
            .collections
            .borrow()
            .list_entries
            .get(&collection_key)
            .cloned()
            .unwrap_or_default();
        self.framework()
            .collections
            .borrow_mut()
            .list_entries
            .insert(array_key, values);

        Some(())
    }

    pub(crate) fn init_json_array_from_string(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::String(source) = &invocation.arguments[1] else {
            return None;
        };
        let array_key = map_identity_key(&invocation.arguments[0]);

        let mut chars = source.chars().peekable();
        skip_json_whitespace(&mut chars);
        let values = self.parse_json_array_body(&mut chars)?;
        self.framework()
            .collections
            .borrow_mut()
            .list_entries
            .insert(array_key, values);

        Some(())
    }

    pub(crate) fn init_json_object_from_string(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::String(source) = &invocation.arguments[1] else {
            return None;
        };
        let object_key = map_identity_key(&invocation.arguments[0]);

        let mut chars = source.chars().peekable();
        skip_json_whitespace(&mut chars);
        let entries = self.parse_json_object_body(&mut chars)?;
        let mut runtime = self.framework().collections.borrow_mut();
        for (entry_key, value) in entries {
            runtime
                .json_entries
                .insert((object_key.clone(), entry_key), value);
        }

        Some(())
    }

    pub(crate) fn json_object_get_value(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() < 2 {
            return None;
        }

        let object_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::String(entry_key) = &invocation.arguments[1] else {
            return None;
        };

        self.framework()
            .collections
            .borrow()
            .json_entries
            .get(&(object_key, entry_key.clone().to_string()))
            .cloned()
    }

    pub(crate) fn json_array_get_value(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        let index = usize::try_from(index).ok()?;

        self.framework()
            .collections
            .borrow()
            .list_entries
            .get(&array_key)?
            .get(index)
            .cloned()
    }

    pub(crate) fn json_array_get_string(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let value = self.json_array_get_value(invocation)?;

        json_coerce_to_string(&value).map(|value| DexValue::String(value.into()))
    }

    pub(crate) fn json_array_is_null(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        let Ok(index) = usize::try_from(index) else {
            return Some(1);
        };
        let is_null = match self
            .framework()
            .collections
            .borrow()
            .list_entries
            .get(&array_key)
        {
            Some(values) => {
                !matches!(values.get(index), Some(value) if !matches!(value, DexValue::Null))
            }
            None => true,
        };

        Some(i32::from(is_null))
    }

    fn parse_json_value(
        &self,
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> Option<DexValue> {
        skip_json_whitespace(chars);
        match *chars.peek()? {
            '"' => parse_json_string(chars).map(|value| DexValue::String(value.into())),
            '[' => {
                let values = self.parse_json_array_body(chars)?;
                let array = self.allocate_object("Lorg/json/JSONArray;".to_owned());
                self.framework()
                    .collections
                    .borrow_mut()
                    .list_entries
                    .insert(map_identity_key(&array), values);
                Some(array)
            }
            '{' => {
                let entries = self.parse_json_object_body(chars)?;
                let object = self.allocate_object("Lorg/json/JSONObject;".to_owned());
                let object_key = map_identity_key(&object);
                let mut runtime = self.framework().collections.borrow_mut();
                for (entry_key, value) in entries {
                    runtime
                        .json_entries
                        .insert((object_key.clone(), entry_key), value);
                }
                Some(object)
            }
            't' | 'f' => parse_json_literal(chars),
            'n' => parse_json_literal(chars),
            c if c == '-' || c.is_ascii_digit() => parse_json_number(chars),
            _ => None,
        }
    }

    fn parse_json_array_body(
        &self,
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> Option<Vec<DexValue>> {
        if chars.next()? != '[' {
            return None;
        }
        let mut values = Vec::new();
        skip_json_whitespace(chars);
        if chars.peek() == Some(&']') {
            chars.next();
            return Some(values);
        }
        loop {
            let value = self.parse_json_value(chars)?;
            values.push(value);
            skip_json_whitespace(chars);
            match chars.next()? {
                ',' => skip_json_whitespace(chars),
                ']' => break,
                _ => return None,
            }
        }
        Some(values)
    }

    fn parse_json_object_body(
        &self,
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> Option<Vec<(String, DexValue)>> {
        if chars.next()? != '{' {
            return None;
        }
        let mut entries = Vec::new();
        skip_json_whitespace(chars);
        if chars.peek() == Some(&'}') {
            chars.next();
            return Some(entries);
        }
        loop {
            skip_json_whitespace(chars);
            let key = parse_json_string(chars)?;
            skip_json_whitespace(chars);
            if chars.next()? != ':' {
                return None;
            }
            let value = self.parse_json_value(chars)?;
            entries.push((key, value));
            skip_json_whitespace(chars);
            match chars.next()? {
                ',' => {}
                '}' => break,
                _ => return None,
            }
        }
        Some(entries)
    }

    pub(crate) fn json_array_put_value(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let array = invocation.arguments[0].clone();
        let array_key = map_identity_key(&array);
        let value = invocation.arguments[1].clone();
        self.framework()
            .collections
            .borrow_mut()
            .list_entries
            .entry(array_key)
            .or_default()
            .push(value);

        Some(array)
    }

    pub(crate) fn json_array_length(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        let length = self
            .framework()
            .collections
            .borrow()
            .list_entries
            .get(&array_key)
            .map(|values| values.len())
            .unwrap_or(0);

        i32::try_from(length).ok()
    }

    pub(crate) fn json_array_to_string(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let array_key = map_identity_key(&invocation.arguments[0]);
        self.json_array_to_string_by_key(&array_key, 0)
    }

    pub(crate) fn json_array_to_string_by_key(
        &self,
        array_key: &str,
        depth: usize,
    ) -> Option<String> {
        if depth > 16 {
            return None;
        }

        let values = self
            .framework()
            .collections
            .borrow()
            .list_entries
            .get(array_key)
            .cloned()
            .unwrap_or_default();

        let mut encoded = Vec::with_capacity(values.len());
        for value in values {
            encoded.push(self.json_value_to_string(&value, depth + 1)?);
        }

        Some(format!("[{}]", encoded.join(",")))
    }
}

fn skip_json_whitespace(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while matches!(chars.peek(), Some(' ' | '\t' | '\n' | '\r')) {
        chars.next();
    }
}

fn parse_json_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    if chars.next()? != '"' {
        return None;
    }
    let mut text = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(text),
            '\\' => match chars.next()? {
                '"' => text.push('"'),
                '\\' => text.push('\\'),
                '/' => text.push('/'),
                'n' => text.push('\n'),
                'r' => text.push('\r'),
                't' => text.push('\t'),
                'b' => text.push('\u{8}'),
                'f' => text.push('\u{c}'),
                'u' => {
                    let mut code = 0u32;
                    for _ in 0..4 {
                        code = code * 16 + chars.next()?.to_digit(16)?;
                    }
                    text.push(char::from_u32(code)?);
                }
                _ => return None,
            },
            other => text.push(other),
        }
    }
}

fn parse_json_number(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<DexValue> {
    let mut text = String::new();
    while let Some(&c) = chars.peek() {
        if c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E' || c.is_ascii_digit() {
            text.push(c);
            chars.next();
        } else {
            break;
        }
    }

    if !text.contains(['.', 'e', 'E']) {
        if let Ok(value) = text.parse::<i32>() {
            return Some(DexValue::Int(value));
        }
        if let Ok(value) = text.parse::<i64>() {
            return Some(DexValue::Long(value));
        }
    }

    text.parse::<f32>().ok().map(DexValue::Float)
}

fn parse_json_literal(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<DexValue> {
    let mut word = String::new();
    while matches!(chars.peek(), Some(c) if c.is_ascii_alphabetic()) {
        word.push(chars.next()?);
    }
    match word.as_str() {
        "true" => Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Boolean;:true",
        ))),
        "false" => Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Boolean;:false",
        ))),
        "null" => Some(DexValue::Null),
        _ => None,
    }
}

pub(crate) fn json_coerce_to_string(value: &DexValue) -> Option<String> {
    match value {
        DexValue::String(text) => Some(text.clone().to_string()),
        DexValue::Int(value) => Some(value.to_string()),
        DexValue::Long(value) => Some(value.to_string()),
        DexValue::Float(value) => Some(value.to_string()),
        DexValue::Reference(reference) if reference.as_ref() == "Ljava/lang/Boolean;:true" => {
            Some("true".to_owned())
        }
        DexValue::Reference(reference) if reference.as_ref() == "Ljava/lang/Boolean;:false" => {
            Some("false".to_owned())
        }
        DexValue::Null | DexValue::Object(_) | DexValue::Reference(_) | DexValue::Uninitialized => {
            None
        }
    }
}

// cite: libcore JSONObject.java#numberToString
// cite: libcore JSONStringer.java#value
fn json_boxed_value_text(reference: &str) -> Option<String> {
    let text = boxed_reference_display_value(reference)?;
    if reference.starts_with("Ljava/lang/Character;:") {
        return Some(json_quote(&text));
    }
    let double = boxed_double_reference_value(reference).map(|bits| f64::from_bits(bits as u64));
    let Some(number) = double.or_else(|| boxed_float_reference_value(reference).map(f64::from))
    else {
        return Some(text);
    };
    if !number.is_finite() {
        return None;
    }
    if double.is_some_and(|value| value == 0.0 && value.is_sign_negative()) {
        return Some("-0".to_owned());
    }
    let whole = number as i64;
    Some(if number == whole as f64 {
        whole.to_string()
    } else {
        text
    })
}

pub(crate) fn json_quote(value: &str) -> String {
    let mut encoded = String::from("\"");

    for character in value.chars() {
        match character {
            '"' => encoded.push_str("\\\""),
            '\\' => encoded.push_str("\\\\"),
            '\n' => encoded.push_str("\\n"),
            '\r' => encoded.push_str("\\r"),
            '\t' => encoded.push_str("\\t"),
            _ => encoded.push(character),
        }
    }

    encoded.push('"');
    encoded
}
