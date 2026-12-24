pub(crate) mod impls;

use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
};

// cite: libcore BigDecimal.java#BigDecimal, ZERO, ONE, TEN
// cite: libcore BigInteger.java#BigInteger
// cite: libcore MathContext.java#MathContext, DECIMAL32, DECIMAL64, DECIMAL128, UNLIMITED
// cite: libcore RoundingMode.java#RoundingMode
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/math/BigDecimal;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "ZERO",
                type_descriptor: "Ljava/math/BigDecimal;",
                value: StaticFieldValue::Dynamic(big_decimal_zero),
            },
            StaticFieldSpec {
                name: "ONE",
                type_descriptor: "Ljava/math/BigDecimal;",
                value: StaticFieldValue::Dynamic(big_decimal_one),
            },
            StaticFieldSpec {
                name: "TEN",
                type_descriptor: "Ljava/math/BigDecimal;",
                value: StaticFieldValue::Dynamic(big_decimal_ten),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: libcore BigDecimal.java#BigDecimal
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: bd_init_string,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/math/BigInteger;)V",
                handler: bd_init_big_integer,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: bd_init_int,
            },
            MethodSpec {
                name: "<init>",
                proto: "(D)V",
                handler: bd_init_double,
            },
            // cite: libcore BigDecimal.java#toString, floatValue, doubleValue, intValue, valueOf
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: bd_to_string,
            },
            MethodSpec {
                name: "floatValue",
                proto: "()F",
                handler: bd_float_value,
            },
            MethodSpec {
                name: "doubleValue",
                proto: "()D",
                handler: bd_double_value,
            },
            MethodSpec {
                name: "intValue",
                proto: "()I",
                handler: bd_int_value,
            },
            MethodSpec {
                name: "valueOf",
                proto: "(D)Ljava/math/BigDecimal;",
                handler: bd_value_of_double,
            },
            // cite: libcore BigDecimal.java#setScale, add, subtract, multiply, negate, divide, sqrt, pow, compareTo
            MethodSpec {
                name: "setScale",
                proto: "(ILjava/math/RoundingMode;)Ljava/math/BigDecimal;",
                handler: bd_set_scale,
            },
            MethodSpec {
                name: "add",
                proto: "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;",
                handler: bd_add,
            },
            MethodSpec {
                name: "subtract",
                proto: "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;",
                handler: bd_subtract,
            },
            MethodSpec {
                name: "multiply",
                proto: "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;",
                handler: bd_multiply,
            },
            MethodSpec {
                name: "negate",
                proto: "()Ljava/math/BigDecimal;",
                handler: bd_negate,
            },
            MethodSpec {
                name: "divide",
                proto: "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;",
                handler: bd_divide,
            },
            MethodSpec {
                name: "divide",
                proto: "(Ljava/math/BigDecimal;ILjava/math/RoundingMode;)Ljava/math/BigDecimal;",
                handler: bd_divide,
            },
            MethodSpec {
                name: "sqrt",
                proto: "(Ljava/math/MathContext;)Ljava/math/BigDecimal;",
                handler: bd_sqrt,
            },
            MethodSpec {
                name: "pow",
                proto: "(ILjava/math/MathContext;)Ljava/math/BigDecimal;",
                handler: bd_pow,
            },
            MethodSpec {
                name: "compareTo",
                proto: "(Ljava/math/BigDecimal;)I",
                handler: bd_compare_to,
            },
            MethodSpec {
                name: "compareTo",
                proto: "(Ljava/lang/Object;)I",
                handler: bd_compare_to,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/math/BigInteger;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore BigInteger.java#BigInteger
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: bi_init_string,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I[B)V",
                handler: bi_init_signum_bytes,
            },
            // cite: libcore BigInteger.java#toString, valueOf, multiply, toByteArray
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: bi_to_string,
            },
            MethodSpec {
                name: "toByteArray",
                proto: "()[B",
                handler: bi_to_byte_array,
            },
            MethodSpec {
                name: "valueOf",
                proto: "(J)Ljava/math/BigInteger;",
                handler: bi_value_of_long,
            },
            MethodSpec {
                name: "multiply",
                proto: "(Ljava/math/BigInteger;)Ljava/math/BigInteger;",
                handler: bi_multiply,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/math/MathContext;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "DECIMAL32",
                type_descriptor: "Ljava/math/MathContext;",
                value: StaticFieldValue::Dynamic(math_context_decimal32),
            },
            StaticFieldSpec {
                name: "DECIMAL64",
                type_descriptor: "Ljava/math/MathContext;",
                value: StaticFieldValue::Dynamic(math_context_decimal64),
            },
            StaticFieldSpec {
                name: "DECIMAL128",
                type_descriptor: "Ljava/math/MathContext;",
                value: StaticFieldValue::Dynamic(math_context_decimal128),
            },
            StaticFieldSpec {
                name: "UNLIMITED",
                type_descriptor: "Ljava/math/MathContext;",
                value: StaticFieldValue::Dynamic(math_context_unlimited),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: libcore MathContext.java#MathContext
            MethodSpec {
                name: "<init>",
                proto: "(ILjava/math/RoundingMode;)V",
                handler: mc_init,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/math/RoundingMode;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: ROUNDING_MODES,
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore RoundingMode.java#RoundingMode
            MethodSpec {
                name: "values",
                proto: "()[Ljava/math/RoundingMode;",
                handler: rounding_mode_values,
            },
        ],
    },
];

