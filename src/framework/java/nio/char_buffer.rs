use std::cell::RefCell;
use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::state::{NioArrayBacking, NioBuffer, NioBufferKind};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: libcore CharBuffer.java#CharBuffer, allocate, wrap, get, put, array, arrayOffset, hasArray, toString, length, charAt
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/nio/CharBuffer;",
    superclass: Some("Ljava/nio/Buffer;"),
    interfaces: &["Ljava/lang/Comparable;", "Ljava/lang/CharSequence;"],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "allocate",
            proto: "(I)Ljava/nio/CharBuffer;",
            handler: char_buffer_allocate,
        },
        MethodSpec {
            name: "wrap",
            proto: "([C)Ljava/nio/CharBuffer;",
            handler: char_buffer_wrap,
        },
        MethodSpec {
            name: "wrap",
            proto: "([CII)Ljava/nio/CharBuffer;",
            handler: char_buffer_wrap_range,
        },
        MethodSpec {
            name: "wrap",
            proto: "(Ljava/lang/CharSequence;)Ljava/nio/CharBuffer;",
            handler: char_buffer_wrap_text,
        },
        MethodSpec {
            name: "wrap",
            proto: "(Ljava/lang/CharSequence;II)Ljava/nio/CharBuffer;",
            handler: char_buffer_wrap_text,
        },
        MethodSpec {
            name: "slice",
            proto: "()Ljava/nio/CharBuffer;",
            handler: char_buffer_slice,
        },
        MethodSpec {
            name: "duplicate",
            proto: "()Ljava/nio/CharBuffer;",
            handler: char_buffer_duplicate,
        },
        MethodSpec {
            name: "get",
            proto: "()C",
            handler: char_buffer_get,
        },
        MethodSpec {
            name: "get",
            proto: "(I)C",
            handler: char_buffer_get_at,
        },
        MethodSpec {
            name: "get",
            proto: "([C)Ljava/nio/CharBuffer;",
            handler: char_buffer_get_array,
        },
        MethodSpec {
            name: "get",
            proto: "([CII)Ljava/nio/CharBuffer;",
            handler: char_buffer_get_array_range,
        },
        MethodSpec {
            name: "put",
            proto: "(C)Ljava/nio/CharBuffer;",
            handler: char_buffer_put,
        },
        MethodSpec {
            name: "put",
            proto: "(IC)Ljava/nio/CharBuffer;",
            handler: char_buffer_put_at,
        },
        MethodSpec {
            name: "put",
            proto: "([C)Ljava/nio/CharBuffer;",
            handler: char_buffer_put_array,
        },
        MethodSpec {
            name: "put",
            proto: "([CII)Ljava/nio/CharBuffer;",
            handler: char_buffer_put_array_range,
        },
        MethodSpec {
            name: "put",
            proto: "(Ljava/lang/String;)Ljava/nio/CharBuffer;",
            handler: char_buffer_put_string,
        },
        // cite: libcore CharBuffer.java#put, compact
        MethodSpec {
            name: "put",
            proto: "(Ljava/nio/CharBuffer;)Ljava/nio/CharBuffer;",
            handler: char_buffer_put_buffer,
        },
        MethodSpec {
            name: "compact",
            proto: "()Ljava/nio/CharBuffer;",
            handler: char_buffer_compact,
        },
        MethodSpec {
            name: "array",
            proto: "()[C",
            handler: char_buffer_array,
        },
        MethodSpec {
            name: "arrayOffset",
            proto: "()I",
            handler: char_buffer_array_offset,
        },
        MethodSpec {
            name: "toString",
            proto: "()Ljava/lang/String;",
            handler: char_buffer_to_string,
        },
        MethodSpec {
            name: "length",
            proto: "()I",
            handler: char_buffer_length,
        },
        MethodSpec {
            name: "charAt",
            proto: "(I)C",
            handler: char_buffer_char_at,
        },
    ],
}];

struct CharStore {
    backing: Option<NioArrayBacking>,
    storage: Rc<RefCell<Vec<u8>>>,
    byte_offset: usize,
}

impl CharStore {
    fn of(call: &FrameworkCall<'_>, key: &str) -> Option<Self> {
        let nio = call.nio();
        let buffer = nio.buffers.get(key)?;
        if buffer.kind != NioBufferKind::Char {
            return None;
        }
        Some(Self {
            backing: buffer.array_backing.clone(),
            storage: Rc::clone(&buffer.storage),
            byte_offset: buffer.byte_offset,
        })
    }

