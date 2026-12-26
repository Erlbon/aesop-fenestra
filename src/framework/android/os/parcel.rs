use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::state::{ParcelData, StrongBinder, EXCEPTION_CODES};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

use super::binder_proxy::{new_proxy, proxy_handle};
use super::parcel_value::is_null;

const STRICT_MODE_PENALTY_GATHER: i32 = i32::MIN;
const UNSET_WORK_SOURCE: i32 = -1;
const HEADER: i32 = i32::from_be_bytes(*b"SYST");

// cite: frameworks-base Parcel.java#Parcel
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/os/Parcel;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Parcel.java#obtain
        MethodSpec {
            name: "obtain",
            proto: "()Landroid/os/Parcel;",
            handler: obtain,
        },
        // cite: frameworks-base Parcel.java#recycle
        MethodSpec {
            name: "recycle",
            proto: "()V",
            handler: recycle,
        },
        // cite: frameworks-base Parcel.java#dataSize
        MethodSpec {
            name: "dataSize",
            proto: "()I",
            handler: data_size,
        },
        // cite: frameworks-base Parcel.java#dataAvail
        MethodSpec {
            name: "dataAvail",
            proto: "()I",
            handler: data_avail,
        },
        // cite: frameworks-base Parcel.java#dataPosition
        MethodSpec {
            name: "dataPosition",
            proto: "()I",
            handler: data_position,
        },
        // cite: frameworks-base Parcel.java#setDataPosition
        MethodSpec {
            name: "setDataPosition",
            proto: "(I)V",
            handler: set_data_position,
        },
        // cite: frameworks-base Parcel.java#writeInt
        MethodSpec {
            name: "writeInt",
            proto: "(I)V",
            handler: write_int,
        },
        // cite: frameworks-base Parcel.java#readInt
        MethodSpec {
            name: "readInt",
            proto: "()I",
            handler: read_int,
        },
        // cite: frameworks-base Parcel.java#writeLong
        MethodSpec {
            name: "writeLong",
            proto: "(J)V",
            handler: write_long,
        },
        // cite: frameworks-base Parcel.java#readLong
        MethodSpec {
            name: "readLong",
            proto: "()J",
            handler: read_long,
        },
        // cite: frameworks-base Parcel.java#writeFloat
        MethodSpec {
            name: "writeFloat",
            proto: "(F)V",
            handler: write_float,
        },
        // cite: frameworks-base Parcel.java#readFloat
        MethodSpec {
            name: "readFloat",
            proto: "()F",
            handler: read_float,
        },
        // cite: frameworks-base Parcel.java#writeDouble
        MethodSpec {
            name: "writeDouble",
            proto: "(D)V",
            handler: write_long,
        },
        // cite: frameworks-base Parcel.java#readDouble
        MethodSpec {
            name: "readDouble",
            proto: "()D",
            handler: read_long,
        },
        // cite: frameworks-base Parcel.java#writeByte
        MethodSpec {
            name: "writeByte",
            proto: "(B)V",
            handler: write_int,
        },
        // cite: frameworks-base Parcel.java#readByte
        MethodSpec {
            name: "readByte",
            proto: "()B",
            handler: read_byte,
        },
        // cite: frameworks-base Parcel.java#writeString
        MethodSpec {
            name: "writeString",
            proto: "(Ljava/lang/String;)V",
            handler: write_string,
        },
        // cite: frameworks-base Parcel.java#readString
        MethodSpec {
            name: "readString",
            proto: "()Ljava/lang/String;",
            handler: read_string,
        },
        // cite: frameworks-base Parcel.java#writeByteArray
        MethodSpec {
            name: "writeByteArray",
            proto: "([B)V",
            handler: write_array,
        },
        // cite: frameworks-base Parcel.java#readByteArray
        MethodSpec {
            name: "readByteArray",
            proto: "([B)V",
            handler: read_array,
        },
        // cite: frameworks-base Parcel.java#createByteArray
        MethodSpec {
            name: "createByteArray",
            proto: "()[B",
            handler: create_array,
        },
        // cite: frameworks-base Parcel.java#writeIntArray
        MethodSpec {
            name: "writeIntArray",
            proto: "([I)V",
            handler: write_array,
        },
        // cite: frameworks-base Parcel.java#readIntArray
        MethodSpec {
            name: "readIntArray",
            proto: "([I)V",
            handler: read_array,
        },
        // cite: frameworks-base Parcel.java#createIntArray
        MethodSpec {
            name: "createIntArray",
            proto: "()[I",
            handler: create_array,
        },
        // cite: frameworks-base Parcel.java#writeStringArray
        MethodSpec {
            name: "writeStringArray",
            proto: "([Ljava/lang/String;)V",
            handler: write_string_array,
        },
        // cite: frameworks-base Parcel.java#createStringArray
        MethodSpec {
            name: "createStringArray",
            proto: "()[Ljava/lang/String;",
            handler: create_string_array,
        },
        // cite: frameworks-base Parcel.java#writeStringList
        MethodSpec {
            name: "writeStringList",
            proto: "(Ljava/util/List;)V",
            handler: write_string_list,
        },
        // cite: frameworks-base Parcel.java#createStringArrayList
        MethodSpec {
            name: "createStringArrayList",
            proto: "()Ljava/util/ArrayList;",
            handler: create_string_array_list,
        },
        // cite: frameworks-base Parcel.java#writeTypedArray
        MethodSpec {
            name: "writeTypedArray",
            proto: "([Landroid/os/Parcelable;I)V",
            handler: write_typed_array,
        },
        // cite: frameworks-base Parcel.java#createTypedArray
        MethodSpec {
            name: "createTypedArray",
            proto: "(Landroid/os/Parcelable$Creator;)[Ljava/lang/Object;",
            handler: create_typed_array,
        },
        // cite: frameworks-base Parcel.java#writeTypedList
        MethodSpec {
            name: "writeTypedList",
            proto: "(Ljava/util/List;)V",
            handler: write_typed_list,
        },
        // cite: frameworks-base Parcel.java#createTypedArrayList
        MethodSpec {
            name: "createTypedArrayList",
            proto: "(Landroid/os/Parcelable$Creator;)Ljava/util/ArrayList;",
            handler: create_typed_array_list,
        },
        // cite: frameworks-base Parcel.java#writeValue
        MethodSpec {
            name: "writeValue",
            proto: "(Ljava/lang/Object;)V",
            handler: write_value,
        },
        // cite: frameworks-base Parcel.java#readValue
        MethodSpec {
            name: "readValue",
            proto: "(Ljava/lang/ClassLoader;)Ljava/lang/Object;",
            handler: read_value,
        },
        // cite: frameworks-base Parcel.java#writeList
        MethodSpec {
            name: "writeList",
            proto: "(Ljava/util/List;)V",
            handler: write_list,
        },
        // cite: frameworks-base Parcel.java#readArrayList
        MethodSpec {
            name: "readArrayList",
            proto: "(Ljava/lang/ClassLoader;)Ljava/util/ArrayList;",
            handler: read_array_list,
        },
        // cite: frameworks-base Parcel.java#writeParcelable
        MethodSpec {
            name: "writeParcelable",
            proto: "(Landroid/os/Parcelable;I)V",
            handler: write_parcelable,
        },
        // cite: frameworks-base Parcel.java#readParcelable
        MethodSpec {
            name: "readParcelable",
            proto: "(Ljava/lang/ClassLoader;)Landroid/os/Parcelable;",
            handler: read_parcelable,
        },
        // cite: frameworks-base Parcel.java#writeBundle
        MethodSpec {
            name: "writeBundle",
            proto: "(Landroid/os/Bundle;)V",
            handler: write_bundle,
        },
        // cite: frameworks-base Parcel.java#readBundle
        MethodSpec {
            name: "readBundle",
            proto: "()Landroid/os/Bundle;",
            handler: read_bundle,
        },
        // cite: frameworks-base Parcel.java#marshall
        MethodSpec {
            name: "marshall",
            proto: "()[B",
            handler: marshall,
        },
        // cite: frameworks-base Parcel.java#unmarshall
        MethodSpec {
            name: "unmarshall",
            proto: "([BII)V",
            handler: unmarshall,
        },
        // cite: frameworks-base Parcel.java#writeStrongBinder
        MethodSpec {
            name: "writeStrongBinder",
            proto: "(Landroid/os/IBinder;)V",
            handler: write_strong_binder,
        },
        // cite: frameworks-base Parcel.java#readStrongBinder
        MethodSpec {
            name: "readStrongBinder",
            proto: "()Landroid/os/IBinder;",
            handler: read_strong_binder,
        },
        // cite: frameworks-base Parcel.java#writeInterfaceToken
        MethodSpec {
            name: "writeInterfaceToken",
            proto: "(Ljava/lang/String;)V",
            handler: write_interface_token,
        },
        // cite: frameworks-base Parcel.java#enforceInterface
        MethodSpec {
            name: "enforceInterface",
            proto: "(Ljava/lang/String;)V",
            handler: enforce_interface,
        },
        // cite: frameworks-base Parcel.java#writeNoException
        MethodSpec {
            name: "writeNoException",
            proto: "()V",
            handler: write_no_exception,
        },
        // cite: frameworks-base Parcel.java#readException
        MethodSpec {
            name: "readException",
            proto: "()V",
            handler: read_exception,
        },
    ],
}];