// cite: libcore RoundingMode.java#UP, DOWN, CEILING, FLOOR, HALF_UP, HALF_DOWN, HALF_EVEN, UNNECESSARY
const ROUNDING_MODES: &[&str] = &[
    "UP",
    "DOWN",
    "CEILING",
    "FLOOR",
    "HALF_UP",
    "HALF_DOWN",
    "HALF_EVEN",
    "UNNECESSARY",
];

fn rounding_mode_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let modes = ROUNDING_MODES
        .iter()
        .map(|name| DexValue::Reference(Rc::from(format!("Ljava/math/RoundingMode;.{name}"))))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .allocate_filled_array("[Ljava/math/RoundingMode;".to_owned(), modes),
    )))
}

fn big_decimal_zero(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from("Ljava/math/BigDecimal;:0")))
}

fn big_decimal_one(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from("Ljava/math/BigDecimal;:1")))
}

fn big_decimal_ten(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from("Ljava/math/BigDecimal;:10")))
}

fn math_context_decimal32(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljava/math/MathContext;.DECIMAL32",
    )))
}

fn math_context_decimal64(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljava/math/MathContext;.DECIMAL64",
    )))
}

fn math_context_decimal128(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljava/math/MathContext;.DECIMAL128",
    )))
}

fn math_context_unlimited(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljava/math/MathContext;.UNLIMITED",
    )))
}

