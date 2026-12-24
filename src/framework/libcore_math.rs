use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

pub(crate) const ALL_CLASS_GROUPS: &[&[FrameworkClassSpec]] = &[CLASSES];

// cite: libcore NativeBN.java#NativeBN, BN_new, BN_free, litEndInts2bn, bn2litEndInts, BN_mul, BN_div, BN_mod_exp
const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Llibcore/math/NativeBN;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "BN_new",
            proto: "()J",
            handler: bn_new,
        },
        MethodSpec {
            name: "BN_free",
            proto: "(J)V",
            handler: bn_free,
        },
        MethodSpec {
            name: "litEndInts2bn",
            proto: "([IIZJ)V",
            handler: bn_from_ints,
        },
        MethodSpec {
            name: "bn2litEndInts",
            proto: "(J)[I",
            handler: bn_to_ints,
        },
        MethodSpec {
            name: "BN_mul",
            proto: "(JJJ)V",
            handler: bn_mul,
        },
        MethodSpec {
            name: "BN_div",
            proto: "(JJJJ)V",
            handler: bn_div,
        },
        MethodSpec {
            name: "BN_mod_exp",
            proto: "(JJJJ)V",
            handler: bn_mod_exp,
        },
    ],
}];

fn handle(call: &FrameworkCall<'_>, index: usize) -> Option<i64> {
    match call.arg(index)? {
        DexValue::Long(value) => Some(*value),
        _ => None,
    }
}

fn limbs(call: &FrameworkCall<'_>, index: usize) -> Option<Vec<u32>> {
    let handle = handle(call, index)?;
    call.vm()
        .framework()
        .native_bn
        .borrow()
        .numbers
        .get(&handle)
        .cloned()
}

fn store(call: &FrameworkCall<'_>, index: usize, value: Vec<u32>) -> Option<DexExecutionResult> {
    let handle = handle(call, index)?;
    if handle != 0 {
        call.vm()
            .framework()
            .native_bn
            .borrow_mut()
            .numbers
            .insert(handle, value);
    }
    Some(DexExecutionResult::Void)
}

fn bn_new(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let mut state = call.vm().framework().native_bn.borrow_mut();
    state.last_handle += 1;
    let handle = state.last_handle;
    state.numbers.insert(handle, Vec::new());
    Ok(Some(DexExecutionResult::Value(DexValue::Long(handle))))
}

fn bn_free(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(handle(call, 0).map(|handle| {
        call.vm()
            .framework()
            .native_bn
            .borrow_mut()
            .numbers
            .remove(&handle);
        DexExecutionResult::Void
    }))
}

fn bn_from_ints(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(array), Some(DexValue::Int(length)), Some(DexValue::Int(0))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let Some(values) = call.vm().array_to_vec(array) else {
        return Ok(None);
    };
    let number = values
        .iter()
        .take(*length as usize)
        .map(|value| match value {
            DexValue::Int(value) => Some(*value as u32),
            _ => None,
        })
        .collect::<Option<Vec<_>>>();
    Ok(number.and_then(|number| store(call, 3, trimmed(number))))
}

fn bn_to_ints(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(limbs(call, 0).map(|number| {
        let values = number
            .into_iter()
            .map(|limb| DexValue::Int(limb as i32))
            .collect();
        DexExecutionResult::Value(call.vm().allocate_filled_array("[I".to_owned(), values))
    }))
}

fn bn_mul(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(left), Some(right)) = (limbs(call, 2), limbs(call, 4)) else {
        return Ok(None);
    };
    Ok(store(call, 0, multiply(&left, &right)))
}

fn bn_div(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(number), Some(divisor)) = (limbs(call, 4), limbs(call, 6)) else {
        return Ok(None);
    };
    let (quotient, remainder) = divide(&number, &divisor);
    Ok(store(call, 0, quotient).and_then(|_| store(call, 2, remainder)))
}