    fn load(&self, call: &FrameworkCall<'_>, index: usize) -> u16 {
        match &self.backing {
            Some(backing) => match call.vm().array_get(&backing.array, backing.offset + index) {
                Some(DexValue::Int(unit)) => unit as u16,
                _ => 0,
            },
            None => {
                let storage = self.storage.borrow();
                let start = self.byte_offset + index * 2;
                match storage.get(start..start + 2) {
                    Some(bytes) => u16::from_le_bytes([bytes[0], bytes[1]]),
                    None => 0,
                }
            }
        }
    }

    fn store(&self, call: &FrameworkCall<'_>, index: usize, unit: u16) {
        match &self.backing {
            Some(backing) => {
                call.vm().array_set(
                    &backing.array,
                    backing.offset + index,
                    DexValue::Int(i32::from(unit)),
                );
            }
            None => {
                let mut storage = self.storage.borrow_mut();
                let start = self.byte_offset + index * 2;
                if let Some(bytes) = storage.get_mut(start..start + 2) {
                    bytes.copy_from_slice(&unit.to_le_bytes());
                }
            }
        }
    }
}

fn throw_class(call: &FrameworkCall<'_>, descriptor: &str) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object(descriptor))
}

fn throw_ioobe(call: &FrameworkCall<'_>) -> DexExecutionResult {
    throw_class(call, "Ljava/lang/IndexOutOfBoundsException;")
}

// cite: libcore BufferUnderflowException.java#BufferUnderflowException
fn throw_underflow(call: &FrameworkCall<'_>) -> DexExecutionResult {
    throw_class(call, "Ljava/nio/BufferUnderflowException;")
}

// cite: libcore BufferOverflowException.java#BufferOverflowException
fn throw_overflow(call: &FrameworkCall<'_>) -> DexExecutionResult {
    throw_class(call, "Ljava/nio/BufferOverflowException;")
}

fn alloc_char_buffer(call: &FrameworkCall<'_>, buffer: NioBuffer) -> DexValue {
    let object = call.alloc_object("Ljava/nio/CharBuffer;");
    let key = call.value_identity_key(&object);
    call.nio_mut().buffers.insert(key, buffer);
    object
}

fn view(call: &FrameworkCall<'_>, key: &str) -> Option<(usize, usize, usize)> {
    let nio = call.nio();
    let buffer = nio.buffers.get(key)?;
    Some((buffer.position, buffer.limit, buffer.capacity))
}

fn advance(call: &FrameworkCall<'_>, key: &str, count: usize) {
    if let Some(buffer) = call.nio_mut().buffers.get_mut(key) {
        buffer.position += count;
    }
}

pub(super) fn append_units(call: &FrameworkCall<'_>, key: &str, units: &[u16]) -> bool {
    let Some(store) = CharStore::of(call, key) else {
        return false;
    };
    let Some((position, limit, _)) = view(call, key) else {
        return false;
    };
    if position + units.len() > limit {
        return false;
    }
    for (offset, unit) in units.iter().enumerate() {
        store.store(call, position + offset, *unit);
    }
    advance(call, key, units.len());
    true
}

pub(super) fn remaining_units(call: &FrameworkCall<'_>, key: &str) -> Option<usize> {
    let (position, limit, _) = view(call, key)?;
    Some(limit.saturating_sub(position))
}

fn char_buffer_allocate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(capacity)]) = call.args() else {
        return Ok(None);
    };
    let Some(array) = call.vm().allocate_array("[C".to_owned(), *capacity) else {
        return Ok(Some(throw_class(
            call,
            "Ljava/lang/IllegalArgumentException;",
        )));
    };
    let mut buffer = NioBuffer::allocate(NioBufferKind::Char, *capacity as usize, false);
    buffer.little_endian = true;
    buffer.array_backing = Some(NioArrayBacking { array, offset: 0 });
    let object = alloc_char_buffer(call, buffer);
    Ok(Some(DexExecutionResult::Value(object)))
}

fn wrap_array(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(array_length) = call.vm().array_len(array) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > array_length {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut buffer = NioBuffer::allocate(NioBufferKind::Char, 0, false);
    buffer.little_endian = true;
    buffer.capacity = array_length;
    buffer.position = offset;
    buffer.limit = offset + length;
    buffer.array_backing = Some(NioArrayBacking {
        array: array.clone(),
        offset: 0,
    });
    let object = alloc_char_buffer(call, buffer);
    Ok(Some(DexExecutionResult::Value(object)))
}

fn char_buffer_wrap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(array) else {
        return Ok(None);
    };
    wrap_array(call, array, 0, length)
}