fn bd_init_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_big_decimal_from_string(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn bd_init_big_integer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_big_decimal_from_big_integer(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn bd_init_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_big_decimal_from_int(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn bd_init_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_big_decimal_from_double(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn bd_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn bd_float_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_float_value(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn bd_double_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_double_value(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn bd_int_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_int_value(invocation)
        .map(DexExecutionResult::Int))
}

fn bd_value_of_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_value_of_double(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_set_scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_set_scale(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_add(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_subtract(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_subtract(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_multiply(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_multiply(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_negate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_negate(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_divide(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_divide(invocation)
        .map(|quotient| match quotient {
            Ok(quotient) => DexExecutionResult::Value(quotient),
            Err(message) => crate::framework::java::net::errors::throw(
                call,
                "Ljava/lang/ArithmeticException;",
                message,
            ),
        }))
}

fn bd_sqrt(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_sqrt(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_pow(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_pow(invocation)
        .map(DexExecutionResult::Value))
}

fn bd_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_decimal_compare_to(invocation)
        .map(DexExecutionResult::Int))
}

fn bi_init_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_big_integer_from_string(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn decimal_add_u8(digits: &mut Vec<u8>, add: u8) {
    let mut carry = u32::from(add);
    for d in digits.iter_mut() {
        let val = u32::from(*d) + carry;
        *d = (val % 10) as u8;
        carry = val / 10;
    }
    while carry > 0 {
        digits.push((carry % 10) as u8);
        carry /= 10;
    }
}

fn decimal_mul_u32(digits: &mut Vec<u8>, factor: u32) {
    let mut carry = 0u32;
    for d in digits.iter_mut() {
        let val = u32::from(*d) * factor + carry;
        *d = (val % 10) as u8;
        carry = val / 10;
    }
    while carry > 0 {
        digits.push((carry % 10) as u8);
        carry /= 10;
    }
}

fn decimal_div_mod_256(digits: &mut Vec<u8>) -> u8 {
    let mut rem = 0u32;
    for d in digits.iter_mut().rev() {
        let cur = rem * 10 + u32::from(*d);
        *d = (cur / 256) as u8;
        rem = cur % 256;
    }
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    rem as u8
}

// cite: libcore BigInteger.java#BigInteger
fn bi_init_signum_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(signum), mag_arr]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let signum = *signum;
    let mag_vals = call.vm().array_to_vec(mag_arr).unwrap_or_default();
    let bytes: Vec<u8> = mag_vals
        .into_iter()
        .map(|v| match v {
            DexValue::Int(b) => b as u8,
            _ => 0,
        })
        .collect();
    let mut digits = vec![0u8];
    for byte in bytes {
        decimal_mul_u32(&mut digits, 256);
        decimal_add_u8(&mut digits, byte);
    }
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    let is_zero = digits.len() == 1 && digits[0] == 0;
    let mut text = String::new();
    if signum < 0 && !is_zero {
        text.push('-');
    }
    for &d in digits.iter().rev() {
        text.push((b'0' + d) as char);
    }
    let key = call.value_identity_key(&receiver);
    call.text_mut().big_integer_values.insert(key, text);
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore BigInteger.java#toByteArray
fn bi_to_byte_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let text = call
        .vm()
        .big_integer_value(receiver)
        .unwrap_or_else(|| "0".to_owned());
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    let mut digits: Vec<u8> = unsigned
        .bytes()
        .rev()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect();
    if digits.is_empty() {
        digits.push(0);
    }
    let mut mag_le = Vec::new();
    while !(digits.len() == 1 && digits[0] == 0) {
        mag_le.push(decimal_div_mod_256(&mut digits));
    }
    if mag_le.is_empty() {
        let arr = call
            .vm()
            .allocate_filled_array("[B".to_owned(), vec![DexValue::Int(0)]);
        return Ok(Some(DexExecutionResult::Value(arr)));
    }
    let mut be: Vec<u8> = mag_le.into_iter().rev().collect();
    if !negative {
        if be[0] & 0x80 != 0 {
            be.insert(0, 0);
        }
    } else {
        let mut carry = 1u16;
        for byte in be.iter_mut().rev() {
            let v = u16::from(!*byte) + carry;
            *byte = (v & 0xff) as u8;
            carry = v >> 8;
        }
        if be[0] & 0x80 == 0 {
            be.insert(0, 0xff);
        }
    }
    let vals = be
        .into_iter()
        .map(|b| DexValue::Int(i32::from(b as i8)))
        .collect();
    let arr = call.vm().allocate_filled_array("[B".to_owned(), vals);
    Ok(Some(DexExecutionResult::Value(arr)))
}

fn bi_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_integer_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn bi_value_of_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_integer_value_of_long(invocation)
        .map(DexExecutionResult::Value))
}

fn bi_multiply(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .big_integer_multiply(invocation)
        .map(DexExecutionResult::Value))
}

fn mc_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_math_context(invocation)
        .map(|()| DexExecutionResult::Void))
}
