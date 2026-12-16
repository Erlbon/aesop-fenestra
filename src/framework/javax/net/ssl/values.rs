use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::FrameworkCall;

pub(crate) const STRING: &str = "Ljava/lang/String;";
pub(crate) const STRING_ARRAY: &str = "[Ljava/lang/String;";

pub(crate) fn field(class_descriptor: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn boolean(value: bool) -> Option<DexExecutionResult> {
    Some(DexExecutionResult::Int(i32::from(value)))
}

pub(crate) fn is_null_reference(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

pub(crate) fn string_value(text: &str) -> DexValue {
    DexValue::String(Rc::from(text))
}

pub(crate) fn text_of(call: &FrameworkCall<'_>, value: &DexValue) -> Option<String> {
    call.vm().string_text(value)
}

pub(crate) fn string_array(call: &FrameworkCall<'_>, items: &[String]) -> DexValue {
    let values = items.iter().map(|item| string_value(item)).collect();
    call.vm()
        .allocate_filled_array(STRING_ARRAY.to_owned(), values)
}

pub(crate) fn read_string_array(call: &FrameworkCall<'_>, array: &DexValue) -> Option<Vec<String>> {
    let values = call.vm().array_to_vec(array)?;
    let mut items = Vec::with_capacity(values.len());
    for value in &values {
        items.push(text_of(call, value)?);
    }
    Some(items)
}

pub(crate) fn byte_array(call: &FrameworkCall<'_>, bytes: &[u8]) -> DexValue {
    let values = bytes
        .iter()
        .map(|byte| DexValue::Int(i32::from(*byte as i8)))
        .collect();
    call.vm().allocate_filled_array("[B".to_owned(), values)
}

pub(crate) fn read_byte_array(call: &FrameworkCall<'_>, array: &DexValue) -> Option<Vec<u8>> {
    let values = call.vm().array_to_vec(array)?;
    let mut bytes = Vec::with_capacity(values.len());
    for value in &values {
        match value {
            DexValue::Int(byte) => bytes.push(*byte as u8),
            _ => return None,
        }
    }
    Some(bytes)
}

pub(crate) fn array_list(call: &FrameworkCall<'_>, items: Vec<DexValue>) -> DexValue {
    let list = call.alloc_object("Ljava/util/ArrayList;");
    call.collections_mut()
        .list_entries
        .insert_value(&list, items);
    list
}
