use std::collections::HashMap;
use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexObjectRef, DexValue, ObjectClassView};

use crate::collection_check::{assert_not_collected, record_collected};
use crate::dex_interpreter::numbers_in_interned_text;
use crate::framework::helpers::map_identity_key;
use crate::framework::reachability::{numbers_in_text, Holds, Marks, Pass};

pub(crate) use crate::vm_abi::{
    array_layout, object_generation, object_number, object_slot, JitFieldCacheSlot, JitHeapView,
    JitInvokeCacheSlot, JitInvokeCacheTarget, JitObjectHeader, ARRAY_KIND_BYTE, ARRAY_KIND_INT,
    ARRAY_KIND_LONG, ARRAY_KIND_OBJECT, CLASS_LAYOUT_MASK, DIRECT_INVOKE_MAX_ARGS,
    INVOKE_CACHE_DIRECT, INVOKE_CACHE_EMPTY, INVOKE_CACHE_FAST_BUILTIN, INVOKE_CACHE_NOOP_VOID,
    INVOKE_CACHE_NULL_ASSERT, VACANT_SLOT_GENERATION,
};

pub(in crate::dex_run) const FIELD_TAG_UNSET: u8 = 0;
pub(in crate::dex_run) const FIELD_TAG_NULL: u8 = 1;
pub(in crate::dex_run) const FIELD_TAG_INT: u8 = 2;
pub(in crate::dex_run) const FIELD_TAG_LONG: u8 = 3;
pub(in crate::dex_run) const FIELD_TAG_FLOAT: u8 = 4;
pub(in crate::dex_run) const FIELD_TAG_STRING: u8 = 5;
pub(in crate::dex_run) const FIELD_TAG_REFERENCE: u8 = 6;
pub(in crate::dex_run) const FIELD_TAG_OBJECT: u8 = 7;
pub(in crate::dex_run) const FIELD_TAG_BOXED_OBJECT: u8 = 8;
pub(in crate::dex_run) const FIELD_TAG_BOXED_STRING: u8 = 9;
pub(in crate::dex_run) const FIELD_TAG_BOXED_REFERENCE: u8 = 10;

pub(in crate::dex_run) const OBJECT_BYTES: usize = size_of::<Option<ObjectData>>()
    + size_of::<u32>()
    + size_of::<JitObjectHeader>()
    + size_of::<Option<Rc<str>>>()
    + size_of::<Option<Box<RuntimeArray>>>();
const FIELD_BYTES: usize = size_of::<u8>() + size_of::<u64>();

fn held_in_slots(tags: &[u8], words: &[u64], boxed: &[Option<Rc<str>>], numbers: &mut Vec<u64>) {
    for (index, tag) in tags.iter().enumerate() {
        match *tag {
            FIELD_TAG_OBJECT | FIELD_TAG_BOXED_OBJECT => numbers.push(words[index]),
            FIELD_TAG_STRING | FIELD_TAG_REFERENCE => {
                numbers_in_interned_text(words[index], numbers);
            }
            FIELD_TAG_BOXED_STRING | FIELD_TAG_BOXED_REFERENCE => {
                if let Some(Some(text)) = boxed.get(index) {
                    numbers_in_text(text, numbers);
                }
            }
            _ => {}
        }
    }
}

impl Holds for RuntimeArray {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::Byte(_) | Self::Int(_) | Self::Long(_) => {}
            Self::Object {
                tags,
                words,
                boxed,
                object_classes: _,
            } => held_in_slots(tags, words, boxed, numbers),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum RuntimeArray {
    Byte(Vec<i8>),
    Int(Vec<i32>),
    Long(Vec<i64>),
    Object {
        tags: Vec<u8>,
        words: Vec<u64>,
        boxed: Vec<Option<Rc<str>>>,
        object_classes: *const ObjectClassView,
    },
}

impl PartialEq for RuntimeArray {
    fn eq(&self, other: &Self) -> bool {
        self.equals(other)
    }
}

#[inline]
fn decode_array_slot(
    tags: &[u8],
    words: &[u64],
    boxed: &[Option<Rc<str>>],
    object_classes: *const ObjectClassView,
    index: usize,
) -> Option<DexValue> {
    let tag = *tags.get(index)?;
    let word = *words.get(index)?;
    match tag {
        FIELD_TAG_UNSET => Some(DexValue::Uninitialized),
        FIELD_TAG_NULL => Some(DexValue::Null),
        FIELD_TAG_INT => Some(DexValue::Int(word as u32 as i32)),
        FIELD_TAG_LONG => Some(DexValue::Long(word as i64)),
        FIELD_TAG_FLOAT => Some(DexValue::Float(f32::from_bits(word as u32))),
        FIELD_TAG_STRING => Some(DexValue::String(
            crate::dex_interpreter::lookup_interned_str_rc(word)?,
        )),
        FIELD_TAG_BOXED_STRING => Some(DexValue::String(boxed.get(index)?.as_ref()?.clone())),
        FIELD_TAG_REFERENCE => Some(DexValue::Reference(
            crate::dex_interpreter::lookup_interned_str_rc(word)?,
        )),
        FIELD_TAG_BOXED_REFERENCE => Some(DexValue::Reference(boxed.get(index)?.as_ref()?.clone())),
        FIELD_TAG_OBJECT => {
            let class_descriptor =
                crate::dex_interpreter::lookup_object_class_from_view(object_classes, word)?;
            Some(DexValue::Object(DexObjectRef {
                id: word,
                class_descriptor,
            }))
        }
        FIELD_TAG_BOXED_OBJECT => Some(DexValue::Object(DexObjectRef {
            id: word,
            class_descriptor: boxed.get(index)?.as_ref()?.clone(),
        })),
        _ => None,
    }
}

#[inline]
fn encode_array_slot(
    tags: &mut [u8],
    words: &mut [u64],
    boxed: &mut Vec<Option<Rc<str>>>,
    object_classes: *const ObjectClassView,
    index: usize,
    value: DexValue,
) {
    match value {
        DexValue::Uninitialized => {
            tags[index] = FIELD_TAG_UNSET;
            words[index] = 0;
            if let Some(entry) = boxed.get_mut(index) {
                *entry = None;
            }
        }
        DexValue::Null => {
            tags[index] = FIELD_TAG_NULL;
            words[index] = 0;
            if let Some(entry) = boxed.get_mut(index) {
                *entry = None;
            }
        }
        DexValue::Int(v) => {
            tags[index] = FIELD_TAG_INT;
            words[index] = u64::from(v as u32);
            if let Some(entry) = boxed.get_mut(index) {
                *entry = None;
            }
        }
        DexValue::Long(v) => {
            tags[index] = FIELD_TAG_LONG;
            words[index] = v as u64;
            if let Some(entry) = boxed.get_mut(index) {
                *entry = None;
            }
        }
        DexValue::Float(v) => {
            tags[index] = FIELD_TAG_FLOAT;
            words[index] = u64::from(v.to_bits());
            if let Some(entry) = boxed.get_mut(index) {
                *entry = None;
            }
        }
        DexValue::String(s) => {
            let handle = crate::dex_interpreter::intern_str(&s);
            if handle != 0 {
                tags[index] = FIELD_TAG_STRING;
                words[index] = handle;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
            } else {
                if boxed.len() <= index {
                    boxed.resize_with(index + 1, || None);
                }
                tags[index] = FIELD_TAG_BOXED_STRING;
                words[index] = 0;
                boxed[index] = Some(s);
            }
        }
        DexValue::Reference(r) => {
            let handle = crate::dex_interpreter::intern_str(&r);
            if handle != 0 {
                tags[index] = FIELD_TAG_REFERENCE;
                words[index] = handle;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
            } else {
                if boxed.len() <= index {
                    boxed.resize_with(index + 1, || None);
                }
                tags[index] = FIELD_TAG_BOXED_REFERENCE;
                words[index] = 0;
                boxed[index] = Some(r);
            }
        }
        DexValue::Object(obj) => {
            if crate::dex_interpreter::is_registered_object_class_in_view(
                object_classes,
                obj.id,
                &obj.class_descriptor,
            ) {
                tags[index] = FIELD_TAG_OBJECT;
                words[index] = obj.id;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
            } else {
                if boxed.len() <= index {
                    boxed.resize_with(index + 1, || None);
                }
                tags[index] = FIELD_TAG_BOXED_OBJECT;
                words[index] = obj.id;
                boxed[index] = Some(obj.class_descriptor);
            }
        }
    }
}

impl RuntimeArray {
    fn object_from_values(values: Vec<DexValue>, object_classes: *const ObjectClassView) -> Self {
        let len = values.len();
        let mut tags = vec![FIELD_TAG_NULL; len];
        let mut words = vec![0u64; len];
        let mut boxed = Vec::new();
        for (index, value) in values.into_iter().enumerate() {
            encode_array_slot(
                &mut tags,
                &mut words,
                &mut boxed,
                object_classes,
                index,
                value,
            );
        }
        Self::Object {
            tags,
            words,
            boxed,
            object_classes,
        }
    }