fn with_parcel<R>(
    call: &FrameworkCall<'_>,
    operation: impl FnOnce(&mut ParcelData) -> R,
) -> Option<R> {
    call.vm().with_parcel(call.arg(0)?, operation).ok()
}

fn value_result(value: DexValue) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(value)))
}

fn int_result(value: Option<i32>) -> Result<Option<DexExecutionResult>> {
    Ok(value.map(DexExecutionResult::Int))
}

fn void_result(done: Option<()>) -> Result<Option<DexExecutionResult>> {
    Ok(done.map(|()| DexExecutionResult::Void))
}

fn obtain(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let parcel = call.alloc_object("Landroid/os/Parcel;");
    call.parcel_mut()
        .parcels
        .insert_value(&parcel, ParcelData::default());
    Ok(Some(DexExecutionResult::Value(parcel)))
}

fn recycle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void_result(with_parcel(call, ParcelData::clear))
}

fn data_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    int_result(with_parcel(call, |parcel| parcel.size() as i32))
}

fn data_avail(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    int_result(with_parcel(call, |parcel| parcel.available() as i32))
}

fn data_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    int_result(with_parcel(call, |parcel| parcel.position() as i32))
}

fn set_data_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(position)) = call.arg(1) else {
        return Ok(None);
    };
    let position = *position as usize;
    void_result(with_parcel(call, |parcel| parcel.set_position(position)))
}