fn char_buffer_wrap_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    wrap_array(call, array, offset, length)
}

// cite: libcore CharBuffer.java#wrap
fn char_buffer_wrap_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([text, range @ ..]) = call.args() else {
        return Ok(None);
    };
    let text = call.vm().string_value_of_object(text, call.depth())?;
    let units: Vec<DexValue> = text
        .encode_utf16()
        .map(|unit| DexValue::Int(unit.into()))
        .collect();
    let (start, end) = match range {
        [DexValue::Int(start), DexValue::Int(end)] => (*start, *end),
        _ => (0, units.len() as i32),
    };
    if start < 0 || end < start {
        return Ok(Some(throw_ioobe(call)));
    }
    let array = call.alloc_filled_array("[C", units);
    wrap_array(call, &array, start as usize, (end - start) as usize)
}

// cite: libcore CharBuffer.java#slice
fn char_buffer_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let slice = {
        let nio = call.nio();
        let Some(parent) = nio.buffers.get(&key) else {
            return Ok(None);
        };
        if parent.kind != NioBufferKind::Char {
            return Ok(None);
        }
        let capacity = parent.remaining();
        NioBuffer {
            storage: Rc::clone(&parent.storage),
            byte_offset: parent.byte_offset + parent.position * 2,
            capacity,
            position: 0,
            limit: capacity,
            mark: None,
            little_endian: true,
            direct: parent.direct,
            read_only: false,
            view: false,
            kind: NioBufferKind::Char,
            array_backing: parent
                .array_backing
                .as_ref()
                .map(|backing| NioArrayBacking {
                    array: backing.array.clone(),
                    offset: backing.offset + parent.position,
                }),
        }
    };
    let object = alloc_char_buffer(call, slice);
    Ok(Some(DexExecutionResult::Value(object)))
}

// cite: libcore CharBuffer.java#duplicate
fn char_buffer_duplicate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(copy) = call.nio().buffers.get(&key).cloned() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(alloc_char_buffer(
        call, copy,
    ))))
}

fn char_buffer_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let (Some(store), Some((position, limit, _))) = (CharStore::of(call, &key), view(call, &key))
    else {
        return Ok(None);
    };
    if position >= limit {
        return Ok(Some(throw_underflow(call)));
    }
    let unit = store.load(call, position);
    advance(call, &key, 1);
    Ok(Some(DexExecutionResult::Int(i32::from(unit))))
}

fn char_buffer_get_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let (Some(store), Some((_, limit, _))) = (CharStore::of(call, &key), view(call, &key)) else {
        return Ok(None);
    };
    match usize::try_from(*index) {
        Ok(index) if index < limit => Ok(Some(DexExecutionResult::Int(i32::from(
            store.load(call, index),
        )))),
        _ => Ok(Some(throw_ioobe(call))),
    }
}

fn get_into_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    destination: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    let (Some(store), Some((position, limit, _))) = (CharStore::of(call, &key), view(call, &key))
    else {
        return Ok(None);
    };
    let Some(destination_length) = call.vm().array_len(destination) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > destination_length {
        return Ok(Some(throw_ioobe(call)));
    }
    if length > limit.saturating_sub(position) {
        return Ok(Some(throw_underflow(call)));
    }
    for index in 0..length {
        let unit = store.load(call, position + index);
        call.vm()
            .array_set(destination, offset + index, DexValue::Int(i32::from(unit)));
    }
    advance(call, &key, length);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn char_buffer_get_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, destination]) = call.args() else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(destination) else {
        return Ok(None);
    };
    get_into_array(call, receiver, destination, 0, length)
}

fn char_buffer_get_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, destination, DexValue::Int(offset), DexValue::Int(length)]) = call.args()
    else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    get_into_array(call, receiver, destination, offset, length)
}

fn char_buffer_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if CharStore::of(call, &key).is_none() {
        return Ok(None);
    }
    if !append_units(call, &key, &[*value as u16]) {
        return Ok(Some(throw_overflow(call)));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn char_buffer_put_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let (Some(store), Some((_, limit, _))) = (CharStore::of(call, &key), view(call, &key)) else {
        return Ok(None);
    };
    match usize::try_from(*index) {
        Ok(index) if index < limit => {
            store.store(call, index, *value as u16);
            Ok(Some(DexExecutionResult::Value(receiver.clone())))
        }
        _ => Ok(Some(throw_ioobe(call))),
    }
}

