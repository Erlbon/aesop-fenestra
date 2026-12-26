use crate::framework::java_calls::{guest, GuestFlow};
use crate::framework::prelude::*;

use super::bundle::bundle_class_loader_field;

const BUNDLE: &str = "Landroid/os/Bundle;";
const CREATOR: &str = "Landroid/os/Parcelable$Creator;";
const CLASS_LOADER_CREATOR: &str = "Landroid/os/Parcelable$ClassLoaderCreator;";
const OBJECT: &str = "Ljava/lang/Object;";
const PARCEL: &str = "Landroid/os/Parcel;";
const SPARSE_ARRAY: &str = "Landroid/util/SparseArray;";
const STRING: &str = "Ljava/lang/String;";

// cite: frameworks-base Parcel.java#VAL_NULL, VAL_STRING, VAL_INTEGER, VAL_MAP, VAL_BUNDLE, VAL_PARCELABLE, VAL_SHORT, VAL_LONG, VAL_FLOAT, VAL_DOUBLE, VAL_BOOLEAN, VAL_CHARSEQUENCE, VAL_LIST, VAL_SPARSEARRAY, VAL_BYTEARRAY, VAL_STRINGARRAY, VAL_IBINDER, VAL_PARCELABLEARRAY, VAL_OBJECTARRAY, VAL_INTARRAY, VAL_LONGARRAY, VAL_BYTE, VAL_SERIALIZABLE, VAL_SPARSEBOOLEANARRAY, VAL_BOOLEANARRAY, VAL_CHARSEQUENCEARRAY, VAL_PERSISTABLEBUNDLE, VAL_SIZE, VAL_SIZEF, VAL_DOUBLEARRAY, VAL_CHAR, VAL_SHORTARRAY, VAL_CHARARRAY, VAL_FLOATARRAY
const VAL_NULL: i32 = -1;
const VAL_STRING: i32 = 0;
const VAL_INTEGER: i32 = 1;
const VAL_MAP: i32 = 2;
const VAL_BUNDLE: i32 = 3;
const VAL_PARCELABLE: i32 = 4;
const VAL_SHORT: i32 = 5;
const VAL_LONG: i32 = 6;
const VAL_FLOAT: i32 = 7;
const VAL_DOUBLE: i32 = 8;
const VAL_BOOLEAN: i32 = 9;
const VAL_CHARSEQUENCE: i32 = 10;
const VAL_LIST: i32 = 11;
const VAL_SPARSEARRAY: i32 = 12;
const VAL_BYTEARRAY: i32 = 13;
const VAL_STRINGARRAY: i32 = 14;
const VAL_IBINDER: i32 = 15;
const VAL_PARCELABLEARRAY: i32 = 16;
const VAL_OBJECTARRAY: i32 = 17;
const VAL_INTARRAY: i32 = 18;
const VAL_LONGARRAY: i32 = 19;
const VAL_BYTE: i32 = 20;
const VAL_SERIALIZABLE: i32 = 21;
const VAL_SPARSEBOOLEANARRAY: i32 = 22;
const VAL_BOOLEANARRAY: i32 = 23;
const VAL_CHARSEQUENCEARRAY: i32 = 24;
const VAL_PERSISTABLEBUNDLE: i32 = 25;
const VAL_SIZE: i32 = 26;
const VAL_SIZEF: i32 = 27;
const VAL_DOUBLEARRAY: i32 = 28;
const VAL_CHAR: i32 = 29;
const VAL_SHORTARRAY: i32 = 30;
const VAL_CHARARRAY: i32 = 31;
const VAL_FLOATARRAY: i32 = 32;

