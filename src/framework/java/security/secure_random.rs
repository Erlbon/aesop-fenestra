use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: libcore SecureRandom.java#SecureRandom, next, nextBytes, setSeed, generateSeed, getSeed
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
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init,
        },
        MethodSpec {
            name: "<init>",
            proto: "([B)V",
            handler: init,
        },
        MethodSpec {
            name: "getSeed",
            proto: "(I)[B",
            handler: get_seed,
        },
        MethodSpec {
            name: "generateSeed",
            proto: "(I)[B",
            handler: generate_seed,
        },
        MethodSpec {
            name: "next",
            proto: "(I)I",
            handler: next,
        },
        MethodSpec {
            name: "nextBytes",
            proto: "([B)V",
            handler: next_bytes,
        },
        MethodSpec {
            name: "setSeed",
            proto: "(J)V",
            handler: set_seed,
        },
        MethodSpec {
            name: "setSeed",
            proto: "([B)V",
            handler: set_seed,
        },
    ],
}];

fn fill_secure(bytes: &mut [u8]) -> bool {
    rustls::crypto::ring::default_provider()
        .secure_random
        .fill(bytes)
        .is_ok()
}

fn secure_u64() -> Option<u64> {
    let mut bytes = [0u8; 8];
    fill_secure(&mut bytes).then(|| u64::from_le_bytes(bytes))
}

fn secure_bits(bits: u32) -> Option<u64> {
    Some(secure_u64()? >> (64 - bits))
}

// cite: libcore SecureRandom.java#SecureRandom
fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    call.vm().construct_java_object(
        "Ljava/util/Random;",
        receiver,
        &["J"],
        &[DexValue::Long(0)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore SecureRandom.java#setSeed
fn set_seed(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore SecureRandom.java#next
fn next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(&DexValue::Int(bits @ 1..=32)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(secure_bits(bits as u32).map(|bits| DexExecutionResult::Int(bits as u32 as i32)))
}

// cite: libcore SecureRandom.java#nextBytes
fn next_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(array) = call.arg(1) else {
        return Ok(None);
    };
    let Some(length) = call.vm().array_len(array) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let mut bytes = vec![0u8; length];
    if !fill_secure(&mut bytes) {
        return Ok(None);
    }
    let values = bytes
        .into_iter()
        .map(|byte| DexValue::Int(i32::from(byte as i8)))
        .collect();
    call.vm().array_replace_values(array, values);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore SecureRandom.java#getSeed
fn get_seed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    seed_bytes(call, 0)
}

// cite: libcore SecureRandom.java#generateSeed
fn generate_seed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    seed_bytes(call, 1)
}

fn seed_bytes(
    call: &mut FrameworkCall<'_>,
    count_index: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(&DexValue::Int(count)) = call.arg(count_index) else {
        return Ok(None);
    };
    let Ok(count) = usize::try_from(count) else {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/NegativeArraySizeException;",
            &count.to_string(),
        )));
    };
    let mut seed = vec![0u8; count];
    if !fill_secure(&mut seed) {
        return Ok(None);
    }
    let values = seed
        .into_iter()
        .map(|byte| DexValue::Int(i32::from(byte as i8)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[B", values),
    )))
}

pub(crate) fn next_double(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(secure_bits(53).map(|bits| {
        let value = bits as f64 / (1u64 << 53) as f64;
        DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64))
    }))
}