fn write_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(value)) = call.arg(1) else {
        return Ok(None);
    };
    let value = *value;
    void_result(with_parcel(call, |parcel| parcel.write_i32(value)))
}

fn read_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    int_result(with_parcel(call, ParcelData::read_i32))
}

// cite: frameworks-base Parcel.java#readByte
fn read_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    int_result(with_parcel(call, |parcel| {
        i32::from(parcel.read_i32() as i8)
    }))
}

fn write_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(1) else {
        return Ok(None);
    };
    let value = *value;
    void_result(with_parcel(call, |parcel| parcel.write_i64(value)))
}

fn read_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(with_parcel(call, ParcelData::read_i64)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn write_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Float(value)) = call.arg(1) else {
        return Ok(None);
    };
    let bits = value.to_bits() as i32;
    void_result(with_parcel(call, |parcel| parcel.write_i32(bits)))
}

fn read_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(
        with_parcel(call, |parcel| f32::from_bits(parcel.read_i32() as u32))
            .map(|value| DexExecutionResult::Value(DexValue::Float(value))),
    )
}

fn write_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let text = match call.arg(1) {
        Some(DexValue::String(text)) => Some(text.to_string()),
        Some(value) if is_null(value) => None,
        _ => return Ok(None),
    };
    void_result(with_parcel(call, |parcel| {
        parcel.write_string(text.as_deref());
    }))
}