// cite: frameworks-base Parcel.java#getValueType
const VALUE_TYPES: [(&str, i32); 30] = [
    ("Ljava/lang/Integer;", VAL_INTEGER),
    ("Ljava/util/Map;", VAL_MAP),
    (BUNDLE, VAL_BUNDLE),
    ("Landroid/os/PersistableBundle;", VAL_PERSISTABLEBUNDLE),
    ("Landroid/util/SizeF;", VAL_SIZEF),
    ("Landroid/os/Parcelable;", VAL_PARCELABLE),
    ("Ljava/lang/Short;", VAL_SHORT),
    ("Ljava/lang/Long;", VAL_LONG),
    ("Ljava/lang/Float;", VAL_FLOAT),
    ("Ljava/lang/Double;", VAL_DOUBLE),
    ("Ljava/lang/Boolean;", VAL_BOOLEAN),
    ("Ljava/lang/CharSequence;", VAL_CHARSEQUENCE),
    ("Ljava/util/List;", VAL_LIST),
    (SPARSE_ARRAY, VAL_SPARSEARRAY),
    ("[Z", VAL_BOOLEANARRAY),
    ("[B", VAL_BYTEARRAY),
    ("[Ljava/lang/String;", VAL_STRINGARRAY),
    ("[Ljava/lang/CharSequence;", VAL_CHARSEQUENCEARRAY),
    ("Landroid/os/IBinder;", VAL_IBINDER),
    ("[Landroid/os/Parcelable;", VAL_PARCELABLEARRAY),
    ("[I", VAL_INTARRAY),
    ("[J", VAL_LONGARRAY),
    ("Ljava/lang/Byte;", VAL_BYTE),
    ("Landroid/util/Size;", VAL_SIZE),
    ("[D", VAL_DOUBLEARRAY),
    ("Ljava/lang/Character;", VAL_CHAR),
    ("[S", VAL_SHORTARRAY),
    ("[C", VAL_CHARARRAY),
    ("[F", VAL_FLOATARRAY),
    ("Ljava/io/Serializable;", VAL_SERIALIZABLE),
];

// cite: frameworks-base BaseBundle.java#BUNDLE_MAGIC, BUNDLE_MAGIC_NATIVE
const BUNDLE_MAGIC: i32 = 0x4C44_4E42;
const BUNDLE_MAGIC_NATIVE: i32 = 0x4C44_4E44;

// cite: frameworks-base Parcel.java#isLengthPrefixed
fn is_length_prefixed(value_type: i32) -> bool {
    matches!(
        value_type,
        VAL_MAP
            | VAL_PARCELABLE
            | VAL_LIST
            | VAL_SPARSEARRAY
            | VAL_PARCELABLEARRAY
            | VAL_OBJECTARRAY
            | VAL_SERIALIZABLE
    )
}

fn boxed_primitive(value_type: i32) -> Option<&'static str> {
    Some(match value_type {
        VAL_INTEGER => "I",
        VAL_SHORT => "S",
        VAL_BYTE => "B",
        VAL_CHAR => "C",
        VAL_BOOLEAN => "Z",
        VAL_LONG => "J",
        VAL_DOUBLE => "D",
        VAL_FLOAT => "F",
        _ => return None,
    })
}

fn primitive_array(value_type: i32) -> Option<&'static str> {
    Some(match value_type {
        VAL_BOOLEANARRAY => "[Z",
        VAL_BYTEARRAY => "[B",
        VAL_CHARARRAY => "[C",
        VAL_SHORTARRAY => "[S",
        VAL_INTARRAY => "[I",
        VAL_LONGARRAY => "[J",
        VAL_FLOATARRAY => "[F",
        VAL_DOUBLEARRAY => "[D",
        _ => return None,
    })
}

pub(super) fn primitive_field(primitive: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: String::new(),
        type_descriptor: primitive.to_owned(),
        name: String::new(),
    }
}

pub(super) fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

