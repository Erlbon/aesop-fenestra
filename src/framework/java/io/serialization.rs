use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::{FrameworkCall, FrameworkRegistry, MethodSpec};

// cite: libcore ObjectInputStream.java#bytesToFloats, bytesToDoubles
// cite: libcore ObjectOutputStream.java#floatsToBytes, doublesToBytes
// cite: libcore ObjectStreamClass.java#hasStaticInitializer
pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    (
        "Ljava/io/ObjectInputStream;",
        &[
            MethodSpec {
                name: "bytesToFloats",
                proto: "([BI[FII)V",
                handler: |call| from_bytes(call, 4),
            },
            MethodSpec {
                name: "bytesToDoubles",
                proto: "([BI[DII)V",
                handler: |call| from_bytes(call, 8),
            },
        ],
    ),
    (
        "Ljava/io/ObjectOutputStream;",
        &[
            MethodSpec {
                name: "floatsToBytes",
                proto: "([FI[BII)V",
                handler: |call| to_bytes(call, 4),
            },
            MethodSpec {
                name: "doublesToBytes",
                proto: "([DI[BII)V",
                handler: |call| to_bytes(call, 8),
            },
        ],
    ),
    (
        "Ljava/io/ObjectStreamClass;",
        &[MethodSpec {
            name: "hasStaticInitializer",
            proto: "(Ljava/lang/Class;Z)Z",
            handler: has_static_initializer,
        }],
    ),
];

fn array_and_start<'a>(call: &FrameworkCall<'a>, index: usize) -> Option<(&'a DexValue, i32)> {
    match (call.arg(index)?, call.arg(index + 1)?) {
        (array, DexValue::Int(start)) => Some((array, *start)),
        _ => None,
    }
}

fn converted(
    call: &FrameworkCall<'_>,
    convert: impl Fn(&DexValue, i32, &DexValue, i32) -> Option<()>,
    steps: (i32, i32),
) -> Result<Option<DexExecutionResult>> {
    let (Some((source, source_start)), Some((target, target_start)), Some(DexValue::Int(count))) = (
        array_and_start(call, 0),
        array_and_start(call, 2),
        call.arg(4),
    ) else {
        return Ok(None);
    };
    Ok((0..*count)
        .try_for_each(|index| {
            convert(
                source,
                source_start + index * steps.0,
                target,
                target_start + index * steps.1,
            )
        })
        .map(|()| DexExecutionResult::Void))
}

fn from_bytes(call: &FrameworkCall<'_>, size: i32) -> Result<Option<DexExecutionResult>> {
    let vm = call.vm();
    let convert = |source: &DexValue, at: i32, target: &DexValue, index: i32| {
        let bits = (at..at + size).try_fold(0u64, |bits, at| {
            match vm.read_array_value(source, at)? {
                DexValue::Int(byte) => Some(bits << 8 | u64::from(byte as u8)),
                _ => None,
            }
        })?;
        let value = if size == 4 {
            DexValue::Float(f32::from_bits(bits as u32))
        } else {
            DexValue::Long(bits as i64)
        };
        vm.write_array_value(target, index, value)
    };
    converted(call, convert, (size, 1))
}

fn to_bytes(call: &FrameworkCall<'_>, size: i32) -> Result<Option<DexExecutionResult>> {
    let vm = call.vm();
    let convert = |source: &DexValue, index: i32, target: &DexValue, at: i32| {
        let bits = match vm.read_array_value(source, index)? {
            DexValue::Float(value) => u64::from(value.to_bits()),
            DexValue::Long(bits) => bits as u64,
            _ => return None,
        };
        (0..size).try_for_each(|byte| {
            let value = (bits >> (8 * (size - 1 - byte))) as i8;
            vm.write_array_value(target, at + byte, DexValue::Int(value.into()))
        })
    };
    converted(call, convert, (1, size))
}

fn has_static_initializer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(class), Some(DexValue::Int(inherit))) = (
        call.arg(0).and_then(class_reference_descriptor_from_value),
        call.arg(1),
    ) else {
        return Ok(None);
    };
    let mut current = Some(class.to_owned());
    while let Some(class) = current {
        if FrameworkRegistry::global().is_framework_class(&class) {
            break;
        }
        let initializer = DexMethodId {
            class_descriptor: class.clone(),
            name: "<clinit>".to_owned(),
            proto: DexProto {
                shorty: String::new(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        if call.vm().resolve_exact_method(&initializer)?.is_some() {
            return Ok(Some(DexExecutionResult::Int(1)));
        }
        current = call
            .vm()
            .superclass_descriptor(&class)
            .filter(|_| *inherit != 0);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}
