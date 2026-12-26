use crate::framework::reachability::{holds, holds_nothing, Pass};
use std::collections::HashMap;
use std::rc::Rc;

use crate::dex_interpreter::DexValue;

use super::{BinderHub, ObjectMap};

// cite: frameworks-base Parcel.java#EX_SECURITY, EX_ILLEGAL_ARGUMENT, EX_NULL_POINTER, EX_ILLEGAL_STATE, EX_UNSUPPORTED_OPERATION
pub(crate) const EXCEPTION_CODES: [(i32, &str); 5] = [
    (-1, "Ljava/lang/SecurityException;"),
    (-3, "Ljava/lang/IllegalArgumentException;"),
    (-4, "Ljava/lang/NullPointerException;"),
    (-5, "Ljava/lang/IllegalStateException;"),
    (-7, "Ljava/lang/UnsupportedOperationException;"),
];

// cite: bionic binder.h#flat_binder_object, binder_uintptr_t
const FLAT_BINDER_OBJECT_SIZE: usize = 24;
// cite: bionic binder.h#BINDER_TYPE_BINDER, B_TYPE_LARGE
const BINDER_TYPE_BINDER: u32 = u32::from_be_bytes(*b"sb*\x85");
// cite: bionic binder.h#BINDER_TYPE_HANDLE, B_TYPE_LARGE
const BINDER_TYPE_HANDLE: u32 = u32::from_be_bytes(*b"sh*\x85");

#[derive(Debug, PartialEq)]
pub(crate) enum StrongBinder {
    Null,
    Local(u64),
    Handle(i32),
}
// cite: bionic binder.h#FLAT_BINDER_FLAG_ACCEPTS_FDS, FLAT_BINDER_FLAG_PRIORITY_MASK, FLAT_BINDER_FLAG_SCHED_POLICY_SHIFT
// cite: frameworks-native Parcel.cpp#schedPolicyMask, flattenBinder
const SCHED_BITS: u32 = 19;
const ACCEPTS_FDS: u32 = 0x100;
// cite: frameworks-native Stability.h#SYSTEM
// cite: frameworks-native Stability.cpp#getLocalLevel, tryMarkCompilationUnit
const STABILITY_SYSTEM: i32 = 0b001100;

#[derive(Debug, Default, Clone)]
pub(crate) struct ParcelData {
    data: Vec<u8>,
    position: usize,
    objects: Vec<usize>,
}

// cite: frameworks-native Parcel.cpp#pad_size
fn padded(len: usize) -> usize {
    (len + 3) & !3
}