fn not_parcelled(what: &str) -> FenestraError {
    FenestraError::new(format!(
        "Parcel cannot carry {what}\nnext missing primitive: {PARCEL}.writeValue {what}"
    ))
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn with_parcel<R>(
        &self,
        parcel: &DexValue,
        operation: impl FnOnce(&mut ParcelData) -> R,
    ) -> Result<R> {
        self.framework()
            .parcel
            .borrow_mut()
            .parcels
            .get_value_mut(parcel)
            .map(operation)
            .ok_or_else(|| FenestraError::new(format!("{parcel:?} is not a Parcel")))
    }

    pub(crate) fn thrown<T>(
        &self,
        class_descriptor: &str,
        message: String,
    ) -> Result<GuestFlow<T>> {
        Ok(Err(DexExecutionResult::Throw(
            self.allocate_generated_exception(DexGeneratedException {
                class_descriptor: class_descriptor.to_owned(),
                detail_message: Some(message),
            }),
        )))
    }

    // cite: frameworks-base Parcel.java#getValueType
    fn parcel_value_type(&self, value: &DexValue) -> Option<i32> {
        if is_null(value) {
            return Some(VAL_NULL);
        }
        if matches!(value, DexValue::String(_)) {
            return Some(VAL_STRING);
        }
        let class = value_class_descriptor(value)?;
        if class == "[Ljava/lang/Object;" {
            return Some(VAL_OBJECTARRAY);
        }
        VALUE_TYPES
            .iter()
            .find(|(descriptor, _)| self.descriptor_matches_type(class, descriptor))
            .map(|(_, value_type)| *value_type)
            .or_else(|| class.starts_with('[').then_some(VAL_SERIALIZABLE))
    }

    // cite: frameworks-base Parcel.java#writeValue
    pub(super) fn write_parcel_value(
        &self,
        parcel: &DexValue,
        value: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let Some(value_type) = self.parcel_value_type(value) else {
            return self.thrown(
                "Ljava/lang/IllegalArgumentException;",
                format!("Parcel: unknown type for value {value}"),
            );
        };
        let length_at = self.with_parcel(parcel, |data| {
            data.write_i32(value_type);
            let length_at = data.position();
            if is_length_prefixed(value_type) {
                data.write_i32(-1);
            }
            length_at
        })?;
        guest!(self.write_value_of_type(parcel, value_type, value, depth));
        if is_length_prefixed(value_type) {
            self.with_parcel(parcel, |data| data.fill_length(length_at, length_at + 4))?;
        }
        Ok(Ok(()))
    }

    // cite: frameworks-base Parcel.java#writeMapInternal, writeSparseArray, writeCharSequenceArray, writeSize, writeSizeF
    fn write_value_of_type(
        &self,
        parcel: &DexValue,
        value_type: i32,
        value: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        match value_type {
            VAL_NULL => {}
            VAL_STRING => {
                let text = self.string_text(value);
                self.with_parcel(parcel, |data| data.write_string(text.as_deref()))?;
            }
            VAL_CHARSEQUENCE => return self.write_char_sequence(parcel, value, depth),
            VAL_BUNDLE => return self.write_bundle(parcel, value, depth),
            VAL_PARCELABLE => return self.write_parcelable(parcel, value, 0, depth),
            VAL_LIST => return self.write_parcel_list(parcel, value, depth),
            VAL_STRINGARRAY => self.write_parcel_strings(parcel, value)?,
            VAL_PARCELABLEARRAY => {
                for element in self.write_parcel_count(parcel, value)? {
                    guest!(self.write_parcelable(parcel, &element, 0, depth));
                }
            }
            VAL_OBJECTARRAY => {
                for element in self.write_parcel_count(parcel, value)? {
                    guest!(self.write_parcel_value(parcel, &element, depth));
                }
            }
            VAL_CHARSEQUENCEARRAY => {
                for element in self.write_parcel_count(parcel, value)? {
                    guest!(self.write_char_sequence(parcel, &element, depth));
                }
            }
            VAL_MAP => {
                let pairs = guest!(self.java_map_pairs(value, depth));
                self.with_parcel(parcel, |data| data.write_i32(pairs.len() as i32))?;
                for (key, value) in pairs {
                    guest!(self.write_parcel_value(parcel, &key, depth));
                    guest!(self.write_parcel_value(parcel, &value, depth));
                }
            }
            VAL_SPARSEARRAY => {
                let size = guest!(self.try_java_method(value, "size", &[], "I", &[], depth));
                self.with_parcel(parcel, |data| data.write_primitive(&size))?;
                let DexValue::Int(size) = size else {
                    return Err(not_parcelled("a SparseArray without a size"));
                };
                for index in 0..size {
                    let at = [DexValue::Int(index)];
                    let key = guest!(self.try_java_method(value, "keyAt", &["I"], "I", &at, depth));
                    let element =
                        guest!(self.try_java_method(value, "valueAt", &["I"], OBJECT, &at, depth));
                    self.with_parcel(parcel, |data| data.write_primitive(&key))?;
                    guest!(self.write_parcel_value(parcel, &element, depth));
                }
            }
            VAL_IBINDER => {
                let binder = std::slice::from_ref(value);
                guest!(self.try_java_method(
                    parcel,
                    "writeStrongBinder",
                    &["Landroid/os/IBinder;"],
                    "V",
                    binder,
                    depth
                ));
            }
            VAL_SIZE | VAL_SIZEF => {
                let primitive = if value_type == VAL_SIZE { "I" } else { "F" };
                for side in ["getWidth", "getHeight"] {
                    let side =
                        guest!(self.try_java_method(value, side, &[], primitive, &[], depth));
                    self.with_parcel(parcel, |data| data.write_primitive(&side))?;
                }
            }
            _ => {
                if let Some(array) = primitive_array(value_type) {
                    self.write_primitive_array(parcel, array, value)?;
                } else if let Some(primitive) = boxed_primitive(value_type) {
                    let value = self
                        .unbox_reflected_field_value(&primitive_field(primitive), value)
                        .ok_or_else(|| not_parcelled("a boxed value of an unknown form"))?;
                    self.with_parcel(parcel, |data| data.write_primitive(&value))?;
                } else {
                    let class = value_class_descriptor(value).unwrap_or_default();
                    return Err(not_parcelled(class));
                }
            }
        }
        Ok(Ok(()))
    }

    pub(super) fn write_parcel_count(
        &self,
        parcel: &DexValue,
        array: &DexValue,
    ) -> Result<Vec<DexValue>> {
        let elements = self
            .array_to_vec(array)
            .ok_or_else(|| FenestraError::new(format!("{array:?} is not an array")))?;
        self.with_parcel(parcel, |data| data.write_i32(elements.len() as i32))?;
        Ok(elements)
    }

    // cite: frameworks-base Parcel.java#writeBooleanArray, writeByteArray, writeCharArray, writeShortArray, writeIntArray, writeLongArray, writeFloatArray, writeDoubleArray
    pub(super) fn write_primitive_array(
        &self,
        parcel: &DexValue,
        array_descriptor: &str,
        array: &DexValue,
    ) -> Result<()> {
        if is_null(array) {
            return self.with_parcel(parcel, |data| data.write_i32(-1));
        }
        if array_descriptor == "[B" {
            let bytes = self
                .array_to_vec(array)
                .ok_or_else(|| FenestraError::new(format!("{array:?} is not an array")))?
                .iter()
                .map(|byte| match byte {
                    DexValue::Int(byte) => *byte as u8,
                    _ => 0,
                })
                .collect::<Vec<_>>();
            return self.with_parcel(parcel, |data| data.write_bytes(&bytes));
        }
        let elements = self.write_parcel_count(parcel, array)?;
        self.with_parcel(parcel, |data| {
            for element in &elements {
                data.write_primitive(element);
            }
        })
    }

    // cite: frameworks-base Parcel.java#createBooleanArray, createByteArray, createCharArray, createShortArray, createIntArray, createLongArray, createFloatArray, createDoubleArray
    pub(super) fn read_primitive_array(
        &self,
        parcel: &DexValue,
        array_descriptor: &str,
    ) -> Result<DexValue> {
        let elements = self.with_parcel(parcel, |data| {
            if array_descriptor == "[B" {
                return data.read_bytes().map(|bytes| {
                    bytes
                        .into_iter()
                        .map(|byte| DexValue::Int(i32::from(byte as i8)))
                        .collect()
                });
            }
            let primitive = &array_descriptor[1..];
            let size = if matches!(primitive, "J" | "D") { 8 } else { 4 };
            let count = usize::try_from(data.read_i32()).ok()?;
            (count <= data.available() / size).then(|| {
                (0..count)
                    .map(|_| data.read_primitive(primitive))
                    .collect::<Vec<_>>()
            })
        })?;
        Ok(elements.map_or(DexValue::Null, |elements| {
            self.allocate_filled_array(array_descriptor.to_owned(), elements)
        }))
    }

    // cite: frameworks-base Parcel.java#writeString16Array
    pub(super) fn write_parcel_strings(&self, parcel: &DexValue, array: &DexValue) -> Result<()> {
        if is_null(array) {
            return self.with_parcel(parcel, |data| data.write_i32(-1));
        }
        for element in self.write_parcel_count(parcel, array)? {
            let text = self.string_text(&element);
            self.with_parcel(parcel, |data| data.write_string(text.as_deref()))?;
        }
        Ok(())
    }

    // cite: frameworks-base Parcel.java#createString16Array, createStringArrayList
    pub(super) fn read_parcel_strings(&self, parcel: &DexValue) -> Result<Option<Vec<DexValue>>> {
        self.with_parcel(parcel, |data| {
            let count = data.read_i32();
            (count >= 0).then(|| {
                (0..count)
                    .map(|_| {
                        data.read_string()
                            .map_or(DexValue::Null, |text| DexValue::String(Rc::from(text)))
                    })
                    .collect()
            })
        })
    }

    // cite: frameworks-base TextUtils.java#writeToParcel
    fn write_char_sequence(
        &self,
        parcel: &DexValue,
        value: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let is_styled = value_class_descriptor(value)
            .is_some_and(|class| self.descriptor_matches_type(class, "Landroid/text/Spanned;"));
        if is_styled {
            return Err(not_parcelled("styled text"));
        }
        let text = if is_null(value) {
            None
        } else {
            let text = guest!(self.try_java_method(value, "toString", &[], STRING, &[], depth));
            self.string_text(&text)
        };
        self.with_parcel(parcel, |data| {
            data.write_i32(1);
            data.write_string8(text.as_deref());
        })?;
        Ok(Ok(()))
    }

    // cite: frameworks-base TextUtils.java#CHAR_SEQUENCE_CREATOR
    fn read_char_sequence(&self, parcel: &DexValue) -> Result<DexValue> {
        match self.with_parcel(parcel, |data| (data.read_i32(), data.read_string8()))? {
            (_, None) => Ok(DexValue::Null),
            (1, Some(text)) => Ok(DexValue::String(Rc::from(text))),
            _ => Err(not_parcelled("styled text")),
        }
    }

    // cite: frameworks-base Parcel.java#writeList
    pub(super) fn write_parcel_list(
        &self,
        parcel: &DexValue,
        list: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let elements = guest!(self.write_parcel_list_count(parcel, list, depth));
        for element in elements {
            guest!(self.write_parcel_value(parcel, &element, depth));
        }
        Ok(Ok(()))
    }

    pub(super) fn write_parcel_list_count(
        &self,
        parcel: &DexValue,
        list: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<Vec<DexValue>>> {
        if is_null(list) {
            self.with_parcel(parcel, |data| data.write_i32(-1))?;
            return Ok(Ok(Vec::new()));
        }
        let elements = guest!(self.java_collection_values(list, depth));
        self.with_parcel(parcel, |data| data.write_i32(elements.len() as i32))?;
        Ok(Ok(elements))
    }

    // cite: frameworks-base Parcel.java#writeParcelable, writeParcelableCreator
    pub(super) fn write_parcelable(
        &self,
        parcel: &DexValue,
        value: &DexValue,
        flags: i32,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let name = value_class_descriptor(value).and_then(descriptor_to_java_name);
        self.with_parcel(parcel, |data| data.write_string(name.as_deref()))?;
        if name.is_none() {
            return Ok(Ok(()));
        }
        self.write_object_to_parcel(parcel, value, flags, depth)
    }

    // cite: frameworks-base Parcel.java#writeTypedObject
    pub(super) fn write_typed_object(
        &self,
        parcel: &DexValue,
        value: &DexValue,
        flags: i32,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let is_present = !is_null(value);
        self.with_parcel(parcel, |data| data.write_i32(i32::from(is_present)))?;
        if !is_present {
            return Ok(Ok(()));
        }
        self.write_object_to_parcel(parcel, value, flags, depth)
    }

    // cite: frameworks-base Parcelable.java#writeToParcel
    fn write_object_to_parcel(
        &self,
        parcel: &DexValue,
        value: &DexValue,
        flags: i32,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        let arguments = [parcel.clone(), DexValue::Int(flags)];
        guest!(self.try_java_method(
            value,
            "writeToParcel",
            &[PARCEL, "I"],
            "V",
            &arguments,
            depth
        ));
        Ok(Ok(()))
    }

    // cite: frameworks-base Parcel.java#readTypedObject
    pub(super) fn read_typed_object(
        &self,
        parcel: &DexValue,
        creator: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        if self.with_parcel(parcel, ParcelData::read_i32)? == 0 {
            return Ok(Ok(DexValue::Null));
        }
        self.try_java_method(
            creator,
            "createFromParcel",
            &[PARCEL],
            OBJECT,
            std::slice::from_ref(parcel),
            depth,
        )
    }

    // cite: frameworks-base Parcel.java#writeBundle, writeArrayMapInternal
    // cite: frameworks-base BaseBundle.java#writeToParcelInner
    pub(crate) fn write_bundle(
        &self,
        parcel: &DexValue,
        bundle: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<()>> {
        if is_null(bundle) {
            self.with_parcel(parcel, |data| data.write_i32(-1))?;
            return Ok(Ok(()));
        }
        let entries = self.bundle_entries_in_map_order(bundle);
        if entries.is_empty() {
            self.with_parcel(parcel, |data| data.write_i32(0))?;
            return Ok(Ok(()));
        }
        let (length_at, start) = self.with_parcel(parcel, |data| {
            let length_at = data.position();
            data.write_i32(-1);
            data.write_i32(BUNDLE_MAGIC);
            let start = data.position();
            data.write_i32(entries.len() as i32);
            (length_at, start)
        })?;
        for (key, value) in entries {
            self.with_parcel(parcel, |data| data.write_string(Some(&key)))?;
            guest!(self.write_parcel_value(parcel, &value, depth));
        }
        self.with_parcel(parcel, |data| data.fill_length(length_at, start))?;
        Ok(Ok(()))
    }

    // cite: frameworks-base ArrayMap.java#indexOf, put
    // cite: libcore String.java#hashCode
    fn bundle_entries_in_map_order(&self, bundle: &DexValue) -> Vec<(String, DexValue)> {
        let bundle_key = map_identity_key(bundle);
        let mut entries: Vec<(String, DexValue)> = self
            .framework()
            .collections
            .borrow()
            .bundle_entries
            .iter()
            .filter(|((owner, _), _)| owner == &bundle_key)
            .map(|((_, key), value)| (key.clone(), value.clone()))
            .collect();
        entries.sort_by_cached_key(|(key, _)| {
            let hash = key.encode_utf16().fold(0i32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(i32::from(unit))
            });
            (hash, key.clone())
        });
        entries
    }

    // cite: frameworks-base Parcel.java#readBundle, readArrayMap
    // cite: frameworks-base BaseBundle.java#readFromParcelInner
    pub(crate) fn read_bundle(
        &self,
        parcel: &DexValue,
        loader: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let length = self.with_parcel(parcel, ParcelData::read_i32)?;
        if length < 0 {
            return Ok(Ok(DexValue::Null));
        }
        let bundle = self.allocate_object(BUNDLE.to_owned());
        let mut value_loader = DexValue::Reference(Rc::from(APP_CLASS_LOADER));
        if !is_null(loader) {
            value_loader = loader.clone();
            self.write_stored_instance_field(&bundle, &bundle_class_loader_field(), loader.clone());
        }
        if length == 0 {
            return Ok(Ok(bundle));
        }
        let (magic, start) = self.with_parcel(parcel, |data| (data.read_i32(), data.position()))?;
        if length % 4 != 0 || !matches!(magic, BUNDLE_MAGIC | BUNDLE_MAGIC_NATIVE) {
            return self.thrown(
                "Ljava/lang/IllegalStateException;",
                format!("Bad Bundle in parcel: length {length}, magic number 0x{magic:x}"),
            );
        }
        let bundle_key = map_identity_key(&bundle);
        for _ in 0..self.with_parcel(parcel, ParcelData::read_i32)? {
            let Some(key) = self.with_parcel(parcel, ParcelData::read_string)? else {
                return Err(not_parcelled("a null Bundle key"));
            };
            let value = guest!(self.read_parcel_value(parcel, &value_loader, depth));
            self.framework()
                .collections
                .borrow_mut()
                .bundle_entries
                .insert((bundle_key.clone(), key), value);
        }
        self.with_parcel(parcel, |data| data.set_position(start + length as usize))?;
        Ok(Ok(bundle))
    }

    // cite: frameworks-base Parcel.java#readValue, readHashMapInternal, readSparseArrayInternal, readParcelableArrayInternal, readArrayInternal, readCharSequenceArray, readSize, readSizeF
    pub(super) fn read_parcel_value(
        &self,
        parcel: &DexValue,
        loader: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let value_type = self.with_parcel(parcel, |data| {
            let value_type = data.read_i32();
            if is_length_prefixed(value_type) {
                data.read_i32();
            }
            value_type
        })?;
        let read_count = || {
            let count = self.with_parcel(parcel, ParcelData::read_i32)?;
            Ok::<_, FenestraError>((count >= 0).then_some(0..count))
        };
        let value = match value_type {
            VAL_NULL => DexValue::Null,
            VAL_STRING => self
                .with_parcel(parcel, ParcelData::read_string)?
                .map_or(DexValue::Null, |text| DexValue::String(Rc::from(text))),
            VAL_CHARSEQUENCE => self.read_char_sequence(parcel)?,
            VAL_BUNDLE => return self.read_bundle(parcel, loader, depth),
            VAL_PARCELABLE => return self.read_parcelable(parcel, loader, depth),
            VAL_LIST => return self.read_parcel_list(parcel, loader, depth),
            VAL_STRINGARRAY => self
                .read_parcel_strings(parcel)?
                .map_or(DexValue::Null, |strings| {
                    self.allocate_filled_array("[Ljava/lang/String;".to_owned(), strings)
                }),
            VAL_PARCELABLEARRAY | VAL_OBJECTARRAY | VAL_CHARSEQUENCEARRAY => {
                let Some(indexes) = read_count()? else {
                    return Ok(Ok(DexValue::Null));
                };
                let mut elements = Vec::new();
                for _ in indexes {
                    elements.push(match value_type {
                        VAL_PARCELABLEARRAY => guest!(self.read_parcelable(parcel, loader, depth)),
                        VAL_OBJECTARRAY => guest!(self.read_parcel_value(parcel, loader, depth)),
                        _ => self.read_char_sequence(parcel)?,
                    });
                }
                let element = match value_type {
                    VAL_PARCELABLEARRAY => "[Landroid/os/Parcelable;",
                    VAL_OBJECTARRAY => "[Ljava/lang/Object;",
                    _ => "[Ljava/lang/CharSequence;",
                };
                self.allocate_filled_array(element.to_owned(), elements)
            }
            VAL_MAP => {
                let Some(indexes) = read_count()? else {
                    return Ok(Ok(DexValue::Null));
                };
                let mut pairs = Vec::new();
                for _ in indexes {
                    let key = guest!(self.read_parcel_value(parcel, loader, depth));
                    pairs.push((key, guest!(self.read_parcel_value(parcel, loader, depth))));
                }
                self.new_java_map("Ljava/util/HashMap;", pairs, depth)?
            }
            VAL_SPARSEARRAY => {
                let Some(indexes) = read_count()? else {
                    return Ok(Ok(DexValue::Null));
                };
                let array = self.new_java_object(SPARSE_ARRAY, &[], &[], depth)?;
                for _ in indexes {
                    let key = self.with_parcel(parcel, |data| data.read_primitive("I"))?;
                    let entry = [key, guest!(self.read_parcel_value(parcel, loader, depth))];
                    self.call_java_method(&array, "append", &["I", OBJECT], "V", &entry, depth)?;
                }
                array
            }
            VAL_IBINDER => {
                return self.try_java_method(
                    parcel,
                    "readStrongBinder",
                    &[],
                    "Landroid/os/IBinder;",
                    &[],
                    depth,
                )
            }
            VAL_SIZE | VAL_SIZEF => {
                let (class, primitive) = if value_type == VAL_SIZE {
                    ("Landroid/util/Size;", "I")
                } else {
                    ("Landroid/util/SizeF;", "F")
                };
                let sides = self.with_parcel(parcel, |data| {
                    [
                        data.read_primitive(primitive),
                        data.read_primitive(primitive),
                    ]
                })?;
                self.new_java_object(class, &[primitive, primitive], &sides, depth)?
            }
            VAL_SERIALIZABLE => return Err(not_parcelled("a Serializable object")),
            VAL_SPARSEBOOLEANARRAY => return Err(not_parcelled("a SparseBooleanArray")),
            VAL_PERSISTABLEBUNDLE => return Err(not_parcelled("a PersistableBundle")),
            _ => {
                if let Some(array) = primitive_array(value_type) {
                    self.read_primitive_array(parcel, array)?
                } else if let Some(primitive) = boxed_primitive(value_type) {
                    let value = self.with_parcel(parcel, |data| data.read_primitive(primitive))?;
                    box_reflected_field_value(&primitive_field(primitive), value)
                        .ok_or_else(|| not_parcelled("a boxed value of an unknown form"))?
                } else {
                    return self.thrown(
                        "Landroid/os/BadParcelableException;",
                        format!("Parcel: Unmarshalling unknown type code {value_type}"),
                    );
                }
            }
        };
        Ok(Ok(value))
    }

    // cite: frameworks-base Parcel.java#readArrayListInternal
    pub(super) fn read_parcel_list(
        &self,
        parcel: &DexValue,
        loader: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let count = self.with_parcel(parcel, ParcelData::read_i32)?;
        if count < 0 {
            return Ok(Ok(DexValue::Null));
        }
        let mut elements = Vec::new();
        for _ in 0..count {
            elements.push(guest!(self.read_parcel_value(parcel, loader, depth)));
        }
        self.new_array_list(elements, depth).map(Ok)
    }

    // cite: frameworks-base Parcel.java#readParcelableInternal
    pub(super) fn read_parcelable(
        &self,
        parcel: &DexValue,
        loader: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let Some(name) = self.with_parcel(parcel, ParcelData::read_string)? else {
            return Ok(Ok(DexValue::Null));
        };
        let creator = guest!(self.parcelable_creator(&name, loader, depth));
        let takes_loader = value_class_descriptor(&creator)
            .is_some_and(|class| self.descriptor_matches_type(class, CLASS_LOADER_CREATOR));
        if takes_loader {
            return self.try_java_method(
                &creator,
                "createFromParcel",
                &[PARCEL, "Ljava/lang/ClassLoader;"],
                OBJECT,
                &[parcel.clone(), loader.clone()],
                depth,
            );
        }
        self.try_java_method(
            &creator,
            "createFromParcel",
            &[PARCEL],
            OBJECT,
            std::slice::from_ref(parcel),
            depth,
        )
    }

    // cite: frameworks-base Parcel.java#readParcelableCreatorInternal
    fn parcelable_creator(
        &self,
        name: &str,
        loader: &DexValue,
        depth: usize,
    ) -> Result<GuestFlow<DexValue>> {
        let bad = |problem: &str| {
            self.thrown(
                "Landroid/os/BadParcelableException;",
                format!("{problem} {name}"),
            )
        };
        let class = self.class_for_name_with_loader(
            &DexInvocation {
                kind: DexInvokeKind::Static,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: smallvec::smallvec![
                    DexValue::String(Rc::from(name)),
                    DexValue::Int(0),
                    loader.clone(),
                ],
            },
            depth,
        )?;
        let DexExecutionResult::Value(class) = class else {
            return bad("ClassNotFoundException when unmarshalling:");
        };
        let descriptor = class_reference_descriptor_from_value(&class).unwrap_or_default();
        if !self.descriptor_matches_type(descriptor, "Landroid/os/Parcelable;") {
            return bad("Parcelable protocol requires subclassing from Parcelable on class");
        }
        let field = self.try_java_method(
            &class,
            "getField",
            &[STRING],
            "Ljava/lang/reflect/Field;",
            &[DexValue::String(Rc::from("CREATOR"))],
            depth,
        )?;
        let Ok(field) = field else {
            if self.load_class(descriptor).is_none() {
                return Err(not_parcelled(descriptor));
            }
            return bad(
                "Parcelable protocol requires a Parcelable.Creator object called CREATOR on class",
            );
        };
        let creator = guest!(self.try_java_method(
            &field,
            "get",
            &[OBJECT],
            OBJECT,
            &[DexValue::Null],
            depth
        ));
        let is_creator = value_class_descriptor(&creator)
            .is_some_and(|class| self.descriptor_matches_type(class, CREATOR));
        if !is_creator {
            return bad("Parcelable protocol requires a non-null Parcelable.Creator object called CREATOR on class");
        }
        Ok(Ok(creator))
    }
}