fn bn_mod_exp(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(base), Some(exponent), Some(modulus)) =
        (limbs(call, 2), limbs(call, 4), limbs(call, 6))
    else {
        return Ok(None);
    };
    let base = divide(&base, &modulus).1;
    let mut result = divide(&[1], &modulus).1;
    for limb in exponent.iter().rev() {
        for bit in (0..32).rev() {
            result = divide(&multiply(&result, &result), &modulus).1;
            if limb >> bit & 1 == 1 {
                result = divide(&multiply(&result, &base), &modulus).1;
            }
        }
    }
    Ok(store(call, 0, result))
}

fn trimmed(mut number: Vec<u32>) -> Vec<u32> {
    while number.last() == Some(&0) {
        number.pop();
    }
    number
}

fn multiply(left: &[u32], right: &[u32]) -> Vec<u32> {
    let mut product = vec![0u32; left.len() + right.len()];
    for (offset, &a) in left.iter().enumerate() {
        let mut carry = 0u64;
        for (index, &b) in right.iter().enumerate() {
            let sum = u64::from(a) * u64::from(b) + u64::from(product[offset + index]) + carry;
            product[offset + index] = sum as u32;
            carry = sum >> 32;
        }
        product[offset + right.len()] = carry as u32;
    }
    trimmed(product)
}

fn shifted_left(number: &[u32], bits: u32, length: usize) -> Vec<u32> {
    let mut shifted = Vec::with_capacity(length);
    let mut carry = 0u64;
    for &limb in number {
        let wide = u64::from(limb) << bits | carry;
        shifted.push(wide as u32);
        carry = wide >> 32;
    }
    shifted.push(carry as u32);
    shifted.resize(length, 0);
    shifted
}

// cite: libcore MutableBigInteger.java#divideMagnitude, mulsub, divadd
fn divide(number: &[u32], divisor: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if number.len() < divisor.len() {
        return (Vec::new(), number.to_vec());
    }
    if let [single] = divisor {
        let mut quotient = vec![0u32; number.len()];
        let mut remainder = 0u64;
        for (index, &limb) in number.iter().enumerate().rev() {
            let wide = remainder << 32 | u64::from(limb);
            quotient[index] = (wide / u64::from(*single)) as u32;
            remainder = wide % u64::from(*single);
        }
        return (trimmed(quotient), trimmed(vec![remainder as u32]));
    }
    let size = divisor.len();
    let bits = divisor[size - 1].leading_zeros();
    let divisor = shifted_left(divisor, bits, size + 1);
    let mut rest = shifted_left(number, bits, number.len() + 1);
    let top = u64::from(divisor[size - 1]);
    let second = u64::from(divisor[size - 2]);
    let mut quotient = vec![0u32; number.len() + 1 - size];
    for index in (0..quotient.len()).rev() {
        let high = u64::from(rest[index + size]) << 32 | u64::from(rest[index + size - 1]);
        let mut guess = high / top;
        let mut left_over = high % top;
        while guess >> 32 != 0
            || guess * second > (left_over << 32 | u64::from(rest[index + size - 2]))
        {
            guess -= 1;
            left_over += top;
            if left_over >> 32 != 0 {
                break;
            }
        }
        let mut borrow = 0i64;
        let mut carry = 0u64;
        for place in 0..=size {
            let product = guess * u64::from(divisor[place]) + carry;
            carry = product >> 32;
            let difference = i64::from(rest[index + place]) - i64::from(product as u32) + borrow;
            rest[index + place] = difference as u32;
            borrow = difference >> 32;
        }
        if borrow < 0 {
            guess -= 1;
            let mut carry = 0u64;
            for place in 0..=size {
                let sum = u64::from(rest[index + place]) + u64::from(divisor[place]) + carry;
                rest[index + place] = sum as u32;
                carry = sum >> 32;
            }
        }
        quotient[index] = guess as u32;
    }
    let remainder = (0..size)
        .map(|index| ((u64::from(rest[index + 1]) << 32 | u64::from(rest[index])) >> bits) as u32)
        .collect();
    (trimmed(quotient), trimmed(remainder))
}