fn read_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(text) = with_parcel(call, ParcelData::read_string) else {
        return Ok(None);
    };
    value_result(text.map_or(DexValue::Null, |text| DexValue::String(Rc::from(text))))
}

// cite: frameworks-base Parcel.java#writeByteArray, writeIntArray
fn write_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([parcel, array]), Some(descriptor)) =
        (call.args(), call.method().proto.parameters.first())
    else {
        return Ok(None);
    };
    call.vm().write_primitive_array(parcel, descriptor, array)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Parcel.java#createByteArray, createIntArray
fn create_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel]) = call.args() else {
        return Ok(None);
    };
    value_result(
        call.vm()
            .read_primitive_array(parcel, &call.method().proto.return_type)?,
    )
}

// cite: frameworks-base Parcel.java#readByteArray, readIntArray
fn read_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some([parcel, target]), Some(descriptor)) =
        (call.args(), call.method().proto.parameters.first())
    else {
        return Ok(None);
    };
    let read = call.vm().read_primitive_array(parcel, descriptor)?;
    let elements = call
        .vm()
        .array_to_vec(&read)
        .filter(|elements| call.vm().array_len(target) == Some(elements.len()));
    let Some(elements) = elements else {
        return bad_parcel(call, "bad array lengths");
    };
    for (index, element) in elements.into_iter().enumerate() {
        call.vm().array_set(target, index, element);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn bad_parcel(call: &FrameworkCall<'_>, message: &str) -> Result<Option<DexExecutionResult>> {
    Ok(Some(export!(call.vm().thrown(
        "Ljava/lang/RuntimeException;",
        message.to_owned()
    ))))
}

fn write_string_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, array]) = call.args() else {
        return Ok(None);
    };
    call.vm().write_parcel_strings(parcel, array)?;
    Ok(Some(DexExecutionResult::Void))
}

fn create_string_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel]) = call.args() else {
        return Ok(None);
    };
    let strings = call.vm().read_parcel_strings(parcel)?;
    value_result(strings.map_or(DexValue::Null, |strings| {
        call.alloc_filled_array("[Ljava/lang/String;", strings)
    }))
}

fn write_string_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, list]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    for element in export!(vm.write_parcel_list_count(parcel, list, call.depth() + 1)) {
        let text = vm.string_text(&element);
        vm.with_parcel(parcel, |data| data.write_string(text.as_deref()))?;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn create_string_array_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel]) = call.args() else {
        return Ok(None);
    };
    match call.vm().read_parcel_strings(parcel)? {
        Some(strings) => value_result(call.vm().new_array_list(strings, call.depth() + 1)?),
        None => value_result(DexValue::Null),
    }
}

// cite: frameworks-base Parcel.java#writeTypedArray, writeTypedObject
fn write_typed_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, array, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    if is_null(array) {
        vm.with_parcel(parcel, |data| data.write_i32(-1))?;
        return Ok(Some(DexExecutionResult::Void));
    }
    for element in vm.write_parcel_count(parcel, array)? {
        export!(vm.write_typed_object(parcel, &element, *flags, call.depth() + 1));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Parcel.java#createTypedArray, readTypedObject
fn create_typed_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, creator]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let depth = call.depth() + 1;
    let count = vm.with_parcel(parcel, ParcelData::read_i32)?;
    if count < 0 {
        return value_result(DexValue::Null);
    }
    let array = export!(vm.try_java_method(
        creator,
        "newArray",
        &["I"],
        "[Ljava/lang/Object;",
        &[DexValue::Int(count)],
        depth
    ));
    for index in 0..count as usize {
        let element = export!(vm.read_typed_object(parcel, creator, depth));
        vm.array_set(&array, index, element);
    }
    value_result(array)
}

