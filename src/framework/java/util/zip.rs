use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

const CRC32: &str = "Ljava/util/zip/CRC32;";
const CHECKSUM: &str = "Ljava/util/zip/Checksum;";

const CRC32_POLYNOMIAL: u32 = 0xEDB8_8320;

const CRC32_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: crc32_init,
    },
    MethodSpec {
        name: "update",
        proto: "(I)V",
        handler: crc32_update_byte,
    },
    MethodSpec {
        name: "update",
        proto: "([B)V",
        handler: crc32_update_bytes,
    },
    MethodSpec {
        name: "update",
        proto: "([BII)V",
        handler: crc32_update_slice,
    },
    MethodSpec {
        name: "getValue",
        proto: "()J",
        handler: crc32_get_value,
    },
    MethodSpec {
        name: "reset",
        proto: "()V",
        handler: crc32_init,
    },
];

const CHECKSUM_METHODS: &[MethodSpec] = CRC32_METHODS.split_at(1).1;

// cite: libcore CRC32.java#CRC32, update, getValue, reset
// cite: libcore Checksum.java#Checksum
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: CHECKSUM,
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CHECKSUM_METHODS,
    },
    FrameworkClassSpec {
        descriptor: CRC32,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[CHECKSUM],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: CRC32_METHODS,
    },
];

fn crc_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: CRC32.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "crc".to_owned(),
    }
}

// cite: libcore CRC32.java#update
fn crc32_extend(crc: u32, bytes: &[u8]) -> u32 {
    let mut value = !crc;
    for byte in bytes {
        value ^= u32::from(*byte);
        for _ in 0..8 {
            value = if value & 1 == 1 {
                (value >> 1) ^ CRC32_POLYNOMIAL
            } else {
                value >> 1
            };
        }
    }
    !value
}

fn read_crc(call: &FrameworkCall<'_>, receiver: &DexValue) -> u32 {
    match call.read_field(receiver, &crc_field()) {
        Some(DexValue::Int(value)) => value as u32,
        _ => 0,
    }
}

fn extend_crc(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    bytes: &[u8],
) -> Result<Option<DexExecutionResult>> {
    let crc = crc32_extend(read_crc(call, receiver), bytes);
    let written = call.write_field(receiver, &crc_field(), DexValue::Int(crc as i32));
    Ok(written.then_some(DexExecutionResult::Void))
}

fn crc32_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let written = call.write_field(&receiver, &crc_field(), DexValue::Int(0));
    Ok(written.then_some(DexExecutionResult::Void))
}

fn crc32_update_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(DexValue::Int(byte))) = (call.arg(0).cloned(), call.arg(1).cloned())
    else {
        return Ok(None);
    };
    extend_crc(call, &receiver, &[byte as u8])
}

fn crc32_update_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(array)) = (call.arg(0).cloned(), call.arg(1).cloned()) else {
        return Ok(None);
    };
    let bytes = array_bytes(call, &array);
    extend_crc(call, &receiver, &bytes)
}

fn crc32_update_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(array), Some(DexValue::Int(offset)), Some(DexValue::Int(length))) = (
        call.arg(0).cloned(),
        call.arg(1).cloned(),
        call.arg(2).cloned(),
        call.arg(3).cloned(),
    ) else {
        return Ok(None);
    };
    let bytes = array_bytes(call, &array);
    let (Ok(start), Ok(count)) = (usize::try_from(offset), usize::try_from(length)) else {
        return Ok(None);
    };
    let Some(slice) = start
        .checked_add(count)
        .and_then(|end| bytes.get(start..end))
    else {
        return Ok(None);
    };
    extend_crc(call, &receiver, slice)
}

fn crc32_get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(i64::from(
        read_crc(call, &receiver),
    )))))
}

fn array_bytes(call: &FrameworkCall<'_>, array: &DexValue) -> Vec<u8> {
    call.vm()
        .array_to_vec(array)
        .unwrap_or_default()
        .into_iter()
        .map(|value| match value {
            DexValue::Int(byte) => byte as u8,
            _ => 0,
        })
        .collect()
}