impl ParcelData {
    // cite: frameworks-native Parcel.cpp#data
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.data
    }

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

    // cite: bionic binder.h#binder_transaction_data, BINDER_TYPE_HANDLE
    pub(crate) fn translated(
        &self,
        mut map: impl FnMut(StrongBinder) -> Option<StrongBinder>,
    ) -> Option<ParcelData> {
        let mut data = self.data.clone();
        for &start in &self.objects {
            let object = data.get_mut(start..start + FLAT_BINDER_OBJECT_SIZE)?;
            let current = match u32::from_le_bytes(object[0..4].try_into().ok()?) {
                BINDER_TYPE_BINDER => {
                    StrongBinder::Local(u64::from_le_bytes(object[16..24].try_into().ok()?))
                }
                BINDER_TYPE_HANDLE => {
                    StrongBinder::Handle(i32::from_le_bytes(object[8..12].try_into().ok()?))
                }
                _ => return None,
            };
            match map(current)? {
                StrongBinder::Local(cookie) => {
                    object[0..4].copy_from_slice(&BINDER_TYPE_BINDER.to_le_bytes());
                    object[8..16].copy_from_slice(&cookie.to_le_bytes());
                    object[16..24].copy_from_slice(&cookie.to_le_bytes());
                }
                StrongBinder::Handle(handle) => {
                    object[0..4].copy_from_slice(&BINDER_TYPE_HANDLE.to_le_bytes());
                    object[8..16].copy_from_slice(&u64::from(handle as u32).to_le_bytes());
                    object[16..24].copy_from_slice(&0u64.to_le_bytes());
                }
                StrongBinder::Null => return None,
            }
        }
        Some(ParcelData {
            data,
            position: 0,
            objects: self.objects.clone(),
        })
    }

    // cite: frameworks-base Parcel.java#writeException
    pub(crate) fn write_exception(&mut self, code: i32, message: Option<&str>) {
        self.write_i32(code);
        self.write_string(message);
        self.write_i32(0);
    }

    // cite: frameworks-base Parcel.java#recycle
    pub(crate) fn clear(&mut self) {
        self.data.clear();
        self.position = 0;
        self.objects.clear();
    }

    // cite: frameworks-native Parcel.cpp#validateReadData
    fn overlaps_object(&self, len: usize) -> bool {
        let end = self.position + len;
        self.objects
            .iter()
            .any(|&start| start < end && self.position < start + FLAT_BINDER_OBJECT_SIZE)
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

    // cite: frameworks-base Parcel.java#writeBooleanArray, writeCharArray, writeShortArray, writeLongArray, writeFloatArray, writeDoubleArray
    pub(crate) fn write_primitive(&mut self, value: &DexValue) {
        match value {
            DexValue::Long(value) => self.write_i64(*value),
            DexValue::Float(value) => self.write_i32(value.to_bits() as i32),
            DexValue::Int(value) => self.write_i32(*value),
            _ => self.write_i32(0),
        }
    }

    // cite: frameworks-base Parcel.java#createBooleanArray, createCharArray, createShortArray, createLongArray, createFloatArray, createDoubleArray, readByte
    pub(crate) fn read_primitive(&mut self, descriptor: &str) -> DexValue {
        match descriptor {
            "J" | "D" => DexValue::Long(self.read_i64()),
            "F" => DexValue::Float(f32::from_bits(self.read_i32() as u32)),
            "Z" => DexValue::Int(i32::from(self.read_i32() != 0)),
            "B" => DexValue::Int(i32::from(self.read_i32() as i8)),
            "C" => DexValue::Int(i32::from(self.read_i32() as u16)),
            "S" => DexValue::Int(i32::from(self.read_i32() as i16)),
            _ => DexValue::Int(self.read_i32()),
        }
    }

    // cite: frameworks-base Parcel.java#writeValue
    // cite: frameworks-base BaseBundle.java#writeToParcelInner
    pub(crate) fn fill_length(&mut self, length_at: usize, start: usize) {
        let end = self.position;
        self.position = length_at;
        self.write_i32((end - start) as i32);
        self.position = end;
    }

    // cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_marshall
    pub(crate) fn marshalled(&self) -> Option<Vec<u8>> {
        self.objects.is_empty().then(|| self.data.clone())
    }

    // cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_unmarshall
    pub(crate) fn unmarshall(&mut self, bytes: &[u8]) {
        self.clear();
        self.write_padded(bytes);
    }

    // cite: frameworks-native Parcel.cpp#readAligned
    fn read_array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let end = self.position.checked_add(N)?;
        let bytes = self.data.get(self.position..end)?.try_into().ok()?;
        let protected = self.overlaps_object(N);
        self.position = end;
        (!protected).then_some(bytes)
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
        let protected = self.overlaps_object(padded(len));
        self.position = end;
        if protected {
            return None;
        }
        Some(&self.data[start..start + len])
    }

    // cite: frameworks-native Parcel.cpp#flattenBinder, finishFlattenBinder, writeObject
    pub(crate) fn write_strong_binder(&mut self, cookie: u64) {
        let mut object = [0u8; FLAT_BINDER_OBJECT_SIZE];
        object[0..4].copy_from_slice(&BINDER_TYPE_BINDER.to_le_bytes());
        let flags = if cookie == 0 {
            SCHED_BITS
        } else {
            ACCEPTS_FDS | SCHED_BITS
        };
        object[4..8].copy_from_slice(&flags.to_le_bytes());
        object[8..16].copy_from_slice(&cookie.to_le_bytes());
        object[16..24].copy_from_slice(&cookie.to_le_bytes());
        if cookie != 0 {
            self.objects.push(self.position);
        }
        self.write_padded(&object);
        self.write_i32(if cookie == 0 { 0 } else { STABILITY_SYSTEM });
    }

    // cite: frameworks-native Parcel.cpp#flattenBinder, finishFlattenBinder, writeObject
    pub(crate) fn write_handle(&mut self, handle: i32) {
        let mut object = [0u8; FLAT_BINDER_OBJECT_SIZE];
        object[0..4].copy_from_slice(&BINDER_TYPE_HANDLE.to_le_bytes());
        object[4..8].copy_from_slice(&SCHED_BITS.to_le_bytes());
        object[8..12].copy_from_slice(&handle.to_le_bytes());
        self.objects.push(self.position);
        self.write_padded(&object);
        self.write_i32(STABILITY_SYSTEM);
    }

    // cite: frameworks-native Parcel.cpp#unflattenBinder, readObject, finishUnflattenBinder
    pub(crate) fn read_strong_binder(&mut self) -> Option<StrongBinder> {
        let start = self.position;
        let end = start.checked_add(FLAT_BINDER_OBJECT_SIZE)?;
        let object: [u8; FLAT_BINDER_OBJECT_SIZE] = self.data.get(start..end)?.try_into().ok()?;
        self.position = end;
        let binder = u64::from_le_bytes(object[8..16].try_into().ok()?);
        let cookie = u64::from_le_bytes(object[16..24].try_into().ok()?);
        if (binder != 0 || cookie != 0) && !self.objects.contains(&start) {
            return None;
        }
        let stability_end = end.checked_add(4)?;
        let found = match u32::from_le_bytes(object[0..4].try_into().ok()?) {
            BINDER_TYPE_BINDER if cookie == 0 => StrongBinder::Null,
            BINDER_TYPE_BINDER => StrongBinder::Local(cookie),
            BINDER_TYPE_HANDLE => {
                StrongBinder::Handle(i32::from_le_bytes(object[8..12].try_into().ok()?))
            }
            _ => return None,
        };
        self.data.get(end..stability_end)?;
        self.position = stability_end;
        Some(found)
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

    // cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_writeString8
    pub(crate) fn write_string8(&mut self, value: Option<&str>) {
        let Some(value) = value else {
            self.write_i32(-1);
            return;
        };
        self.write_i32(value.len() as i32);
        let mut bytes = value.as_bytes().to_vec();
        bytes.push(0);
        self.write_padded(&bytes);
    }

    // cite: frameworks-native Parcel.cpp#readString8Inplace
    pub(crate) fn read_string8(&mut self) -> Option<String> {
        let size = self.read_i32();
        if !(0..i32::MAX).contains(&size) {
            return None;
        }
        let (end, text) = self.read_padded(size as usize + 1)?.split_last()?;
        (*end == 0).then(|| String::from_utf8_lossy(text).into_owned())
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
    pub(crate) host_callback: bool,
}

#[derive(Default)]
pub(crate) struct ParcelState {
    pub(crate) host_inbox: Vec<(i32, ParcelData)>,
    pub(crate) parcels: ObjectMap<ParcelData>,
    pub(crate) binders: ObjectMap<BinderState>,
    pub(crate) local_binders: HashMap<u64, DexValue>,
    pub(crate) hub: Rc<BinderHub>,
    pub(crate) calling_uid: Option<i32>,
}

holds!(BinderState { owner, descriptor; host_callback });
holds_nothing!(Rc<str>);

impl ParcelState {
    // cite: frameworks-base android_util_Binder.cpp#JavaBBinder, mObject
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            host_inbox: _,
            parcels,
            binders,
            local_binders,
            hub,
            calling_uid: _,
        } = self;
        pass.owned_plain_objects(parcels);
        pass.owned_objects(binders);
        for binder in local_binders.values() {
            pass.roots(binder);
        }
        pass.roots(hub.as_ref());
    }
}