fn put_from_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    source: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    if CharStore::of(call, &key).is_none() {
        return Ok(None);
    }
    let Some(source_length) = call.vm().array_len(source) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > source_length {
        return Ok(Some(throw_ioobe(call)));
    }
    let units: Vec<u16> = (offset..offset + length)
        .map(|index| match call.vm().array_get(source, index) {
            Some(DexValue::Int(unit)) => unit as u16,
            _ => 0,
        })
        .collect();
    if !append_units(call, &key, &units) {
        return Ok(Some(throw_overflow(call)));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn char_buffer_put_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, source]) = call.args() else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(source) else {
        return Ok(None);
    };
    put_from_array(call, receiver, source, 0, length)
}

fn char_buffer_put_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, source, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    put_from_array(call, receiver, source, offset, length)
}

fn char_buffer_put_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, text]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if CharStore::of(call, &key).is_none() {
        return Ok(None);
    }
    let Some(text) = call.vm().string_text(text) else {
        return Ok(None);
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    if !append_units(call, &key, &units) {
        return Ok(Some(throw_overflow(call)));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore CharBuffer.java#put
fn char_buffer_put_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, source]) = call.args() else {
        return Ok(None);
    };
    let source_key = call.value_identity_key(source);
    let key = call.value_identity_key(receiver);
    if key == source_key {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "The source buffer is this buffer",
        )));
    }
    let (Some(units), Some(_)) = (
        remaining_unit_values(call, &source_key),
        CharStore::of(call, &key),
    ) else {
        return Ok(None);
    };
    if !append_units(call, &key, &units) {
        return Ok(Some(throw_overflow(call)));
    }
    consume_units(call, &source_key, units.len());
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore CharBuffer.java#compact
fn char_buffer_compact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let (Some(store), Some(units)) = (CharStore::of(call, &key), remaining_unit_values(call, &key))
    else {
        return Ok(None);
    };
    for (index, unit) in units.iter().enumerate() {
        store.store(call, index, *unit);
    }
    if let Some(buffer) = call.nio_mut().buffers.get_mut(&key) {
        buffer.position = units.len();
        buffer.limit = buffer.capacity;
        buffer.mark = None;
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn char_buffer_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(store) = CharStore::of(call, &key) else {
        return Ok(None);
    };
    if let Some(backing) = &store.backing {
        return Ok(Some(DexExecutionResult::Value(backing.array.clone())));
    }
    let Some((_, _, capacity)) = view(call, &key) else {
        return Ok(None);
    };
    let elements = (0..capacity)
        .map(|index| DexValue::Int(i32::from(store.load(call, index))))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[C", elements),
    )))
}

fn char_buffer_array_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(store) = CharStore::of(call, &key) else {
        return Ok(None);
    };
    let offset = store.backing.as_ref().map_or(0, |backing| backing.offset);
    Ok(Some(DexExecutionResult::Int(offset as i32)))
}

fn remaining_text(call: &FrameworkCall<'_>, receiver: &DexValue) -> Option<String> {
    let key = call.value_identity_key(receiver);
    let store = CharStore::of(call, &key)?;
    let (position, limit, _) = view(call, &key)?;
    let units: Vec<u16> = (position..limit)
        .map(|index| store.load(call, index))
        .collect();
    Some(String::from_utf16_lossy(&units))
}

fn char_buffer_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let Some(text) = remaining_text(call, receiver) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text,
    )))))
}

fn char_buffer_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(remaining) = remaining_units(call, &key) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(remaining as i32)))
}

fn char_buffer_char_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let (Some(store), Some((position, limit, _))) = (CharStore::of(call, &key), view(call, &key))
    else {
        return Ok(None);
    };
    match usize::try_from(*index) {
        Ok(index) if position + index < limit => Ok(Some(DexExecutionResult::Int(i32::from(
            store.load(call, position + index),
        )))),
        _ => Ok(Some(throw_ioobe(call))),
    }
}

pub(super) fn remaining_unit_values(call: &FrameworkCall<'_>, key: &str) -> Option<Vec<u16>> {
    let store = CharStore::of(call, key)?;
    let (position, limit, _) = view(call, key)?;
    Some(
        (position..limit)
            .map(|index| store.load(call, index))
            .collect(),
    )
}

pub(super) fn consume_units(call: &FrameworkCall<'_>, key: &str, count: usize) {
    advance(call, key, count);
}