    pub(in crate::dex_run) fn from_descriptor_and_size(descriptor: &str, size: usize) -> Self {
        match descriptor {
            "[B" => Self::Byte(vec![0; size]),
            "[Z" | "[C" | "[S" | "[I" | "[F" => Self::Int(vec![0; size]),
            "[J" | "[D" => Self::Long(vec![0; size]),
            _ => match super::bootstrap_fields::default_array_value(descriptor) {
                DexValue::Null => Self::Object {
                    tags: vec![FIELD_TAG_NULL; size],
                    words: vec![0; size],
                    boxed: Vec::new(),
                    object_classes: std::ptr::null(),
                },
                DexValue::Float(v) => Self::Object {
                    tags: vec![FIELD_TAG_FLOAT; size],
                    words: vec![u64::from(v.to_bits()); size],
                    boxed: Vec::new(),
                    object_classes: std::ptr::null(),
                },
                DexValue::Long(v) => Self::Object {
                    tags: vec![FIELD_TAG_LONG; size],
                    words: vec![v as u64; size],
                    boxed: Vec::new(),
                    object_classes: std::ptr::null(),
                },
                DexValue::Int(v) => Self::Object {
                    tags: vec![FIELD_TAG_INT; size],
                    words: vec![u64::from(v as u32); size],
                    boxed: Vec::new(),
                    object_classes: std::ptr::null(),
                },
                other => Self::object_from_values(vec![other; size], std::ptr::null()),
            },
        }
    }

    pub(in crate::dex_run) fn from_descriptor_and_values(
        descriptor: &str,
        values: Vec<DexValue>,
    ) -> Self {
        match descriptor {
            "[B" => {
                if values.iter().all(|v| matches!(v, DexValue::Int(_))) {
                    let bytes = values
                        .into_iter()
                        .map(|v| match v {
                            DexValue::Int(i) => i as i8,
                            _ => unreachable!(),
                        })
                        .collect();
                    Self::Byte(bytes)
                } else {
                    Self::object_from_values(values, std::ptr::null())
                }
            }
            "[Z" | "[C" | "[S" | "[I" | "[F" => {
                if values
                    .iter()
                    .all(|v| matches!(v, DexValue::Int(_) | DexValue::Float(_)))
                {
                    let ints = values
                        .into_iter()
                        .map(|v| match v {
                            DexValue::Int(i) => i,
                            DexValue::Float(f) => f.to_bits() as i32,
                            _ => unreachable!(),
                        })
                        .collect();
                    Self::Int(ints)
                } else {
                    Self::object_from_values(values, std::ptr::null())
                }
            }
            "[J" | "[D" => {
                if values.iter().all(|v| matches!(v, DexValue::Long(_))) {
                    let longs = values
                        .into_iter()
                        .map(|v| match v {
                            DexValue::Long(l) => l,
                            _ => unreachable!(),
                        })
                        .collect();
                    Self::Long(longs)
                } else {
                    Self::object_from_values(values, std::ptr::null())
                }
            }
            _ => Self::object_from_values(values, std::ptr::null()),
        }
    }

    pub(in crate::dex_run) fn attach_object_classes(&mut self, view: *const ObjectClassView) {
        let Self::Object {
            tags,
            words,
            boxed,
            object_classes,
        } = self
        else {
            return;
        };
        *object_classes = view;
        if view.is_null() || boxed.is_empty() {
            return;
        }
        for index in 0..tags.len() {
            if tags[index] == FIELD_TAG_BOXED_OBJECT {
                if let Some(Some(desc)) = boxed.get(index) {
                    if crate::dex_interpreter::is_registered_object_class_in_view(
                        view,
                        words[index],
                        desc,
                    ) {
                        tags[index] = FIELD_TAG_OBJECT;
                        boxed[index] = None;
                    }
                }
            }
        }
    }

    #[inline]
    pub(in crate::dex_run) fn len(&self) -> usize {
        match self {
            Self::Byte(v) => v.len(),
            Self::Int(v) => v.len(),
            Self::Long(v) => v.len(),
            Self::Object { tags, .. } => tags.len(),
        }
    }

    fn byte_len(&self) -> usize {
        match self {
            Self::Byte(v) => v.len(),
            Self::Int(v) => v.len() * size_of::<i32>(),
            Self::Long(v) => v.len() * size_of::<i64>(),
            Self::Object { tags, .. } => tags.len() * (size_of::<u8>() + size_of::<u64>()),
        }
    }

    #[inline]
    pub(in crate::dex_run) fn get_value(&self, index: usize) -> Option<DexValue> {
        match self {
            Self::Byte(v) => v.get(index).map(|byte| DexValue::Int(i32::from(*byte))),
            Self::Int(v) => v.get(index).copied().map(DexValue::Int),
            Self::Long(v) => v.get(index).copied().map(DexValue::Long),
            Self::Object {
                tags,
                words,
                boxed,
                object_classes,
            } => decode_array_slot(tags, words, boxed, *object_classes, index),
        }
    }