// cite: frameworks-base Parcel.java#writeTypedList, writeTypedObject
fn write_typed_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, list]) = call.args() else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    for element in export!(call.vm().write_parcel_list_count(parcel, list, depth)) {
        export!(call.vm().write_typed_object(parcel, &element, 0, depth));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Parcel.java#createTypedArrayList, readTypedObject
fn create_typed_array_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, creator]) = call.args() else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    let count = call.vm().with_parcel(parcel, ParcelData::read_i32)?;
    if count < 0 {
        return value_result(DexValue::Null);
    }
    let mut elements = Vec::new();
    for _ in 0..count {
        elements.push(export!(call.vm().read_typed_object(parcel, creator, depth)));
    }
    value_result(call.vm().new_array_list(elements, depth)?)
}

fn write_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, value]) = call.args() else {
        return Ok(None);
    };
    export!(call
        .vm()
        .write_parcel_value(parcel, value, call.depth() + 1));
    Ok(Some(DexExecutionResult::Void))
}

fn read_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, loader]) = call.args() else {
        return Ok(None);
    };
    value_result(export!(call.vm().read_parcel_value(
        parcel,
        loader,
        call.depth() + 1
    )))
}

fn write_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, list]) = call.args() else {
        return Ok(None);
    };
    export!(call.vm().write_parcel_list(parcel, list, call.depth() + 1));
    Ok(Some(DexExecutionResult::Void))
}

fn read_array_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, loader]) = call.args() else {
        return Ok(None);
    };
    value_result(export!(call.vm().read_parcel_list(
        parcel,
        loader,
        call.depth() + 1
    )))
}

fn write_parcelable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, value, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    export!(call
        .vm()
        .write_parcelable(parcel, value, *flags, call.depth() + 1));
    Ok(Some(DexExecutionResult::Void))
}

fn read_parcelable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, loader]) = call.args() else {
        return Ok(None);
    };
    value_result(export!(call.vm().read_parcelable(
        parcel,
        loader,
        call.depth() + 1
    )))
}

fn write_bundle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, bundle]) = call.args() else {
        return Ok(None);
    };
    export!(call.vm().write_bundle(parcel, bundle, call.depth() + 1));
    Ok(Some(DexExecutionResult::Void))
}

fn read_bundle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel]) = call.args() else {
        return Ok(None);
    };
    value_result(export!(call.vm().read_bundle(
        parcel,
        &DexValue::Null,
        call.depth() + 1
    )))
}

// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_marshall
fn marshall(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(bytes) = with_parcel(call, |parcel| parcel.marshalled()) else {
        return Ok(None);
    };
    let Some(bytes) = bytes else {
        return bad_parcel(
            call,
            "Tried to marshall a Parcel that contains objects (binders or FDs).",
        );
    };
    value_result(
        call.alloc_filled_array(
            "[B",
            bytes
                .into_iter()
                .map(|byte| DexValue::Int(i32::from(byte as i8)))
                .collect(),
        ),
    )
}

// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_unmarshall
fn unmarshall(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([parcel, data, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let Ok(length) = usize::try_from(*length) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let bytes: Option<Vec<u8>> = call
        .vm()
        .array_to_vec(data)
        .into_iter()
        .flatten()
        .skip(*offset as usize)
        .take(length)
        .map(|byte| match byte {
            DexValue::Int(byte) => Some(byte as u8),
            _ => None,
        })
        .collect();
    let Some(bytes) = bytes.filter(|bytes| bytes.len() == length) else {
        return Ok(None);
    };
    call.vm()
        .with_parcel(parcel, |parcel| parcel.unmarshall(&bytes))?;
    Ok(Some(DexExecutionResult::Void))
}

fn is_local_binder(call: &FrameworkCall<'_>, value: &DexValue) -> bool {
    let mut class = call.value_class_descriptor(value).map(str::to_owned);
    while let Some(descriptor) = class {
        if descriptor == "Landroid/os/Binder;" {
            return true;
        }
        class = call.vm().superclass_descriptor(&descriptor);
    }
    false
}

// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_writeStrongBinder
fn write_strong_binder(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(binder) = call.arg(1).cloned() else {
        return Ok(None);
    };
    if let Some(handle) = proxy_handle(call, &binder) {
        return void_result(with_parcel(call, |parcel| parcel.write_handle(handle)));
    }
    let cookie = match &binder {
        value if is_null(value) => 0,
        DexValue::Object(object) if is_local_binder(call, &binder) => object.id,
        _ => return Ok(None),
    };
    if cookie != 0 {
        call.parcel_mut().local_binders.insert(cookie, binder);
    }
    void_result(with_parcel(call, |parcel| {
        parcel.write_strong_binder(cookie)
    }))
}

// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_readStrongBinder
fn read_strong_binder(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(found) = with_parcel(call, ParcelData::read_strong_binder) else {
        return Ok(None);
    };
    let binder = match found {
        Some(StrongBinder::Local(cookie)) => call.parcel().local_binders.get(&cookie).cloned(),
        Some(StrongBinder::Handle(handle)) => Some(new_proxy(call.vm(), handle)),
        Some(StrongBinder::Null) | None => None,
    };
    Ok(Some(DexExecutionResult::Value(
        binder.unwrap_or(DexValue::Null),
    )))
}

// cite: frameworks-native Parcel.cpp#writeInterfaceToken
fn write_interface_token(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(descriptor)) = call.arg(1) else {
        return Ok(None);
    };
    let descriptor = descriptor.to_string();
    void_result(with_parcel(call, |parcel| {
        write_interface_token_header(parcel, &descriptor)
    }))
}

// cite: frameworks-native Parcel.cpp#writeInterfaceToken
pub(crate) fn write_interface_token_header(parcel: &mut ParcelData, descriptor: &str) {
    parcel.write_i32(STRICT_MODE_PENALTY_GATHER);
    parcel.write_i32(UNSET_WORK_SOURCE);
    parcel.write_i32(HEADER);
    parcel.write_string(Some(descriptor));
}

// cite: frameworks-native Parcel.cpp#enforceInterface
// cite: frameworks-base android_os_Parcel.cpp#android_os_Parcel_enforceInterface
fn enforce_interface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(descriptor)) = call.arg(1) else {
        return Ok(None);
    };
    let descriptor = descriptor.to_string();
    let Some(valid) = with_parcel(call, |parcel| {
        parcel.read_i32();
        parcel.read_i32();
        let header = parcel.read_i32();
        let actual = parcel.read_string().unwrap_or_default();
        header == HEADER && actual == descriptor
    }) else {
        return Ok(None);
    };
    if valid {
        return Ok(Some(DexExecutionResult::Void));
    }
    Ok(Some(DexExecutionResult::Throw(
        call.alloc_object("Ljava/lang/SecurityException;"),
    )))
}

fn write_no_exception(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    void_result(with_parcel(call, |parcel| parcel.write_i32(0)))
}

// cite: frameworks-base Parcel.java#readException, readExceptionCode, createExceptionOrNull
fn read_exception(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((start, code)) = with_parcel(call, |parcel| (parcel.position(), parcel.read_i32()))
    else {
        return Ok(None);
    };
    if code == 0 {
        return Ok(Some(DexExecutionResult::Void));
    }
    let class = EXCEPTION_CODES
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, class)| *class);
    let unwritten = with_parcel(call, |parcel| {
        let message = parcel.read_string();
        (parcel.read_i32() == 0).then_some(message)
    })
    .flatten();
    let (Some(class), Some(message)) = (class, unwritten) else {
        with_parcel(call, |parcel| parcel.set_position(start));
        return Ok(None);
    };
    let exception = call.alloc_object(class);
    if let Some(message) = message {
        call.write_field(
            &exception,
            &DexFieldId {
                class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                name: "detailMessage".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
            },
            DexValue::String(Rc::from(message)),
        );
    }
    Ok(Some(DexExecutionResult::Throw(exception)))
}
