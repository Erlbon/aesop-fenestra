use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: libcore SecureRandom.java#SecureRandom, next
// cite: libcore Random.java#nextInt, nextBoolean, nextFloat, nextDouble
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/security/SecureRandom;",
    superclass: Some("Ljava/util/Random;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: libcore SecureRandom.java#SecureRandom
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init,
        },
        MethodSpec {
            name: "nextInt",
            proto: "()I",
            handler: next_int,
        },
        MethodSpec {
            name: "nextInt",
            proto: "(I)I",
            handler: next_int_bounded,
        },
        MethodSpec {
            name: "nextBoolean",
            proto: "()Z",
            handler: next_boolean,
        },
        MethodSpec {
            name: "nextFloat",
            proto: "()F",
            handler: next_float,
        },
        MethodSpec {
            name: "nextDouble",
            proto: "()D",
            handler: next_double,
        },
    ],
}];

fn secure_u64() -> Option<u64> {
    let mut bytes = [0u8; 8];
    rustls::crypto::ring::default_provider()
        .secure_random
        .fill(&mut bytes)
        .ok()?;
    Some(u64::from_le_bytes(bytes))
}

fn secure_bits(bits: u32) -> Option<u64> {
    Some(secure_u64()? >> (64 - bits))
}

fn init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn next_int(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(secure_bits(32).map(|bits| DexExecutionResult::Int(bits as u32 as i32)))
}

fn next_int_bounded(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(&DexValue::Int(bound)) = call.arg(1) else {
        return Ok(None);
    };
    if bound <= 0 {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let bound = bound as u64;
    let limit = (1u64 << 31) / bound * bound;
    loop {
        let Some(bits) = secure_bits(31) else {
            return Ok(None);
        };
        if bits < limit {
            return Ok(Some(DexExecutionResult::Int((bits % bound) as i32)));
        }
    }
}

fn next_boolean(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(secure_bits(1).map(|bit| DexExecutionResult::Int(bit as i32)))
}

fn next_float(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(secure_bits(24)
        .map(|bits| DexExecutionResult::Value(DexValue::Float(bits as f32 / (1u32 << 24) as f32))))
}

pub(crate) fn next_double(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(secure_bits(53).map(|bits| {
        let value = bits as f64 / (1u64 << 53) as f64;
        DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64))
    }))
}
