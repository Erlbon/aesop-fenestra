use std::rc::Rc;

use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{ParcelData, StrongBinder, EXCEPTION_CODES};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

use super::binder_proxy::{new_proxy, proxy_handle};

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
            handler: write_byte_array,
        },
        // cite: frameworks-base Parcel.java#createByteArray
        MethodSpec {
            name: "createByteArray",
            proto: "()[B",
            handler: create_byte_array,
        },
        // cite: frameworks-base Parcel.java#writeIntArray
        MethodSpec {
            name: "writeIntArray",
            proto: "([I)V",
            handler: write_int_array,
        },
        // cite: frameworks-base Parcel.java#createIntArray
        MethodSpec {
            name: "createIntArray",
            proto: "()[I",
            handler: create_int_array,
        },
        // cite: frameworks-base Parcel.java#createTypedArray
        MethodSpec {
            name: "createTypedArray",
            proto: "(Landroid/os/Parcelable$Creator;)[Ljava/lang/Object;",
            handler: create_typed_array,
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
    let receiver = call.arg(0)?;
    let mut state = call.parcel_mut();
    Some(operation(state.parcels.get_value_mut(receiver)?))
}

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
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
    let value = text.map_or(DexValue::Null, |text| DexValue::String(Rc::from(text)));
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Parcel.java#writeByteArray
fn write_byte_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(1).cloned() else {
        return Ok(None);
    };
    if is_null(&array) {
        return void_result(with_parcel(call, |parcel| parcel.write_i32(-1)));
    }
    let Some(values) = call.vm().array_to_vec(&array) else {
        return Ok(None);
    };
    let bytes: Vec<u8> = values
        .iter()
        .map(|value| match value {
            DexValue::Int(byte) => *byte as u8,
            _ => 0,
        })
        .collect();
    void_result(with_parcel(call, |parcel| parcel.write_bytes(&bytes)))
}

fn create_byte_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(bytes) = with_parcel(call, ParcelData::read_bytes) else {
        return Ok(None);
    };
    let value = match bytes {
        Some(bytes) => call.alloc_filled_array(
            "[B",
            bytes
                .into_iter()
                .map(|byte| DexValue::Int(i32::from(byte as i8)))
                .collect(),
        ),
        None => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Parcel.java#writeIntArray
fn write_int_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(1).cloned() else {
        return Ok(None);
    };
    if is_null(&array) {
        return void_result(with_parcel(call, |parcel| parcel.write_i32(-1)));
    }
    let Some(values) = call.vm().array_to_vec(&array) else {
        return Ok(None);
    };
    void_result(with_parcel(call, |parcel| {
        parcel.write_i32(values.len() as i32);
        for value in &values {
            parcel.write_i32(match value {
                DexValue::Int(int) => *int,
                _ => 0,
            });
        }
    }))
}

// cite: frameworks-base Parcel.java#createIntArray
fn create_int_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(values) = with_parcel(call, |parcel| {
        let count = parcel.read_i32();
        if count < 0 || count as usize > parcel.available() >> 2 {
            return None;
        }
        Some((0..count).map(|_| parcel.read_i32()).collect::<Vec<_>>())
    }) else {
        return Ok(None);
    };
    let value = match values {
        Some(values) => {
            call.alloc_filled_array("[I", values.into_iter().map(DexValue::Int).collect())
        }
        None => DexValue::Null,
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: frameworks-base Parcel.java#createTypedArray, readTypedObject
fn create_typed_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(parcel), Some(creator)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let Some(count) = with_parcel(call, ParcelData::read_i32) else {
        return Ok(None);
    };
    if count < 0 {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let Some(creator_class) = call.value_class_descriptor(&creator).map(str::to_owned) else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    let Some(array) = call_creator(
        call,
        &creator_class,
        "newArray",
        "[Ljava/lang/Object;",
        "I",
        &[creator.clone(), DexValue::Int(count)],
        depth,
    )?
    else {
        return Ok(None);
    };
    for index in 0..count as usize {
        let Some(present) = with_parcel(call, ParcelData::read_i32) else {
            return Ok(None);
        };
        if present == 0 {
            continue;
        }
        let Some(element) = call_creator(
            call,
            &creator_class,
            "createFromParcel",
            "Ljava/lang/Object;",
            "Landroid/os/Parcel;",
            &[creator.clone(), parcel.clone()],
            depth,
        )?
        else {
            return Ok(None);
        };
        call.vm().array_set(&array, index, element);
    }
    Ok(Some(DexExecutionResult::Value(array)))
}

fn call_creator(
    call: &FrameworkCall<'_>,
    class: &str,
    name: &str,
    return_type: &str,
    parameter: &str,
    arguments: &[DexValue],
    depth: usize,
) -> Result<Option<DexValue>> {
    let shorty = if parameter == "I" { "LI" } else { "LL" };
    let method = DexMethodId {
        class_descriptor: class.to_owned(),
        name: name.to_owned(),
        proto: DexProto {
            shorty: shorty.to_owned(),
            return_type: return_type.to_owned(),
            parameters: vec![parameter.to_owned()],
        },
    };
    let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(class, &method)?
    else {
        return Ok(None);
    };
    match call
        .vm()
        .execute_method(None, &resolved, Some(arguments), depth)?
    {
        DexExecutionResult::Value(value) => Ok(Some(value)),
        _ => Ok(None),
    }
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