    #[inline]
    pub(in crate::dex_run) fn get_tag_word(&self, index: usize) -> Option<(u8, u64)> {
        match self {
            Self::Object { tags, words, .. } => Some((*tags.get(index)?, *words.get(index)?)),
            _ => None,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn get_int(&self, index: usize) -> Option<i32> {
        match self {
            Self::Byte(v) => v.get(index).copied().map(i32::from),
            Self::Int(v) => v.get(index).copied(),
            Self::Object { tags, words, .. } => {
                if *tags.get(index)? == FIELD_TAG_INT {
                    Some(*words.get(index)? as u32 as i32)
                } else {
                    None
                }
            }
            Self::Long(_) => None,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn get_long(&self, index: usize) -> Option<i64> {
        match self {
            Self::Long(v) => v.get(index).copied(),
            Self::Object { tags, words, .. } => {
                if *tags.get(index)? == FIELD_TAG_LONG {
                    Some(*words.get(index)? as i64)
                } else {
                    None
                }
            }
            Self::Byte(_) | Self::Int(_) => None,
        }
    }

    // cite: art interpreter_switch_impl-inl.h#APUT_BYTE, HandleAPut
    // cite: art array.h#ByteArray
    #[inline]
    pub(in crate::dex_run) fn set_int(&mut self, index: usize, value: i32) -> bool {
        match self {
            Self::Byte(v) => match v.get_mut(index) {
                Some(slot) => {
                    *slot = value as i8;
                    true
                }
                None => false,
            },
            Self::Int(v) => match v.get_mut(index) {
                Some(slot) => {
                    *slot = value;
                    true
                }
                None => false,
            },
            Self::Object {
                tags, words, boxed, ..
            } => {
                if index >= tags.len() {
                    return false;
                }
                tags[index] = FIELD_TAG_INT;
                words[index] = u64::from(value as u32);
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
                true
            }
            Self::Long(_) => false,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn set_long(&mut self, index: usize, value: i64) -> bool {
        match self {
            Self::Long(v) => match v.get_mut(index) {
                Some(slot) => {
                    *slot = value;
                    true
                }
                None => false,
            },
            Self::Object {
                tags, words, boxed, ..
            } => {
                if index >= tags.len() {
                    return false;
                }
                tags[index] = FIELD_TAG_LONG;
                words[index] = value as u64;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
                true
            }
            Self::Byte(_) | Self::Int(_) => false,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn set_object_id(&mut self, index: usize, object_id: u64) -> bool {
        match self {
            Self::Object {
                tags, words, boxed, ..
            } => {
                if index >= tags.len() {
                    return false;
                }
                tags[index] = FIELD_TAG_OBJECT;
                words[index] = object_id;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
                true
            }
            _ => false,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn set_null(&mut self, index: usize) -> bool {
        match self {
            Self::Object {
                tags, words, boxed, ..
            } => {
                if index >= tags.len() {
                    return false;
                }
                tags[index] = FIELD_TAG_NULL;
                words[index] = 0;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
                true
            }
            _ => false,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn set_unboxed_tag_word(
        &mut self,
        index: usize,
        tag: u8,
        word: u64,
    ) -> bool {
        match self {
            Self::Object {
                tags, words, boxed, ..
            } => {
                if index >= tags.len() {
                    return false;
                }
                tags[index] = tag;
                words[index] = word;
                if let Some(entry) = boxed.get_mut(index) {
                    *entry = None;
                }
                true
            }
            _ => false,
        }
    }

    pub(in crate::dex_run) fn set_value(&mut self, index: usize, value: DexValue) -> Option<bool> {
        if index >= self.len() {
            return None;
        }
        match (self, value) {
            (array @ (Self::Byte(_) | Self::Int(_)), DexValue::Int(i)) => {
                array.set_int(index, i);
                Some(false)
            }
            (Self::Long(v), DexValue::Long(l)) => {
                v[index] = l;
                Some(false)
            }
            (
                Self::Object {
                    tags,
                    words,
                    boxed,
                    object_classes,
                },
                value,
            ) => {
                encode_array_slot(tags, words, boxed, *object_classes, index, value);
                Some(false)
            }
            (array, value) => {
                let mut boxed = array.to_dex_values();
                boxed[index] = value;
                *array = Self::object_from_values(boxed, std::ptr::null());
                Some(true)
            }
        }
    }

    pub(in crate::dex_run) fn copy_within(&mut self, src: std::ops::Range<usize>, dst: usize) {
        let count = src.end.saturating_sub(src.start);
        if count == 0 || src.start == dst {
            return;
        }
        match self {
            Self::Byte(v) => v.copy_within(src, dst),
            Self::Int(v) => v.copy_within(src, dst),
            Self::Long(v) => v.copy_within(src, dst),
            Self::Object {
                tags, words, boxed, ..
            } => {
                tags.copy_within(src.clone(), dst);
                words.copy_within(src.clone(), dst);
                if !boxed.is_empty() {
                    if dst < src.start {
                        for off in 0..count {
                            let val = boxed.get(src.start + off).and_then(Clone::clone);
                            if val.is_some() && boxed.len() <= dst + off {
                                boxed.resize_with(dst + off + 1, || None);
                            }
                            if let Some(slot) = boxed.get_mut(dst + off) {
                                *slot = val;
                            }
                        }
                    } else {
                        for off in (0..count).rev() {
                            let val = boxed.get(src.start + off).and_then(Clone::clone);
                            if val.is_some() && boxed.len() <= dst + off {
                                boxed.resize_with(dst + off + 1, || None);
                            }
                            if let Some(slot) = boxed.get_mut(dst + off) {
                                *slot = val;
                            }
                        }
                    }
                }
            }
        }
    }

    pub(in crate::dex_run) fn fill_int_range(&mut self, range: std::ops::Range<usize>, value: i32) {
        match self {
            Self::Byte(v) => v[range].fill(value as i8),
            Self::Int(v) => v[range].fill(value),
            Self::Object {
                tags, words, boxed, ..
            } => {
                tags[range.clone()].fill(FIELD_TAG_INT);
                words[range.clone()].fill(u64::from(value as u32));
                if !boxed.is_empty() {
                    let end = range.end.min(boxed.len());
                    if range.start < end {
                        for entry in &mut boxed[range.start..end] {
                            *entry = None;
                        }
                    }
                }
            }
            Self::Long(_) => {}
        }
    }

    pub(in crate::dex_run) fn fill_long_range(
        &mut self,
        range: std::ops::Range<usize>,
        value: i64,
    ) {
        match self {
            Self::Long(v) => v[range].fill(value),
            Self::Object {
                tags, words, boxed, ..
            } => {
                tags[range.clone()].fill(FIELD_TAG_LONG);
                words[range.clone()].fill(value as u64);
                if !boxed.is_empty() {
                    let end = range.end.min(boxed.len());
                    if range.start < end {
                        for entry in &mut boxed[range.start..end] {
                            *entry = None;
                        }
                    }
                }
            }
            Self::Byte(_) | Self::Int(_) => {}
        }
    }

    pub(in crate::dex_run) fn fill_object_range(
        &mut self,
        range: std::ops::Range<usize>,
        value: DexValue,
    ) -> bool {
        match self {
            Self::Object {
                tags,
                words,
                boxed,
                object_classes,
            } => {
                if matches!(value, DexValue::Null) {
                    tags[range.clone()].fill(FIELD_TAG_NULL);
                    words[range.clone()].fill(0);
                    if !boxed.is_empty() {
                        let end = range.end.min(boxed.len());
                        if range.start < end {
                            for entry in &mut boxed[range.start..end] {
                                *entry = None;
                            }
                        }
                    }
                } else {
                    for index in range {
                        encode_array_slot(
                            tags,
                            words,
                            boxed,
                            *object_classes,
                            index,
                            value.clone(),
                        );
                    }
                }
                true
            }
            Self::Byte(_) | Self::Int(_) | Self::Long(_) => false,
        }
    }

    pub(in crate::dex_run) fn sort_int_range(&mut self, range: std::ops::Range<usize>) -> bool {
        match self {
            Self::Byte(v) => {
                v[range].sort_unstable();
                true
            }
            Self::Int(v) => {
                v[range].sort_unstable();
                true
            }
            Self::Object { tags, words, .. } => {
                if !tags[range.clone()].iter().all(|&tag| tag == FIELD_TAG_INT) {
                    return false;
                }
                let mut ints: Vec<i32> = words[range.clone()]
                    .iter()
                    .map(|&word| word as u32 as i32)
                    .collect();
                ints.sort_unstable();
                for (slot, value) in words[range].iter_mut().zip(ints) {
                    *slot = u64::from(value as u32);
                }
                true
            }
            Self::Long(_) => false,
        }
    }

    pub(in crate::dex_run) fn to_dex_values(&self) -> Vec<DexValue> {
        match self {
            Self::Byte(v) => v
                .iter()
                .map(|byte| DexValue::Int(i32::from(*byte)))
                .collect(),
            Self::Int(v) => v.iter().copied().map(DexValue::Int).collect(),
            Self::Long(v) => v.iter().copied().map(DexValue::Long).collect(),
            Self::Object {
                tags,
                words,
                boxed,
                object_classes,
            } => (0..tags.len())
                .map(|i| {
                    decode_array_slot(tags, words, boxed, *object_classes, i)
                        .unwrap_or(DexValue::Uninitialized)
                })
                .collect(),
        }
    }

    pub(in crate::dex_run) fn slice_to_dex_values(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<Vec<DexValue>> {
        if range.end > self.len() || range.start > range.end {
            return None;
        }
        Some(match self {
            Self::Byte(v) => v[range]
                .iter()
                .map(|byte| DexValue::Int(i32::from(*byte)))
                .collect(),
            Self::Int(v) => v[range].iter().copied().map(DexValue::Int).collect(),
            Self::Long(v) => v[range].iter().copied().map(DexValue::Long).collect(),
            Self::Object {
                tags,
                words,
                boxed,
                object_classes,
            } => range
                .map(|i| {
                    decode_array_slot(tags, words, boxed, *object_classes, i)
                        .unwrap_or(DexValue::Uninitialized)
                })
                .collect(),
        })
    }

    pub(in crate::dex_run) fn equals(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        match (self, other) {
            (Self::Byte(a), Self::Byte(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Long(a), Self::Long(b)) => a == b,
            _ => (0..self.len()).all(|i| self.get_value(i) == other.get_value(i)),
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    fn header(&mut self, class_layout: u32) -> JitObjectHeader {
        let len = u32::try_from(self.len()).unwrap_or(u32::MAX);
        let (kind, tags, words) = match self {
            Self::Byte(v) => (ARRAY_KIND_BYTE, std::ptr::null_mut(), v.as_mut_ptr().cast()),
            Self::Int(v) => (ARRAY_KIND_INT, std::ptr::null_mut(), v.as_mut_ptr().cast()),
            Self::Long(v) => (ARRAY_KIND_LONG, std::ptr::null_mut(), v.as_mut_ptr().cast()),
            Self::Object { tags, words, .. } => {
                (ARRAY_KIND_OBJECT, tags.as_mut_ptr(), words.as_mut_ptr())
            }
        };
        JitObjectHeader {
            tags,
            words,
            layout: array_layout(kind, class_layout),
            len,
        }
    }
}

// cite: art object.h#ClassOffset
// cite: art array.h#LengthOffset, DataOffset
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
fn write_array_header(view: *mut JitHeapView, slot: usize, array: &mut RuntimeArray) {
    if view.is_null() {
        return;
    }
    unsafe {
        if slot < (*view).objects_len {
            let header = &mut *(*view).objects_ptr.add(slot);
            if header.layout != u32::MAX {
                *header = array.header(header.layout);
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct ArrayStore {
    objects: Vec<Option<Box<RuntimeArray>>>,
    references: crate::fxhash::FxHashMap<String, RuntimeArray>,
    allocated_bytes: usize,
    object_class_view: *const ObjectClassView,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    jit_heap_view: *mut JitHeapView,
}

impl Default for ArrayStore {
    fn default() -> Self {
        Self {
            objects: Vec::new(),
            references: crate::fxhash::FxHashMap::default(),
            allocated_bytes: 0,
            object_class_view: std::ptr::null(),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_heap_view: std::ptr::null_mut(),
        }
    }
}

impl ArrayStore {
    pub(in crate::dex_run) fn attach_object_class_view(&mut self, view: *const ObjectClassView) {
        self.object_class_view = view;
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(in crate::dex_run) fn attach_jit_heap_view(&mut self, view: *mut JitHeapView) {
        self.jit_heap_view = view;
    }

    pub(in crate::dex_run) fn allocated_bytes(&self) -> usize {
        self.allocated_bytes
    }

    pub(in crate::dex_run) fn held_by(&self, number: u64, numbers: &mut Vec<u64>) {
        if let Some(Some(array)) = self.objects.get(object_slot(number)) {
            array.held(numbers);
        }
    }

    pub(in crate::dex_run) fn visit(&mut self, pass: &mut Pass<'_>) {
        pass.owned(&mut self.references);
    }

    pub(in crate::dex_run) fn release_slots(&mut self, slots: &[u32]) {
        for slot in slots {
            if let Some(entry) = self.objects.get_mut(*slot as usize) {
                *entry = None;
            }
        }
        self.allocated_bytes = self
            .objects
            .iter()
            .flatten()
            .map(|array| array.byte_len())
            .sum();
    }

    pub(in crate::dex_run) fn insert_object(&mut self, id: u64, mut array: RuntimeArray) {
        let index = object_slot(id);
        array.attach_object_classes(self.object_class_view);
        if index >= self.objects.len() {
            self.objects.resize_with(index + 1, || None);
        }
        #[cfg(all(feature = "jit", not(target_family = "wasm")))]
        write_array_header(self.jit_heap_view, index, &mut array);
        self.allocated_bytes += array.byte_len();
        if let Some(replaced) = self.objects[index].replace(Box::new(array)) {
            self.allocated_bytes -= replaced.byte_len();
        }
    }

    pub(in crate::dex_run) fn insert_for_value(
        &mut self,
        receiver: &DexValue,
        mut array: RuntimeArray,
    ) {
        if let DexValue::Object(object) = receiver {
            self.insert_object(object.id, array);
        } else {
            array.attach_object_classes(self.object_class_view);
            self.references.insert(map_identity_key(receiver), array);
        }
    }

    pub(in crate::dex_run) fn insert(&mut self, key: String, values: Vec<DexValue>) {
        let array = RuntimeArray::object_from_values(values, self.object_class_view);
        if let Some(Ok(id)) = parse_owner(&key) {
            self.insert_object(id, array);
        } else {
            self.references.insert(key, array);
        }
    }

    #[inline]
    pub(in crate::dex_run) fn get_by_id(&self, id: u64) -> Option<&RuntimeArray> {
        let array = self.objects.get(object_slot(id)).and_then(Option::as_deref);
        if array.is_none() {
            assert_not_collected(id);
        }
        array
    }

    #[inline]
    pub(in crate::dex_run) fn get_by_id_mut(&mut self, id: u64) -> Option<&mut RuntimeArray> {
        let index = object_slot(id);
        self.objects.get_mut(index)?.as_deref_mut()
    }

    #[inline]
    pub(in crate::dex_run) fn get_by_value(&self, array: &DexValue) -> Option<&RuntimeArray> {
        if let DexValue::Object(object) = array {
            self.get_by_id(object.id)
        } else {
            self.references.get(&map_identity_key(array))
        }
    }

    #[inline]
    pub(in crate::dex_run) fn get_by_value_mut(
        &mut self,
        array: &DexValue,
    ) -> Option<&mut RuntimeArray> {
        if let DexValue::Object(object) = array {
            self.get_by_id_mut(object.id)
        } else {
            self.references.get_mut(&map_identity_key(array))
        }
    }

    #[cfg(test)]
    pub(in crate::dex_run) fn get_values(&self, key: &str) -> Option<Vec<DexValue>> {
        self.get(key).map(RuntimeArray::to_dex_values)
    }

    pub(in crate::dex_run) fn get(&self, key: &str) -> Option<&RuntimeArray> {
        match parse_owner(key) {
            Some(Ok(id)) => self.get_by_id(id),
            _ => self.references.get(key),
        }
    }

    pub(in crate::dex_run) fn find_matching_key(
        &self,
        instance_fields: &InstanceFieldStore,
        mut matches: impl FnMut(&str) -> bool,
    ) -> Option<&RuntimeArray> {
        for (slot, entry) in self.objects.iter().enumerate() {
            if let Some(array) = entry {
                let key = format!("object:{}", instance_fields.object_number_at(slot));
                if matches(&key) {
                    return Some(array);
                }
            }
        }
        for (key, array) in &self.references {
            if matches(key) {
                return Some(array);
            }
        }
        None
    }

    #[inline]
    pub(in crate::dex_run) fn len_by_id(&self, id: u64) -> Option<usize> {
        self.get_by_id(id).map(RuntimeArray::len)
    }

    #[inline]
    pub(in crate::dex_run) fn read_value_by_id(&self, id: u64, index: usize) -> Option<DexValue> {
        self.get_by_id(id)?.get_value(index)
    }

    #[inline]
    pub(in crate::dex_run) fn read_int_by_id(&self, id: u64, index: usize) -> Option<i32> {
        self.get_by_id(id)?.get_int(index)
    }

    #[inline]
    pub(in crate::dex_run) fn read_long_by_id(&self, id: u64, index: usize) -> Option<i64> {
        self.get_by_id(id)?.get_long(index)
    }

    #[inline]
    pub(in crate::dex_run) fn set_value_by_id(
        &mut self,
        id: u64,
        index: usize,
        value: DexValue,
    ) -> bool {
        let slot_idx = object_slot(id);
        let Some(Some(array)) = self.objects.get_mut(slot_idx) else {
            return false;
        };
        let Some(promoted) = array.set_value(index, value) else {
            return false;
        };
        if promoted {
            array.attach_object_classes(self.object_class_view);
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            write_array_header(self.jit_heap_view, slot_idx, array);
        }
        true
    }

    #[inline]
    pub(in crate::dex_run) fn set_int_by_id(&mut self, id: u64, index: usize, value: i32) -> bool {
        let Some(array) = self.get_by_id_mut(id) else {
            return false;
        };
        array.set_int(index, value)
    }

    #[inline]
    pub(in crate::dex_run) fn set_long_by_id(&mut self, id: u64, index: usize, value: i64) -> bool {
        let Some(array) = self.get_by_id_mut(id) else {
            return false;
        };
        array.set_long(index, value)
    }

    #[inline]
    pub(in crate::dex_run) fn set_object_id_by_id(
        &mut self,
        id: u64,
        index: usize,
        object_id: u64,
    ) -> bool {
        let Some(array) = self.get_by_id_mut(id) else {
            return false;
        };
        array.set_object_id(index, object_id)
    }

    #[inline]
    pub(in crate::dex_run) fn set_null_by_id(&mut self, id: u64, index: usize) -> bool {
        let Some(array) = self.get_by_id_mut(id) else {
            return false;
        };
        array.set_null(index)
    }

    #[inline]
    pub(in crate::dex_run) fn set_unboxed_tag_word_by_id(
        &mut self,
        id: u64,
        index: usize,
        tag: u8,
        word: u64,
    ) -> bool {
        let Some(array) = self.get_by_id_mut(id) else {
            return false;
        };
        array.set_unboxed_tag_word(index, tag, word)
    }

    pub(in crate::dex_run) fn set_value_for_array(
        &mut self,
        array: &DexValue,
        index: usize,
        value: DexValue,
    ) -> bool {
        if let DexValue::Object(object) = array {
            self.set_value_by_id(object.id, index, value)
        } else if let Some(entry) = self.references.get_mut(&map_identity_key(array)) {
            match entry.set_value(index, value) {
                Some(true) => {
                    entry.attach_object_classes(self.object_class_view);
                    true
                }
                Some(false) => true,
                None => false,
            }
        } else {
            false
        }
    }
}

#[derive(Debug)]
pub(crate) struct InstanceFieldStore {
    objects: Vec<Option<ObjectData>>,
    generations: Vec<u32>,
    headers: Vec<JitObjectHeader>,
    object_classes: Vec<Option<Rc<str>>>,
    object_class_view: *mut ObjectClassView,
    class_indices: crate::fxhash::FxHashMap<String, u32>,
    defined_class_layouts: crate::fxhash::FxHashSet<String>,
    layouts: Vec<FieldLayout>,
    allocated_bytes: usize,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    jit_heap_view: *mut JitHeapView,
}

impl Default for InstanceFieldStore {
    fn default() -> Self {
        Self {
            objects: Vec::new(),
            generations: Vec::new(),
            headers: Vec::new(),
            object_classes: Vec::new(),
            object_class_view: std::ptr::null_mut(),
            class_indices: crate::fxhash::FxHashMap::default(),
            defined_class_layouts: crate::fxhash::FxHashSet::default(),
            layouts: Vec::new(),
            allocated_bytes: 0,
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_heap_view: std::ptr::null_mut(),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct ReferenceFieldStore {
    fields: crate::fxhash::FxHashMap<String, crate::fxhash::FxHashMap<String, DexValue>>,
}

#[derive(Debug)]
pub(crate) struct FieldLayout {
    class_descriptor: Rc<str>,
    slots: crate::fxhash::FxHashMap<String, u16>,
    signatures: Vec<String>,
}

impl FieldLayout {
    fn new(class_descriptor: &str) -> Self {
        Self {
            class_descriptor: Rc::from(class_descriptor),
            slots: crate::fxhash::FxHashMap::default(),
            signatures: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct ObjectData {
    class_descriptor: Option<Rc<str>>,
    storage: FieldStorage,
}

impl ObjectData {
    fn byte_len(&self) -> usize {
        OBJECT_BYTES
            + match &self.storage {
                FieldStorage::Slots { words, .. } => words.len() * FIELD_BYTES,
                FieldStorage::Map(_) => 0,
            }
    }
}

#[derive(Debug)]
enum FieldStorage {
    Slots {
        layout: u32,
        tags: Vec<u8>,
        words: Vec<u64>,
        boxed: Vec<Option<std::rc::Rc<str>>>,
    },
    Map(crate::fxhash::FxHashMap<String, DexValue>),
}

#[inline]
fn decode_slot_value(
    tags: &[u8],
    words: &[u64],
    boxed: &[Option<std::rc::Rc<str>>],
    object_classes: &[Option<Rc<str>>],
    slot: usize,
) -> Option<DexValue> {
    let tag = *tags.get(slot)?;
    if tag == FIELD_TAG_UNSET {
        return None;
    }
    let word = *words.get(slot)?;
    match tag {
        FIELD_TAG_NULL => Some(DexValue::Null),
        FIELD_TAG_INT => Some(DexValue::Int(word as u32 as i32)),
        FIELD_TAG_LONG => Some(DexValue::Long(word as i64)),
        FIELD_TAG_FLOAT => Some(DexValue::Float(f32::from_bits(word as u32))),
        FIELD_TAG_STRING => Some(DexValue::String(
            crate::dex_interpreter::lookup_interned_str_rc(word)?,
        )),
        FIELD_TAG_BOXED_STRING => Some(DexValue::String(boxed.get(slot)?.as_ref()?.clone())),
        FIELD_TAG_REFERENCE => Some(DexValue::Reference(
            crate::dex_interpreter::lookup_interned_str_rc(word)?,
        )),
        FIELD_TAG_BOXED_REFERENCE => Some(DexValue::Reference(boxed.get(slot)?.as_ref()?.clone())),
        FIELD_TAG_OBJECT => {
            let class_descriptor = object_classes.get(object_slot(word))?.as_ref()?.clone();
            Some(DexValue::Object(DexObjectRef {
                id: word,
                class_descriptor,
            }))
        }
        FIELD_TAG_BOXED_OBJECT => Some(DexValue::Object(DexObjectRef {
            id: word,
            class_descriptor: boxed.get(slot)?.as_ref()?.clone(),
        })),
        _ => None,
    }
}

#[inline]
fn write_slot_value(
    tags: &mut Vec<u8>,
    words: &mut Vec<u64>,
    boxed: &mut Vec<Option<std::rc::Rc<str>>>,
    object_classes: &[Option<Rc<str>>],
    slot: usize,
    layout_slots: usize,
    value: DexValue,
) -> bool {
    let mut resized = false;
    if tags.len() <= slot {
        let target_len = (slot + 1).max(layout_slots);
        tags.resize(target_len, FIELD_TAG_UNSET);
        words.resize(target_len, 0);
        resized = true;
    }
    match value {
        DexValue::Uninitialized => {
            tags[slot] = FIELD_TAG_UNSET;
            words[slot] = 0;
            if let Some(entry) = boxed.get_mut(slot) {
                *entry = None;
            }
        }
        DexValue::Null => {
            tags[slot] = FIELD_TAG_NULL;
            words[slot] = 0;
            if let Some(entry) = boxed.get_mut(slot) {
                *entry = None;
            }
        }
        DexValue::Int(v) => {
            tags[slot] = FIELD_TAG_INT;
            words[slot] = u64::from(v as u32);
            if let Some(entry) = boxed.get_mut(slot) {
                *entry = None;
            }
        }
        DexValue::Long(v) => {
            tags[slot] = FIELD_TAG_LONG;
            words[slot] = v as u64;
            if let Some(entry) = boxed.get_mut(slot) {
                *entry = None;
            }
        }
        DexValue::Float(v) => {
            tags[slot] = FIELD_TAG_FLOAT;
            words[slot] = u64::from(v.to_bits());
            if let Some(entry) = boxed.get_mut(slot) {
                *entry = None;
            }
        }
        DexValue::String(s) => {
            let handle = crate::dex_interpreter::intern_str(&s);
            if handle != 0 {
                tags[slot] = FIELD_TAG_STRING;
                words[slot] = handle;
                if let Some(entry) = boxed.get_mut(slot) {
                    *entry = None;
                }
            } else {
                if boxed.len() <= slot {
                    boxed.resize_with(slot + 1, || None);
                }
                tags[slot] = FIELD_TAG_BOXED_STRING;
                words[slot] = 0;
                boxed[slot] = Some(s);
            }
        }
        DexValue::Reference(r) => {
            let handle = crate::dex_interpreter::intern_str(&r);
            if handle != 0 {
                tags[slot] = FIELD_TAG_REFERENCE;
                words[slot] = handle;
                if let Some(entry) = boxed.get_mut(slot) {
                    *entry = None;
                }
            } else {
                if boxed.len() <= slot {
                    boxed.resize_with(slot + 1, || None);
                }
                tags[slot] = FIELD_TAG_BOXED_REFERENCE;
                words[slot] = 0;
                boxed[slot] = Some(r);
            }
        }
        DexValue::Object(obj) => {
            let registered = object_classes
                .get(object_slot(obj.id))
                .and_then(Option::as_ref)
                .is_some_and(|rc| {
                    Rc::ptr_eq(rc, &obj.class_descriptor) || *rc == obj.class_descriptor
                });
            if registered {
                tags[slot] = FIELD_TAG_OBJECT;
                words[slot] = obj.id;
                if let Some(entry) = boxed.get_mut(slot) {
                    *entry = None;
                }
            } else {
                if boxed.len() <= slot {
                    boxed.resize_with(slot + 1, || None);
                }
                tags[slot] = FIELD_TAG_BOXED_OBJECT;
                words[slot] = obj.id;
                boxed[slot] = Some(obj.class_descriptor);
            }
        }
    }
    resized
}

#[inline]
fn slot_header(layout: u32, tags: &mut Vec<u8>, words: &mut Vec<u64>) -> JitObjectHeader {
    JitObjectHeader {
        tags: tags.as_mut_ptr(),
        words: words.as_mut_ptr(),
        layout,
        len: u32::try_from(tags.len()).unwrap_or(u32::MAX),
    }
}

// cite: art object-inl.h#GetField32, SetField32, GetFieldObject, SetFieldObject
#[derive(Clone, Copy)]
pub(crate) enum OwnerRef<'a> {
    Object(u64),
    Reference(&'a str),
}

impl std::fmt::Display for OwnerRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OwnerRef::Object(id) => write!(f, "object:{id}"),
            OwnerRef::Reference(value) => write!(f, "reference:{value}"),
        }
    }
}

impl OwnerRef<'_> {
    #[cfg(test)]
    pub(in crate::dex_run) fn matches_key(&self, key: &str) -> bool {
        match self {
            OwnerRef::Object(id) => key
                .strip_prefix("object:")
                .is_some_and(|rest| rest.parse() == Ok(*id)),
            OwnerRef::Reference(value) => key
                .strip_prefix("reference:")
                .is_some_and(|rest| rest == *value),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct FieldsView<'a> {
    kind: FieldsViewKind<'a>,
}

#[derive(Clone, Copy)]
enum FieldsViewKind<'a> {
    Object {
        data: &'a ObjectData,
        layouts: &'a [FieldLayout],
        object_classes: &'a [Option<Rc<str>>],
    },
    Map(&'a crate::fxhash::FxHashMap<String, DexValue>),
}

pub(crate) enum FieldsIter<'a> {
    Slots {
        layout: &'a FieldLayout,
        tags: &'a [u8],
        words: &'a [u64],
        boxed: &'a [Option<std::rc::Rc<str>>],
        object_classes: &'a [Option<Rc<str>>],
        index: usize,
    },
    Map(std::collections::hash_map::Iter<'a, String, DexValue>),
}

impl<'a> Iterator for FieldsIter<'a> {
    type Item = (&'a str, DexValue);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            FieldsIter::Slots {
                layout,
                tags,
                words,
                boxed,
                object_classes,
                index,
            } => loop {
                let slot = *index;
                if slot >= tags.len() {
                    return None;
                }
                *index += 1;
                let Some(value) = decode_slot_value(tags, words, boxed, object_classes, slot)
                else {
                    continue;
                };
                let signature = layout.signatures.get(slot)?;
                return Some((signature.as_str(), value));
            },
            FieldsIter::Map(iter) => iter
                .next()
                .map(|(key, value)| (key.as_str(), value.clone())),
        }
    }
}

impl<'a> FieldsView<'a> {
    fn object(
        data: &'a ObjectData,
        layouts: &'a [FieldLayout],
        object_classes: &'a [Option<Rc<str>>],
    ) -> Self {
        Self {
            kind: FieldsViewKind::Object {
                data,
                layouts,
                object_classes,
            },
        }
    }

    fn map(fields: &'a crate::fxhash::FxHashMap<String, DexValue>) -> Self {
        Self {
            kind: FieldsViewKind::Map(fields),
        }
    }

    pub(in crate::dex_run) fn iter(&self) -> FieldsIter<'a> {
        match self.kind {
            FieldsViewKind::Object {
                data,
                layouts,
                object_classes,
            } => match &data.storage {
                FieldStorage::Slots {
                    layout,
                    tags,
                    words,
                    boxed,
                } => FieldsIter::Slots {
                    layout: &layouts[*layout as usize],
                    tags,
                    words,
                    boxed,
                    object_classes,
                    index: 0,
                },
                FieldStorage::Map(map) => FieldsIter::Map(map.iter()),
            },
            FieldsViewKind::Map(fields) => FieldsIter::Map(fields.iter()),
        }
    }
}

pub(in crate::dex_run) fn parse_owner(key: &str) -> Option<Result<u64, &str>> {
    if let Some(id) = key.strip_prefix("object:") {
        return id.parse().ok().map(Ok);
    }
    key.strip_prefix("reference:").map(Err)
}

impl ReferenceFieldStore {
    pub(in crate::dex_run) fn visit(&mut self, pass: &mut Pass<'_>) {
        pass.owned(&mut self.fields);
    }

    pub(in crate::dex_run) fn reference_field(
        &self,
        reference: &str,
        field_signature: &str,
    ) -> Option<&DexValue> {
        self.fields.get(reference)?.get(field_signature)
    }

    pub(in crate::dex_run) fn set_reference_field(
        &mut self,
        reference: &str,
        field_signature: &str,
        value: DexValue,
    ) {
        self.fields
            .entry(reference.to_owned())
            .or_default()
            .insert(field_signature.to_owned(), value);
    }

    pub(in crate::dex_run) fn remove_reference_field(
        &mut self,
        reference: &str,
        field_signature: &str,
    ) -> Option<DexValue> {
        self.fields.get_mut(reference)?.remove(field_signature)
    }

    pub(in crate::dex_run) fn clear_reference_fields(&mut self, reference: &str) {
        self.fields.remove(reference);
    }

    pub(in crate::dex_run) fn fields_of_reference(
        &self,
        reference: &str,
    ) -> Option<FieldsView<'_>> {
        self.fields.get(reference).map(FieldsView::map)
    }

    pub(in crate::dex_run) fn iter_references(
        &self,
    ) -> impl Iterator<Item = (&str, FieldsView<'_>)> {
        self.fields
            .iter()
            .map(|(reference, fields)| (reference.as_str(), FieldsView::map(fields)))
    }

    pub(in crate::dex_run) fn iter_references_with_any_field<'a>(
        &'a self,
        field_signatures: &'a [&'a str],
    ) -> impl Iterator<Item = (&'a str, FieldsView<'a>)> + 'a {
        self.fields.iter().filter_map(move |(reference, fields)| {
            field_signatures
                .iter()
                .any(|sig| fields.contains_key(*sig))
                .then(|| (reference.as_str(), FieldsView::map(fields)))
        })
    }
}

impl InstanceFieldStore {
    fn layout_index(&mut self, class_descriptor: &str) -> u32 {
        if let Some(index) = self.class_indices.get(class_descriptor) {
            return *index;
        }
        let index = self.layouts.len() as u32;
        self.layouts.push(FieldLayout::new(class_descriptor));
        self.class_indices
            .insert(class_descriptor.to_owned(), index);
        index
    }

    fn slot_for(&mut self, layout_id: u32, field_signature: &str) -> u16 {
        let layout = &mut self.layouts[layout_id as usize];
        if let Some(slot) = layout.slots.get(field_signature) {
            return *slot;
        }
        let slot = layout.signatures.len() as u16;
        layout.signatures.push(field_signature.to_owned());
        layout.slots.insert(field_signature.to_owned(), slot);
        slot
    }

    #[inline]
    fn occupied_slot(&self, id: u64) -> Option<usize> {
        let slot = object_slot(id);
        if *self.generations.get(slot)? == object_generation(id) {
            Some(slot)
        } else {
            assert_not_collected(id);
            None
        }
    }

    #[inline]
    fn object_data(&self, id: u64) -> Option<&ObjectData> {
        self.objects.get(self.occupied_slot(id)?)?.as_ref()
    }

    pub(in crate::dex_run) fn allocated_bytes(&self) -> usize {
        self.allocated_bytes
    }

    pub(in crate::dex_run) fn slot_count(&self) -> usize {
        self.objects.len()
    }

    pub(in crate::dex_run) fn is_occupied(&self, number: u64) -> bool {
        let slot = object_slot(number);
        self.generations.get(slot) == Some(&object_generation(number))
            && self.objects[slot].is_some()
    }

    pub(in crate::dex_run) fn object_count(&self) -> usize {
        self.objects.iter().flatten().count()
    }

    pub(in crate::dex_run) fn held_by(&self, number: u64, numbers: &mut Vec<u64>) {
        match self.object_data(number).map(|data| &data.storage) {
            Some(FieldStorage::Slots {
                layout: _,
                tags,
                words,
                boxed,
            }) => held_in_slots(tags, words, boxed, numbers),
            Some(FieldStorage::Map(fields)) => {
                fields.values().for_each(|value| value.held(numbers));
            }
            None => {}
        }
    }

    pub(in crate::dex_run) fn release_unmarked(&mut self, marks: &Marks) -> Vec<u32> {
        let mut vacated = Vec::new();
        self.allocated_bytes = 0;
        for slot in 0..self.objects.len() {
            let number = self.object_number_at(slot);
            let Some(data) = &self.objects[slot] else {
                continue;
            };
            if marks.contains(number) {
                self.allocated_bytes += data.byte_len();
                continue;
            }
            self.objects[slot] = None;
            let class_descriptor = self.object_classes[slot].take();
            if crate::collection_check::enabled() {
                record_collected(number, class_descriptor);
            }
            self.generations[slot] = VACANT_SLOT_GENERATION;
            self.headers[slot] = JitObjectHeader::default();
            vacated.push(slot as u32);
        }
        vacated
    }

    pub(in crate::dex_run) fn object_number_at(&self, slot: usize) -> u64 {
        let generation = self.generations.get(slot).copied().unwrap_or(0);
        object_number(generation, slot as u32)
    }

    fn grow_to_slot(&mut self, slot: usize) -> bool {
        if slot < self.objects.len() {
            return false;
        }
        self.objects.resize_with(slot + 1, || None);
        self.generations.resize(slot + 1, 0);
        self.headers.resize(slot + 1, JitObjectHeader::default());
        self.object_classes.resize_with(slot + 1, || None);
        true
    }

    #[inline]
    pub(in crate::dex_run) fn object_class_rc(&self, id: u64) -> Option<Rc<str>> {
        self.object_data(id)?.class_descriptor.clone()
    }

    #[inline]
    pub(in crate::dex_run) fn object_layout(&self, id: u64) -> Option<u32> {
        match &self.object_data(id)?.storage {
            FieldStorage::Slots { layout, .. } => Some(*layout),
            FieldStorage::Map(_) => None,
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(in crate::dex_run) fn header_layout(&self, id: u64) -> Option<u32> {
        let layout = self.headers[self.occupied_slot(id)?].layout;
        (layout != u32::MAX).then_some(layout)
    }

    pub(in crate::dex_run) fn class_layout_defined(&self, class_descriptor: &str) -> bool {
        self.defined_class_layouts.contains(class_descriptor)
    }

    pub(in crate::dex_run) fn define_class_layout(
        &mut self,
        class_descriptor: &str,
        field_signatures: &[Rc<str>],
    ) {
        let layout = self.layout_index(class_descriptor);
        for signature in field_signatures {
            self.slot_for(layout, signature);
        }
        self.defined_class_layouts
            .insert(class_descriptor.to_owned());
    }

    pub(in crate::dex_run) fn class_field_slot(
        &self,
        class_descriptor: &str,
        field_signature: &str,
    ) -> Option<(u32, u16)> {
        let layout = *self.class_indices.get(class_descriptor)?;
        let slot = *self.layouts[layout as usize].slots.get(field_signature)?;
        Some((layout, slot))
    }

    pub(in crate::dex_run) fn attach_object_class_view(&mut self, view: *mut ObjectClassView) {
        self.object_class_view = view;
        self.sync_object_class_view();
    }

    #[inline]
    fn sync_object_class_view(&self) {
        if !self.object_class_view.is_null() {
            unsafe {
                (*self.object_class_view).ptr = self.object_classes.as_ptr();
                (*self.object_class_view).len = self.object_classes.len();
            }
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(in crate::dex_run) fn attach_jit_heap_view(&mut self, view: *mut JitHeapView) {
        self.jit_heap_view = view;
        self.sync_jit_heap_view();
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    #[inline]
    fn sync_jit_heap_view(&mut self) {
        if !self.jit_heap_view.is_null() {
            unsafe {
                (*self.jit_heap_view).objects_ptr = self.headers.as_mut_ptr();
                (*self.jit_heap_view).objects_len = self.headers.len();
            }
        }
    }

    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(in crate::dex_run) fn layout_index_for_class(&mut self, class_descriptor: &str) -> u32 {
        self.layout_index(class_descriptor)
    }

    pub(in crate::dex_run) fn register_object_id(
        &mut self,
        id: u64,
        class_descriptor: &str,
    ) -> Rc<str> {
        let layout = self.layout_index(class_descriptor);
        self.register_object_id_with_layout(id, layout)
    }

    pub(in crate::dex_run) fn register_object_id_with_layout(
        &mut self,
        id: u64,
        layout: u32,
    ) -> Rc<str> {
        let class_rc = Rc::clone(&self.layouts[layout as usize].class_descriptor);
        let layout_slots = self.layouts[layout as usize].signatures.len();
        let index = object_slot(id);
        let grew = self.grow_to_slot(index);
        self.generations[index] = object_generation(id);
        self.object_classes[index] = Some(Rc::clone(&class_rc));
        match &mut self.objects[index] {
            Some(data) => {
                data.class_descriptor = Some(Rc::clone(&class_rc));
                if let FieldStorage::Slots {
                    layout: slot_layout,
                    tags,
                    words,
                    ..
                } = &mut data.storage
                {
                    if self.headers[index].layout == u32::MAX {
                        self.headers[index] = slot_header(*slot_layout, tags, words);
                    }
                }
            }
            slot @ None => {
                let mut tags = if layout_slots > 0 {
                    vec![FIELD_TAG_UNSET; layout_slots]
                } else {
                    Vec::new()
                };
                let mut words = if layout_slots > 0 {
                    vec![0u64; layout_slots]
                } else {
                    Vec::new()
                };
                self.allocated_bytes += OBJECT_BYTES + words.len() * FIELD_BYTES;
                self.headers[index] = slot_header(layout, &mut tags, &mut words);
                *slot = Some(ObjectData {
                    class_descriptor: Some(Rc::clone(&class_rc)),
                    storage: FieldStorage::Slots {
                        layout,
                        tags,
                        words,
                        boxed: Vec::new(),
                    },
                });
            }
        }
        if grew {
            self.sync_object_class_view();
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            self.sync_jit_heap_view();
        }
        class_rc
    }

    pub(in crate::dex_run) fn object_field(
        &self,
        id: u64,
        field_signature: &str,
    ) -> Option<DexValue> {
        let data = self.object_data(id)?;
        match &data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                boxed,
            } => {
                let slot = *self.layouts[*layout as usize].slots.get(field_signature)?;
                decode_slot_value(tags, words, boxed, &self.object_classes, slot as usize)
            }
            FieldStorage::Map(map) => map.get(field_signature).cloned(),
        }
    }

    #[inline]
    pub(in crate::dex_run) fn object_field_if_layout(
        &self,
        id: u64,
        expected_layout: u32,
        slot: u16,
    ) -> Option<DexValue> {
        let data = self.object_data(id)?;
        match &data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                boxed,
            } if *layout == expected_layout => {
                decode_slot_value(tags, words, boxed, &self.object_classes, slot as usize)
            }
            _ => None,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn object_field_tag_word_if_layout(
        &self,
        id: u64,
        expected_layout: u32,
        slot: u16,
    ) -> Option<(u8, u64)> {
        let data = self.object_data(id)?;
        match &data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                ..
            } if *layout == expected_layout => {
                let idx = slot as usize;
                let tag = *tags.get(idx)?;
                if tag == FIELD_TAG_UNSET {
                    return None;
                }
                Some((tag, *words.get(idx)?))
            }
            _ => None,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn seed_unset_object_field_if_layout(
        &mut self,
        id: u64,
        expected_layout: u32,
        slot: u16,
        value: DexValue,
    ) {
        let Some(index) = self.occupied_slot(id) else {
            return;
        };
        let Some(Some(data)) = self.objects.get_mut(index) else {
            return;
        };
        let FieldStorage::Slots {
            layout,
            tags,
            words,
            boxed,
        } = &mut data.storage
        else {
            return;
        };
        if *layout != expected_layout {
            return;
        }
        let slot_index = slot as usize;
        if tags.get(slot_index).copied().unwrap_or(FIELD_TAG_UNSET) != FIELD_TAG_UNSET {
            return;
        }
        let layout_slots = self
            .layouts
            .get(*layout as usize)
            .map_or(0, |entry| entry.signatures.len());
        if write_slot_value(
            tags,
            words,
            boxed,
            &self.object_classes,
            slot_index,
            layout_slots,
            value,
        ) {
            self.headers[index] = slot_header(*layout, tags, words);
        }
    }

    #[inline]
    pub(in crate::dex_run) fn set_object_field_if_layout(
        &mut self,
        id: u64,
        expected_layout: u32,
        slot: u16,
        value: DexValue,
    ) -> bool {
        let Some(index) = self.occupied_slot(id) else {
            return false;
        };
        let Some(Some(data)) = self.objects.get_mut(index) else {
            return false;
        };
        match &mut data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                boxed,
            } if *layout == expected_layout => {
                let layout_slots = self
                    .layouts
                    .get(*layout as usize)
                    .map_or(0, |entry| entry.signatures.len());
                if write_slot_value(
                    tags,
                    words,
                    boxed,
                    &self.object_classes,
                    slot as usize,
                    layout_slots,
                    value,
                ) {
                    self.headers[index] = slot_header(*layout, tags, words);
                }
                true
            }
            _ => false,
        }
    }

    #[inline]
    pub(in crate::dex_run) fn set_object_field_tag_word_if_layout(
        &mut self,
        id: u64,
        expected_layout: u32,
        slot: u16,
        tag: u8,
        word: u64,
    ) -> bool {
        let Some(index) = self.occupied_slot(id) else {
            return false;
        };
        let Some(Some(data)) = self.objects.get_mut(index) else {
            return false;
        };
        match &mut data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                boxed,
            } if *layout == expected_layout => {
                let slot_idx = slot as usize;
                let mut resized = false;
                if tags.len() <= slot_idx {
                    let layout_slots = self
                        .layouts
                        .get(*layout as usize)
                        .map_or(0, |entry| entry.signatures.len());
                    let target_len = (slot_idx + 1).max(layout_slots);
                    tags.resize(target_len, FIELD_TAG_UNSET);
                    words.resize(target_len, 0);
                    resized = true;
                }
                tags[slot_idx] = tag;
                words[slot_idx] = word;
                if let Some(entry) = boxed.get_mut(slot_idx) {
                    if entry.is_some() {
                        *entry = None;
                    }
                }
                if resized {
                    self.headers[index] = slot_header(*layout, tags, words);
                }
                true
            }
            _ => false,
        }
    }

    pub(in crate::dex_run) fn object_field_slot(&self, id: u64, slot: u16) -> Option<DexValue> {
        let data = self.object_data(id)?;
        match &data.storage {
            FieldStorage::Slots {
                tags, words, boxed, ..
            } => decode_slot_value(tags, words, boxed, &self.object_classes, slot as usize),
            FieldStorage::Map(_) => None,
        }
    }

    pub(in crate::dex_run) fn object_field_cached(
        &self,
        id: u64,
        field_signature: &str,
        ic: &mut Option<(u32, u16)>,
    ) -> Option<DexValue> {
        let data = self.object_data(id)?;
        match &data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                boxed,
            } => {
                if let Some((ic_layout, ic_slot)) = ic {
                    if *ic_layout == *layout {
                        return decode_slot_value(
                            tags,
                            words,
                            boxed,
                            &self.object_classes,
                            *ic_slot as usize,
                        );
                    }
                }
                let slot = *self.layouts[*layout as usize].slots.get(field_signature)?;
                *ic = Some((*layout, slot));
                decode_slot_value(tags, words, boxed, &self.object_classes, slot as usize)
            }
            FieldStorage::Map(map) => map.get(field_signature).cloned(),
        }
    }

    pub(in crate::dex_run) fn set_object_field_cached(
        &mut self,
        id: u64,
        field_signature: &str,
        value: DexValue,
        ic: &mut Option<(u32, u16)>,
    ) {
        let index = object_slot(id);
        let grew = self.grow_to_slot(index);
        if self.occupied_slot(id).is_none() {
            return;
        }
        let assigned = match &self.objects[index] {
            Some(ObjectData {
                storage: FieldStorage::Slots { layout, .. },
                ..
            }) => {
                let layout = *layout;
                let slot = match ic {
                    Some((ic_layout, ic_slot)) if *ic_layout == layout => *ic_slot,
                    _ => {
                        let slot = self.slot_for(layout, field_signature);
                        *ic = Some((layout, slot));
                        slot
                    }
                };
                Some((layout, slot))
            }
            _ => None,
        };
        let layout_slots = assigned
            .and_then(|(layout, _)| self.layouts.get(layout as usize))
            .map_or(0, |entry| entry.signatures.len());
        match (&mut self.objects[index], assigned) {
            (
                Some(ObjectData {
                    storage:
                        FieldStorage::Slots {
                            layout,
                            tags,
                            words,
                            boxed,
                        },
                    ..
                }),
                Some((_, slot)),
            ) => {
                if write_slot_value(
                    tags,
                    words,
                    boxed,
                    &self.object_classes,
                    slot as usize,
                    layout_slots,
                    value,
                ) {
                    self.headers[index] = slot_header(*layout, tags, words);
                }
            }
            (
                Some(ObjectData {
                    storage: FieldStorage::Map(map),
                    ..
                }),
                _,
            ) => {
                map.insert(field_signature.to_owned(), value);
            }
            (slot @ None, _) => {
                let mut map = crate::fxhash::FxHashMap::default();
                map.insert(field_signature.to_owned(), value);
                *slot = Some(ObjectData {
                    class_descriptor: None,
                    storage: FieldStorage::Map(map),
                });
            }
            (Some(_), _) => {}
        }
        if grew {
            self.sync_object_class_view();
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            self.sync_jit_heap_view();
        }
    }

    pub(in crate::dex_run) fn set_object_field_slot(
        &mut self,
        id: u64,
        slot: u16,
        value: DexValue,
    ) -> bool {
        let Some(index) = self.occupied_slot(id) else {
            return false;
        };
        let layout_slots = match self.objects.get(index).and_then(Option::as_ref) {
            Some(ObjectData {
                storage: FieldStorage::Slots { layout, .. },
                ..
            }) => self
                .layouts
                .get(*layout as usize)
                .map_or(0, |entry| entry.signatures.len()),
            _ => return false,
        };
        let Some(data) = self.objects.get_mut(index).and_then(Option::as_mut) else {
            return false;
        };
        let FieldStorage::Slots {
            layout,
            tags,
            words,
            boxed,
        } = &mut data.storage
        else {
            return false;
        };
        if write_slot_value(
            tags,
            words,
            boxed,
            &self.object_classes,
            slot as usize,
            layout_slots,
            value,
        ) {
            self.headers[index] = slot_header(*layout, tags, words);
        }
        true
    }

    #[cfg(test)]
    pub(in crate::dex_run) fn get_field(
        &self,
        owner_key: &str,
        field_signature: &str,
    ) -> Option<DexValue> {
        let Ok(id) = parse_owner(owner_key)? else {
            return None;
        };
        self.object_field(id, field_signature)
    }

    pub(in crate::dex_run) fn remove_object_field(
        &mut self,
        id: u64,
        field_signature: &str,
    ) -> Option<DexValue> {
        let index = self.occupied_slot(id)?;
        let data = self.objects.get_mut(index)?.as_mut()?;
        match &mut data.storage {
            FieldStorage::Slots {
                layout,
                tags,
                words,
                boxed,
            } => {
                let slot = *self.layouts[*layout as usize].slots.get(field_signature)? as usize;
                let previous = decode_slot_value(tags, words, boxed, &self.object_classes, slot)?;
                tags[slot] = FIELD_TAG_UNSET;
                words[slot] = 0;
                if let Some(entry) = boxed.get_mut(slot) {
                    *entry = None;
                }
                Some(previous)
            }
            FieldStorage::Map(map) => map.remove(field_signature),
        }
    }

    pub(in crate::dex_run) fn reset_object_fields(&mut self, id: u64) {
        let Some(index) = self.occupied_slot(id) else {
            return;
        };
        let Some(Some(data)) = self.objects.get_mut(index) else {
            return;
        };
        match &mut data.storage {
            FieldStorage::Slots {
                tags, words, boxed, ..
            } => {
                tags.fill(FIELD_TAG_UNSET);
                words.fill(0);
                boxed.clear();
            }
            FieldStorage::Map(fields) => fields.clear(),
        }
    }

    #[cfg(test)]
    pub(in crate::dex_run) fn iter_objects(
        &self,
    ) -> impl Iterator<Item = (OwnerRef<'_>, FieldsView<'_>)> {
        let layouts = self.layouts.as_slice();
        let object_classes = self.object_classes.as_slice();
        self.objects
            .iter()
            .enumerate()
            .filter_map(move |(slot, entry)| {
                let data = entry.as_ref()?;
                Some((
                    OwnerRef::Object(self.object_number_at(slot)),
                    FieldsView::object(data, layouts, object_classes),
                ))
            })
    }

    pub(in crate::dex_run) fn iter_objects_with_any_field<'a>(
        &'a self,
        field_signatures: &'a [&'a str],
    ) -> impl Iterator<Item = (OwnerRef<'a>, FieldsView<'a>)> + 'a {
        let layouts = self.layouts.as_slice();
        let object_classes = self.object_classes.as_slice();
        let matching_layouts: smallvec::SmallVec<[u32; 4]> = layouts
            .iter()
            .enumerate()
            .filter_map(|(idx, layout)| {
                field_signatures
                    .iter()
                    .any(|sig| layout.slots.contains_key(*sig))
                    .then_some(idx as u32)
            })
            .collect();
        self.objects
            .iter()
            .enumerate()
            .filter_map(move |(slot, entry)| {
                let data = entry.as_ref()?;
                let matches = match &data.storage {
                    FieldStorage::Slots { layout, .. } => matching_layouts.contains(layout),
                    FieldStorage::Map(map) => {
                        field_signatures.iter().any(|sig| map.contains_key(*sig))
                    }
                };
                matches.then(|| {
                    (
                        OwnerRef::Object(self.object_number_at(slot)),
                        FieldsView::object(data, layouts, object_classes),
                    )
                })
            })
    }

    pub(in crate::dex_run) fn fields_of_object(&self, id: u64) -> Option<FieldsView<'_>> {
        let data = self.object_data(id)?;
        Some(FieldsView::object(
            data,
            &self.layouts,
            &self.object_classes,
        ))
    }
}

#[derive(Debug, Default)]
pub(crate) struct StaticFieldStore {
    classes: HashMap<String, RuntimeClassStaticFields>,
}

impl StaticFieldStore {
    // cite: art class_linker.cc#VisitClassRoots
    pub(in crate::dex_run) fn visit(&mut self, pass: &mut Pass<'_>) {
        for class in self.classes.values() {
            pass.roots(&class.values);
        }
    }

    pub(in crate::dex_run) fn class_layout_defined(&self, class_descriptor: &str) -> bool {
        self.classes
            .get(class_descriptor)
            .is_some_and(|class| class.layout_defined)
    }

    pub(in crate::dex_run) fn define_class_layout(
        &mut self,
        class_descriptor: &str,
        field_signatures: &[Rc<str>],
    ) {
        let class = self.classes.entry(class_descriptor.to_owned()).or_default();
        if class.layout_defined {
            return;
        }
        for signature in field_signatures {
            class.slot_for(signature);
        }
        class.layout_defined = true;
    }

    pub(in crate::dex_run) fn class_field_slot(
        &self,
        class_descriptor: &str,
        field_signature: &str,
    ) -> Option<u16> {
        self.classes.get(class_descriptor)?.slot_of(field_signature)
    }

    pub(in crate::dex_run) fn get_by_signature(
        &self,
        class_descriptor: &str,
        field_signature: &str,
    ) -> Option<&DexValue> {
        self.classes.get(class_descriptor)?.get(field_signature)
    }

    pub(in crate::dex_run) fn get(&self, field: &DexFieldId) -> Option<&DexValue> {
        self.get_by_signature(&field.class_descriptor, &field.display_signature())
    }

    pub(in crate::dex_run) fn get_slot(
        &self,
        class_descriptor: &str,
        slot: u16,
    ) -> Option<&DexValue> {
        self.classes.get(class_descriptor)?.get_slot(slot)
    }

    pub(in crate::dex_run) fn set_slot(
        &mut self,
        class_descriptor: &str,
        slot: u16,
        value: DexValue,
    ) -> bool {
        self.classes
            .entry(class_descriptor.to_owned())
            .or_default()
            .set_slot(slot, value)
    }

    pub(in crate::dex_run) fn insert(
        &mut self,
        field: &DexFieldId,
        value: DexValue,
    ) -> Option<DexValue> {
        self.classes
            .entry(field.class_descriptor.clone())
            .or_default()
            .insert(field.display_signature(), value)
    }
}

#[derive(Debug, Default)]
struct RuntimeClassStaticFields {
    layout_defined: bool,
    signatures: Vec<String>,
    slots: HashMap<String, u16>,
    values: Vec<Option<DexValue>>,
}

impl RuntimeClassStaticFields {
    fn slot_for(&mut self, field_signature: &str) -> u16 {
        if let Some(slot) = self.slots.get(field_signature) {
            return *slot;
        }
        let slot = self.signatures.len() as u16;
        self.signatures.push(field_signature.to_owned());
        self.slots.insert(field_signature.to_owned(), slot);
        slot
    }

    fn slot_of(&self, field_signature: &str) -> Option<u16> {
        self.slots.get(field_signature).copied()
    }

    fn get(&self, field_signature: &str) -> Option<&DexValue> {
        let slot = self.slot_of(field_signature)?;
        self.get_slot(slot)
    }

    fn get_slot(&self, slot: u16) -> Option<&DexValue> {
        self.values.get(slot as usize)?.as_ref()
    }

    fn set_slot(&mut self, slot: u16, value: DexValue) -> bool {
        let slot = slot as usize;
        if self.values.len() <= slot {
            self.values.resize_with(slot + 1, || None);
        }
        self.values[slot] = Some(value);
        true
    }

    fn insert(&mut self, field_signature: String, value: DexValue) -> Option<DexValue> {
        let slot = self.slot_for(&field_signature);
        let old = self.get_slot(slot).cloned();
        self.set_slot(slot, value);
        old
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: art object_reference.h#ObjectReference
    #[test]
    fn a_field_keeps_only_the_number_of_an_object_in_a_reused_slot() {
        let mut store = InstanceFieldStore::default();
        let held = object_number(3, 1);
        let class_descriptor = store.register_object_id(held, "Lexample/Held;");
        store.define_class_layout(
            "Lexample/Holder;",
            &[Rc::from("Lexample/Holder;.held:Ljava/lang/Object;")],
        );
        store.register_object_id(2, "Lexample/Holder;");
        let layout = store.object_layout(2).expect("holder layout");

        assert!(store.set_object_field_if_layout(
            2,
            layout,
            0,
            DexValue::Object(DexObjectRef {
                id: held,
                class_descriptor,
            }),
        ));

        assert_eq!(
            store.object_field_tag_word_if_layout(2, layout, 0),
            Some((FIELD_TAG_OBJECT, held))
        );
    }

    // cite: art object.h#Object
    #[test]
    fn register_object_id_populates_jit_header_layout_for_fieldless_and_slotted_objects() {
        let mut store = InstanceFieldStore::default();
        store.register_object_id(1, "Lexample/StatelessLambda;");
        let lambda_layout = store.object_layout(1).expect("lambda layout");
        assert_eq!(store.headers[1].layout, lambda_layout);
        assert_eq!(store.headers[1].len, 0);

        let sigs = [
            Rc::from("Lexample/Point;.x:I"),
            Rc::from("Lexample/Point;.y:I"),
        ];
        store.define_class_layout("Lexample/Point;", &sigs);
        store.register_object_id(2, "Lexample/Point;");
        let point_layout = store.object_layout(2).expect("point layout");
        assert_eq!(store.headers[2].layout, point_layout);
        assert_eq!(store.headers[2].len, 2);
        assert_eq!(store.object_field(2, "Lexample/Point;.x:I"), None);

        store.seed_unset_object_field_if_layout(2, point_layout, 0, DexValue::Int(0));
        assert_eq!(
            store.object_field_tag_word_if_layout(2, point_layout, 0),
            Some((FIELD_TAG_INT, 0))
        );
        store.set_object_field_if_layout(2, point_layout, 0, DexValue::Int(7));
        store.seed_unset_object_field_if_layout(2, point_layout, 0, DexValue::Int(0));
        assert_eq!(
            store.object_field(2, "Lexample/Point;.x:I"),
            Some(DexValue::Int(7))
        );
    }
}
