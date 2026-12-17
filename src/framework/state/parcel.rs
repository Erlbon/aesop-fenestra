use std::rc::Rc;

use crate::dex_interpreter::DexValue;

use super::ObjectMap;

#[derive(Debug, Default)]
pub(crate) struct ParcelData {
    data: Vec<u8>,
    position: usize,
}

// cite: frameworks-native Parcel.cpp#pad_size
fn padded(len: usize) -> usize {
    (len + 3) & !3
}

impl ParcelData {
    // cite: frameworks-native Parcel.cpp#dataSize
    pub(crate) fn size(&self) -> usize {
        self.data.len()
    }

    // cite: frameworks-native Parcel.cpp#dataPosition
    pub(crate) fn position(&self) -> usize {
        self.position
    }

    // cite: frameworks-native Parcel.cpp#dataAvail
    pub(crate) fn available(&self) -> usize {
        self.size().saturating_sub(self.position)
    }

    // cite: frameworks-native Parcel.cpp#setDataPosition
    pub(crate) fn set_position(&mut self, position: usize) {
        self.position = position;
    }

    // cite: frameworks-base Parcel.java#recycle
    pub(crate) fn clear(&mut self) {
        self.data.clear();
        self.position = 0;
    }

    // cite: frameworks-native Parcel.cpp#writeInplace, finishWrite
    fn write_padded(&mut self, bytes: &[u8]) {
        let end = self.position + padded(bytes.len());
        if end > self.data.len() {
            self.data.resize(end, 0);
        }
        self.data[self.position..self.position + bytes.len()].copy_from_slice(bytes);
        self.data[self.position + bytes.len()..end].fill(0);
        self.position = end;
    }

    // cite: frameworks-native Parcel.cpp#writeAligned
    pub(crate) fn write_i32(&mut self, value: i32) {
        self.write_padded(&value.to_le_bytes());
    }

    // cite: frameworks-native Parcel.cpp#writeInt64
    pub(crate) fn write_i64(&mut self, value: i64) {
        self.write_padded(&value.to_le_bytes());
    }

    // cite: frameworks-native Parcel.cpp#readAligned
    fn read_array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let end = self.position.checked_add(N)?;
        let bytes = self.data.get(self.position..end)?.try_into().ok()?;
        self.position = end;
        Some(bytes)
    }

    // cite: frameworks-native Parcel.cpp#readInt32
    pub(crate) fn read_i32(&mut self) -> i32 {
        self.read_array().map_or(0, i32::from_le_bytes)
    }

    // cite: frameworks-native Parcel.cpp#readInt64
    pub(crate) fn read_i64(&mut self) -> i64 {
        self.read_array().map_or(0, i64::from_le_bytes)
    }

    // cite: frameworks-native Parcel.cpp#readInplace
    fn read_padded(&mut self, len: usize) -> Option<&[u8]> {
        let end = self.position.checked_add(padded(len))?;
        if end > self.data.len() {
            return None;
        }
        let start = self.position;
        self.position = end;
        Some(&self.data[start..start + len])
    }

    // cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_writeByteArray
    pub(crate) fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_i32(bytes.len() as i32);
        self.write_padded(bytes);
    }

    // cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_createByteArray
    pub(crate) fn read_bytes(&mut self) -> Option<Vec<u8>> {
        let len = self.read_i32();
        if len < 0 || len as usize > self.available() {
            return None;
        }
        self.read_padded(len as usize).map(<[u8]>::to_vec)
    }

    // cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_writeString16
    pub(crate) fn write_string(&mut self, value: Option<&str>) {
        let Some(value) = value else {
            self.write_i32(-1);
            return;
        };
        let units: Vec<u16> = value.encode_utf16().collect();
        self.write_i32(units.len() as i32);
        let mut bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        bytes.extend_from_slice(&[0, 0]);
        self.write_padded(&bytes);
    }

    // cite: frameworks-native Parcel.cpp#readString16Inplace
    pub(crate) fn read_string(&mut self) -> Option<String> {
        let size = self.read_i32();
        if !(0..i32::MAX).contains(&size) {
            return None;
        }
        let size = size as usize;
        let bytes = self.read_padded((size + 1) * 2)?;
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        if units[size] != 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&units[..size]))
    }
}

pub(crate) struct BinderState {
    pub(crate) owner: DexValue,
    pub(crate) descriptor: Option<Rc<str>>,
}

#[derive(Default)]
pub(crate) struct ParcelState {
    pub(crate) parcels: ObjectMap<ParcelData>,
    pub(crate) binders: ObjectMap<BinderState>,
}
