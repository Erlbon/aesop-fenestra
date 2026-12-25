use crate::framework::reachability::{holds, Pass};
use std::cell::RefCell;
use std::rc::Rc;

use super::ObjectMap;
use crate::dex_interpreter::DexValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NioBufferKind {
    Byte,
    Char,
    Double,
    Float,
    Int,
    Long,
    Short,
}

impl NioBufferKind {
    pub(crate) const fn element_size(self) -> usize {
        match self {
            Self::Byte => 1,
            Self::Short | Self::Char => 2,
            Self::Int | Self::Float => 4,
            Self::Long | Self::Double => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodingAction {
    Ignore,
    Replace,
    Report,
}

#[derive(Debug, Clone)]
pub(crate) struct CharsetEncoderState {
    pub(crate) charset: String,
    pub(crate) malformed: CodingAction,
    pub(crate) unmappable: CodingAction,
    pub(crate) byte_order_mark_written: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct CharsetDecoderState {
    pub(crate) charset: String,
    pub(crate) malformed: CodingAction,
    pub(crate) unmappable: CodingAction,
    pub(crate) utf16_big_endian: Option<bool>,
}

#[derive(Debug, Clone)]
pub(crate) struct NioArrayBacking {
    pub(crate) array: DexValue,
    pub(crate) offset: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct NioBuffer {
    pub(crate) storage: Rc<RefCell<Vec<u8>>>,
    pub(crate) byte_offset: usize,
    pub(crate) capacity: usize,
    pub(crate) position: usize,
    pub(crate) limit: usize,
    pub(crate) mark: Option<usize>,
    pub(crate) little_endian: bool,
    pub(crate) direct: bool,
    pub(crate) read_only: bool,
    pub(crate) view: bool,
    pub(crate) kind: NioBufferKind,
    pub(crate) array_backing: Option<NioArrayBacking>,
}

impl NioBuffer {
    pub(crate) fn allocate(kind: NioBufferKind, capacity: usize, direct: bool) -> Self {
        let byte_len = capacity.saturating_mul(kind.element_size());
        Self {
            storage: Rc::new(RefCell::new(vec![0u8; byte_len])),
            byte_offset: 0,
            capacity,
            position: 0,
            limit: capacity,
            mark: None,
            little_endian: false,
            direct,
            read_only: false,
            view: false,
            kind,
            array_backing: None,
        }
    }

    pub(crate) fn from_bytes(bytes: Vec<u8>, kind: NioBufferKind, little_endian: bool) -> Self {
        let capacity = bytes.len() / kind.element_size();
        Self {
            storage: Rc::new(RefCell::new(bytes)),
            byte_offset: 0,
            capacity,
            position: 0,
            limit: capacity,
            mark: None,
            little_endian,
            direct: false,
            read_only: false,
            view: false,
            kind,
            array_backing: None,
        }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.limit.saturating_sub(self.position)
    }

    pub(crate) fn remaining_bytes(&self) -> Vec<u8> {
        let elem = self.kind.element_size();
        let start = self
            .byte_offset
            .saturating_add(self.position.saturating_mul(elem));
        let end = self
            .byte_offset
            .saturating_add(self.limit.saturating_mul(elem));
        let guard = self.storage.borrow();
        let clamped_start = start.min(guard.len());
        let clamped_end = end.min(guard.len()).max(clamped_start);
        guard[clamped_start..clamped_end].to_vec()
    }

    pub(crate) fn read_bytes_from_position(&self, count: usize) -> Vec<u8> {
        let elem = self.kind.element_size();
        let start = self
            .byte_offset
            .saturating_add(self.position.saturating_mul(elem));
        let guard = self.storage.borrow();
        let clamped_start = start.min(guard.len());
        let clamped_end = clamped_start.saturating_add(count).min(guard.len());
        guard[clamped_start..clamped_end].to_vec()
    }

    pub(crate) fn read_u16_at(&self, byte_index: usize) -> Option<u16> {
        let guard = self.storage.borrow();
        let start = self.byte_offset.checked_add(byte_index)?;
        let bytes: [u8; 2] = guard.get(start..start + 2)?.try_into().ok()?;
        Some(if self.little_endian {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    }

    pub(crate) fn write_u16_at(&self, byte_index: usize, value: u16) -> bool {
        let mut guard = self.storage.borrow_mut();
        let Some(start) = self.byte_offset.checked_add(byte_index) else {
            return false;
        };
        let Some(dst) = guard.get_mut(start..start + 2) else {
            return false;
        };
        let bytes = if self.little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        dst.copy_from_slice(&bytes);
        true
    }

    pub(crate) fn read_u32_at(&self, byte_index: usize) -> Option<u32> {
        let guard = self.storage.borrow();
        let start = self.byte_offset.checked_add(byte_index)?;
        let bytes: [u8; 4] = guard.get(start..start + 4)?.try_into().ok()?;
        Some(if self.little_endian {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    }

    pub(crate) fn write_u32_at(&self, byte_index: usize, value: u32) -> bool {
        let mut guard = self.storage.borrow_mut();
        let Some(start) = self.byte_offset.checked_add(byte_index) else {
            return false;
        };
        let Some(dst) = guard.get_mut(start..start + 4) else {
            return false;
        };
        let bytes = if self.little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        dst.copy_from_slice(&bytes);
        true
    }

    pub(crate) fn read_element(&self, index: usize) -> Option<u64> {
        let byte_index = index.checked_mul(self.kind.element_size())?;
        match self.kind.element_size() {
            2 => self.read_u16_at(byte_index).map(u64::from),
            4 => self.read_u32_at(byte_index).map(u64::from),
            8 => self.read_u64_at(byte_index),
            _ => None,
        }
    }

    pub(crate) fn write_element(&self, index: usize, bits: u64) -> bool {
        let Some(byte_index) = index.checked_mul(self.kind.element_size()) else {
            return false;
        };
        match self.kind.element_size() {
            2 => self.write_u16_at(byte_index, bits as u16),
            4 => self.write_u32_at(byte_index, bits as u32),
            8 => self.write_u64_at(byte_index, bits),
            _ => false,
        }
    }

    pub(crate) fn read_u64_at(&self, byte_index: usize) -> Option<u64> {
        let guard = self.storage.borrow();
        let start = self.byte_offset.checked_add(byte_index)?;
        let bytes: [u8; 8] = guard.get(start..start + 8)?.try_into().ok()?;
        Some(if self.little_endian {
            u64::from_le_bytes(bytes)
        } else {
            u64::from_be_bytes(bytes)
        })
    }

    pub(crate) fn write_u64_at(&self, byte_index: usize, value: u64) -> bool {
        let mut guard = self.storage.borrow_mut();
        let Some(start) = self.byte_offset.checked_add(byte_index) else {
            return false;
        };
        let Some(dst) = guard.get_mut(start..start + 8) else {
            return false;
        };
        let bytes = if self.little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        dst.copy_from_slice(&bytes);
        true
    }
}

pub(crate) struct NioBufferState {
    pub(crate) buffers: ObjectMap<NioBuffer>,
    pub(crate) decoders: ObjectMap<CharsetDecoderState>,
    pub(crate) encoders: ObjectMap<CharsetEncoderState>,
}

impl NioBufferState {
    pub(crate) fn new() -> Self {
        Self {
            buffers: ObjectMap::default(),
            decoders: ObjectMap::default(),
            encoders: ObjectMap::default(),
        }
    }
}

holds!(NioArrayBacking { array; offset });
holds!(NioBuffer {
    storage, array_backing;
    byte_offset, capacity, position, limit, mark, little_endian, direct, read_only, view, kind,
});

impl NioBufferState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            buffers,
            decoders,
            encoders,
        } = self;
        pass.owned_objects(buffers);
        pass.owned_plain_objects(decoders);
        pass.owned_plain_objects(encoders);
    }
}
