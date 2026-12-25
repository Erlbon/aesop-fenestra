use std::rc::Rc;

use super::*;
use crate::framework::java::lang::floating_decimal::java_float_to_string;

pub(super) type FastFrameBuiltinFn = fn(
    &mut DexRunInvocationHandler<'_>,
    &DexFrame,
    &[u16],
    DexInvokeKind,
) -> Result<Option<DexInvocationResult>>;

#[derive(Clone, Copy)]
pub(super) enum CachedFastBuiltin {
    None,
    NoopVoid,
    Func(FastFrameBuiltinFn),
}

impl std::fmt::Debug for CachedFastBuiltin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::NoopVoid => f.write_str("NoopVoid"),
            Self::Func(ptr) => f.debug_tuple("Func").field(&(*ptr as usize)).finish(),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum LayoutEqualsTarget {
    Identity,
    FrameworkOverride,
    DexMethod(Rc<ResolvedMethod>),
}

#[derive(Debug, Clone)]
pub(super) enum LayoutHashCodeTarget {
    Identity,
    FrameworkOverride,
    DexMethod(Rc<ResolvedMethod>),
}

#[inline]
fn raw_int(value: i32) -> Result<Option<DexInvocationResult>> {
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_int(value),
    )))
}

#[inline]
fn raw_long(value: i64) -> Result<Option<DexInvocationResult>> {
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_long(value),
    )))
}

#[inline]
fn raw_float(value: f32) -> Result<Option<DexInvocationResult>> {
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_float(value),
    )))
}

#[inline]
fn raw_value(value: DexValue) -> Result<Option<DexInvocationResult>> {
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_value(value),
    )))
}

#[inline]
fn raw_object_id(id: u64) -> Result<Option<DexInvocationResult>> {
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_object_id(id),
    )))
}

#[inline]
fn format_object_id_key(id: u64, buf: &mut [u8; 32]) -> &str {
    buf[..7].copy_from_slice(b"object:");
    let mut digits = [0u8; 20];
    let mut n = id;
    let mut pos = digits.len();
    if n == 0 {
        pos -= 1;
        digits[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            digits[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    let dlen = digits.len() - pos;
    buf[7..7 + dlen].copy_from_slice(&digits[pos..]);
    std::str::from_utf8(&buf[..7 + dlen]).unwrap_or("object:0")
}

#[inline]
fn fast_object_layout(program: &DexProgram, obj_id: u64) -> Option<u32> {
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    {
        let idx = object_slot(obj_id);
        let view = unsafe { &*program.jit_heap_view.get() };
        if idx < view.objects_len {
            let layout = unsafe { (*view.objects_ptr.add(idx)).layout };
            if layout < INVOKE_CACHE_NOOP_VOID {
                return Some(layout & CLASS_LAYOUT_MASK);
            }
        }
    }
    program
        .runtime
        .heap
        .borrow()
        .instance_fields
        .object_layout(obj_id)
}

#[inline]
fn hash_bytes_step(mut hash: i32, bytes: &[u8]) -> i32 {
    for &byte in bytes {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(byte));
    }
    hash
}

#[inline]
fn hash_object_id(id: u64) -> i32 {
    let mut buf = [0u8; 20];
    let mut n = id;
    let mut pos = buf.len();
    if n == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            buf[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    let h = hash_bytes_step(0, b"object:");
    hash_bytes_step(h, &buf[pos..])
}

#[inline]
fn hash_prefixed_str(prefix: &[u8], value: &str) -> i32 {
    let h = hash_bytes_step(0, prefix);
    hash_bytes_step(h, value.as_bytes())
}

// cite: libcore Integer.java#IntegerCache, valueOf
fn cached_integer_box(value: i32) -> Rc<str> {
    if (-128..=127).contains(&value) {
        thread_local! {
            static CACHE: Box<[Rc<str>]> = (-128..=127)
                .map(|v| Rc::from(format!("Ljava/lang/Integer;:{v}")))
                .collect::<Vec<_>>()
                .into_boxed_slice();
        }
        return CACHE.with(|cache| Rc::clone(&cache[(value + 128) as usize]));
    }
    Rc::from(format!("Ljava/lang/Integer;:{value}"))
}

// cite: libcore Boolean.java#TRUE, FALSE, valueOf
fn cached_boolean_box(value: bool) -> Rc<str> {
    thread_local! {
        static CACHE: [Rc<str>; 2] = [
            Rc::from("Ljava/lang/Boolean;:false"),
            Rc::from("Ljava/lang/Boolean;:true"),
        ];
    }
    CACHE.with(|cache| Rc::clone(&cache[usize::from(value)]))
}

impl DexProgram {
    pub(super) fn fast_builtin_for_method(
        &self,
        dex_file_index: usize,
        method_index: u32,
    ) -> Result<CachedFastBuiltin> {
        if let Some(Some(cached)) = self
            .caches
            .borrow()
            .fast_builtins
            .get(dex_file_index)
            .and_then(|per_dex| per_dex.get(method_index as usize))
            .copied()
        {
            return Ok(cached);
        }

        let method = self.method_id(dex_file_index, method_index)?;
        let resolved = resolve_fast_frame_builtin(&method);
        let mut caches = self.caches.borrow_mut();
        if caches.fast_builtins.len() <= dex_file_index {
            caches.fast_builtins.resize(dex_file_index + 1, Vec::new());
        }
        let per_dex = &mut caches.fast_builtins[dex_file_index];
        if per_dex.len() <= method_index as usize {
            per_dex.resize(method_index as usize + 1, None);
        }
        per_dex[method_index as usize] = Some(resolved);
        Ok(resolved)
    }

    fn layout_equals_target(&self, layout: u32, obj_id: u64) -> Result<LayoutEqualsTarget> {
        let idx = layout as usize;
        if let Some(Some(target)) = self.caches.borrow().layout_equals_methods.get(idx) {
            return Ok(target.clone());
        }
        let Some(class_desc) = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_class_rc(obj_id)
        else {
            return Ok(LayoutEqualsTarget::FrameworkOverride);
        };
        let method = DexMethodId {
            class_descriptor: class_desc.to_string(),
            name: "equals".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "ZL".to_owned(),
                return_type: "Z".to_owned(),
                parameters: vec!["Ljava/lang/Object;".to_owned()],
            },
        };
        let target = match self.resolve_exact_method_in_class_hierarchy(&class_desc, &method)? {
            Some(resolved) if resolved.encoded_method.code_offset != 0 => {
                LayoutEqualsTarget::DexMethod(resolved)
            }
            Some(_) => LayoutEqualsTarget::FrameworkOverride,
            None => {
                if crate::framework::FrameworkRegistry::global()
                    .resolve_method_owner(&class_desc, "equals", "(Ljava/lang/Object;)Z")
                    .is_some_and(|(owner, _)| owner != "Ljava/lang/Object;")
                {
                    LayoutEqualsTarget::FrameworkOverride
                } else {
                    LayoutEqualsTarget::Identity
                }
            }
        };
        let mut caches = self.caches.borrow_mut();
        if caches.layout_equals_methods.len() <= idx {
            caches.layout_equals_methods.resize(idx + 1, None);
        }
        caches.layout_equals_methods[idx] = Some(target.clone());
        Ok(target)
    }

    fn layout_hash_code_target(&self, layout: u32, obj_id: u64) -> Result<LayoutHashCodeTarget> {
        let idx = layout as usize;
        if let Some(Some(cached)) = self.caches.borrow().layout_hash_code_methods.get(idx) {
            return Ok(cached.clone());
        }
        let Some(class_desc) = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_class_rc(obj_id)
        else {
            return Ok(LayoutHashCodeTarget::Identity);
        };
        let method = DexMethodId {
            class_descriptor: class_desc.to_string(),
            name: "hashCode".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        let target = match self
            .resolve_exact_method_in_class_hierarchy(&class_desc, &method)?
            .filter(|m| m.encoded_method.code_offset != 0)
        {
            Some(resolved) => LayoutHashCodeTarget::DexMethod(resolved),
            None => {
                if crate::framework::FrameworkRegistry::global()
                    .resolve_method_owner(&class_desc, "hashCode", "()I")
                    .is_some_and(|(owner, _)| owner != "Ljava/lang/Object;")
                {
                    LayoutHashCodeTarget::FrameworkOverride
                } else {
                    LayoutHashCodeTarget::Identity
                }
            }
        };
        let mut caches = self.caches.borrow_mut();
        if caches.layout_hash_code_methods.len() <= idx {
            caches.layout_hash_code_methods.resize(idx + 1, None);
        }
        caches.layout_hash_code_methods[idx] = Some(target.clone());
        Ok(target)
    }

    fn layout_class_ref(&self, layout: u32, obj_id: u64) -> Option<Rc<str>> {
        let idx = layout as usize;
        if let Some(Some(cached)) = self.caches.borrow().layout_class_refs.get(idx) {
            return Some(Rc::clone(cached));
        }
        let class_desc = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_class_rc(obj_id)?;
        let class_ref: Rc<str> = Rc::from(format!("Ljava/lang/Class;:{class_desc}"));
        let mut caches = self.caches.borrow_mut();
        if caches.layout_class_refs.len() <= idx {
            caches.layout_class_refs.resize(idx + 1, None);
        }
        caches.layout_class_refs[idx] = Some(Rc::clone(&class_ref));
        Some(class_ref)
    }

    fn layout_is_plain_reference(&self, layout: u32, obj_id: u64) -> bool {
        let idx = layout as usize;
        if let Some(Some(cached)) = self
            .caches
            .borrow()
            .layout_is_plain_reference
            .get(idx)
            .copied()
        {
            return cached;
        }
        let is_plain = self
            .runtime
            .heap
            .borrow()
            .instance_fields
            .object_class_rc(obj_id)
            .is_some_and(|desc| {
                matches!(
                    desc.as_ref(),
                    "Ljava/lang/ref/Reference;"
                        | "Ljava/lang/ref/WeakReference;"
                        | "Ljava/lang/ref/SoftReference;"
                )
            });
        let mut caches = self.caches.borrow_mut();
        if caches.layout_is_plain_reference.len() <= idx {
            caches.layout_is_plain_reference.resize(idx + 1, None);
        }
        caches.layout_is_plain_reference[idx] = Some(is_plain);
        is_plain
    }
}

fn resolve_fast_frame_builtin(method: &DexMethodId) -> CachedFastBuiltin {
    let class = method.class_descriptor.as_str();
    let name = method.name.as_str();
    let proto = method.proto.descriptor();
    let proto = proto.as_str();

    match (class, name, proto) {
        // cite: libcore Object.java#Object
        ("Ljava/lang/Object;", "<init>", "()V") => CachedFastBuiltin::NoopVoid,

        // cite: libcore Object.java#equals
        ("Ljava/lang/Object;", "equals", "(Ljava/lang/Object;)Z") => {
            CachedFastBuiltin::Func(fast_object_equals)
        }
        // cite: libcore Object.java#hashCode
        ("Ljava/lang/Object;", "hashCode", "()I") => CachedFastBuiltin::Func(fast_object_hash_code),
        // cite: libcore Object.java#getClass
        (_, "getClass", "()Ljava/lang/Class;") => CachedFastBuiltin::Func(fast_object_get_class),

        // cite: libcore Integer.java#rotateLeft, rotateRight, bitCount, numberOfLeadingZeros, numberOfTrailingZeros, hashCode, valueOf, intValue, compare, signum
        ("Ljava/lang/Integer;", "rotateLeft", "(II)I") => {
            CachedFastBuiltin::Func(fast_integer_rotate_left)
        }
        ("Ljava/lang/Integer;", "rotateRight", "(II)I") => {
            CachedFastBuiltin::Func(fast_integer_rotate_right)
        }
        ("Ljava/lang/Integer;", "bitCount", "(I)I") => {
            CachedFastBuiltin::Func(fast_integer_bit_count)
        }
        ("Ljava/lang/Integer;", "numberOfLeadingZeros", "(I)I") => {
            CachedFastBuiltin::Func(fast_integer_leading_zeros)
        }
        ("Ljava/lang/Integer;", "numberOfTrailingZeros", "(I)I") => {
            CachedFastBuiltin::Func(fast_integer_trailing_zeros)
        }
        ("Ljava/lang/Integer;", "highestOneBit", "(I)I") => {
            CachedFastBuiltin::Func(fast_integer_highest_one_bit)
        }
        ("Ljava/lang/Integer;", "lowestOneBit", "(I)I") => {
            CachedFastBuiltin::Func(fast_integer_lowest_one_bit)
        }
        ("Ljava/lang/Integer;", "signum", "(I)I") => CachedFastBuiltin::Func(fast_integer_signum),
        ("Ljava/lang/Integer;", "compare", "(II)I") => {
            CachedFastBuiltin::Func(fast_integer_compare)
        }
        ("Ljava/lang/Integer;", "hashCode", "(I)I") => {
            CachedFastBuiltin::Func(fast_integer_hash_code)
        }
        ("Ljava/lang/Integer;", "valueOf", "(I)Ljava/lang/Integer;") => {
            CachedFastBuiltin::Func(fast_integer_value_of)
        }
        ("Ljava/lang/Integer;" | "Ljava/lang/Number;", "intValue", "()I") => {
            CachedFastBuiltin::Func(fast_integer_int_value)
        }

        // cite: libcore Long.java#numberOfTrailingZeros, numberOfLeadingZeros, bitCount, hashCode, signum, rotateLeft, rotateRight, compare, compareUnsigned
        ("Ljava/lang/Long;", "numberOfTrailingZeros", "(J)I") => {
            CachedFastBuiltin::Func(fast_long_trailing_zeros)
        }
        ("Ljava/lang/Long;", "numberOfLeadingZeros", "(J)I") => {
            CachedFastBuiltin::Func(fast_long_leading_zeros)
        }
        ("Ljava/lang/Long;", "bitCount", "(J)I") => CachedFastBuiltin::Func(fast_long_bit_count),
        ("Ljava/lang/Long;", "hashCode", "(J)I") => CachedFastBuiltin::Func(fast_long_hash_code),
        ("Ljava/lang/Long;", "signum", "(J)I") => CachedFastBuiltin::Func(fast_long_signum),
        ("Ljava/lang/Long;", "rotateLeft", "(JI)J") => {
            CachedFastBuiltin::Func(fast_long_rotate_left)
        }
        ("Ljava/lang/Long;", "rotateRight", "(JI)J") => {
            CachedFastBuiltin::Func(fast_long_rotate_right)
        }
        ("Ljava/lang/Long;", "compare", "(JJ)I") => CachedFastBuiltin::Func(fast_long_compare),
        ("Ljava/lang/Long;", "compareUnsigned", "(JJ)I") => {
            CachedFastBuiltin::Func(fast_long_compare_unsigned)
        }
        ("Ljava/lang/Long;", "valueOf", "(J)Ljava/lang/Long;") => {
            CachedFastBuiltin::Func(fast_long_value_of)
        }
        ("Ljava/lang/Long;", "longValue", "()J") => CachedFastBuiltin::Func(fast_long_long_value),

        // cite: libcore Boolean.java#booleanValue, valueOf, hashCode
        ("Ljava/lang/Boolean;", "booleanValue", "()Z") => {
            CachedFastBuiltin::Func(fast_boolean_boolean_value)
        }
        ("Ljava/lang/Boolean;", "valueOf", "(Z)Ljava/lang/Boolean;") => {
            CachedFastBuiltin::Func(fast_boolean_value_of)
        }
        ("Ljava/lang/Boolean;", "hashCode", "(Z)I") => {
            CachedFastBuiltin::Func(fast_boolean_static_hash_code)
        }

        // cite: libcore Float.java#intBitsToFloat, floatToRawIntBits, floatToIntBits, isNaN, isInfinite
        ("Ljava/lang/Float;", "intBitsToFloat", "(I)F") => {
            CachedFastBuiltin::Func(fast_float_int_bits_to_float)
        }
        ("Ljava/lang/Float;", "floatToRawIntBits", "(F)I") => {
            CachedFastBuiltin::Func(fast_float_to_raw_int_bits)
        }
        ("Ljava/lang/Float;", "floatToIntBits" | "hashCode", "(F)I") => {
            CachedFastBuiltin::Func(fast_float_to_int_bits)
        }
        ("Ljava/lang/Float;", "isNaN", "(F)Z") => CachedFastBuiltin::Func(fast_float_is_nan),
        ("Ljava/lang/Float;", "isInfinite", "(F)Z") => {
            CachedFastBuiltin::Func(fast_float_is_infinite)
        }

        // cite: libcore Double.java#doubleToRawLongBits, doubleToLongBits, longBitsToDouble, isNaN
        ("Ljava/lang/Double;", "doubleToRawLongBits", "(D)J") => {
            CachedFastBuiltin::Func(fast_double_to_raw_long_bits)
        }
        ("Ljava/lang/Double;", "longBitsToDouble", "(J)D") => {
            CachedFastBuiltin::Func(fast_double_long_bits_to_double)
        }
        ("Ljava/lang/Double;", "isNaN", "(D)Z") => CachedFastBuiltin::Func(fast_double_is_nan),

        // cite: libcore Math.java#min, max, abs, floor, ceil, round, sqrt
        ("Ljava/lang/Math;", "min", "(II)I") => CachedFastBuiltin::Func(fast_math_min_int),
        ("Ljava/lang/Math;", "max", "(II)I") => CachedFastBuiltin::Func(fast_math_max_int),
        ("Ljava/lang/Math;", "abs", "(I)I") => CachedFastBuiltin::Func(fast_math_abs_int),
        ("Ljava/lang/Math;", "min", "(JJ)J") => CachedFastBuiltin::Func(fast_math_min_long),
        ("Ljava/lang/Math;", "max", "(JJ)J") => CachedFastBuiltin::Func(fast_math_max_long),
        ("Ljava/lang/Math;", "abs", "(J)J") => CachedFastBuiltin::Func(fast_math_abs_long),
        ("Ljava/lang/Math;", "min", "(FF)F") => CachedFastBuiltin::Func(fast_math_min_float),
        ("Ljava/lang/Math;", "max", "(FF)F") => CachedFastBuiltin::Func(fast_math_max_float),
        ("Ljava/lang/Math;", "abs", "(F)F") => CachedFastBuiltin::Func(fast_math_abs_float),
        ("Ljava/lang/Math;", "round", "(F)I") => CachedFastBuiltin::Func(fast_math_round_float),
        ("Ljava/lang/Math;", "floor", "(D)D") => CachedFastBuiltin::Func(fast_math_floor_double),
        ("Ljava/lang/Math;", "ceil", "(D)D") => CachedFastBuiltin::Func(fast_math_ceil_double),
        ("Ljava/lang/Math;", "sqrt", "(D)D") => CachedFastBuiltin::Func(fast_math_sqrt_double),

        // cite: libcore Thread.java#currentThread
        ("Ljava/lang/Thread;", "currentThread", "()Ljava/lang/Thread;") => {
            CachedFastBuiltin::Func(fast_thread_current_thread)
        }

        // cite: libcore System.java#nanoTime, currentTimeMillis, identityHashCode, arraycopy
        ("Ljava/lang/System;", "nanoTime", "()J") => CachedFastBuiltin::Func(fast_system_nano_time),
        ("Ljava/lang/System;", "currentTimeMillis", "()J") => {
            CachedFastBuiltin::Func(fast_system_current_time_millis)
        }
        ("Ljava/lang/System;", "identityHashCode", "(Ljava/lang/Object;)I") => {
            CachedFastBuiltin::Func(fast_system_identity_hash_code)
        }
        ("Ljava/lang/System;", "arraycopy", "(Ljava/lang/Object;ILjava/lang/Object;II)V") => {
            CachedFastBuiltin::Func(fast_system_arraycopy)
        }

        // cite: libcore String.java#length, charAt, isEmpty, hashCode, equals
        // cite: libcore CharSequence.java#length, charAt
        ("Ljava/lang/String;" | "Ljava/lang/CharSequence;", "length", "()I") => {
            CachedFastBuiltin::Func(fast_string_length)
        }
        ("Ljava/lang/String;" | "Ljava/lang/CharSequence;", "charAt", "(I)C") => {
            CachedFastBuiltin::Func(fast_string_char_at)
        }
        ("Ljava/lang/String;", "isEmpty", "()Z") => CachedFastBuiltin::Func(fast_string_is_empty),
        ("Ljava/lang/String;", "hashCode", "()I") => CachedFastBuiltin::Func(fast_string_hash_code),
        ("Ljava/lang/String;", "equals", "(Ljava/lang/Object;)Z") => {
            CachedFastBuiltin::Func(fast_string_equals)
        }

        // cite: libcore Reference.java#get
        // cite: libcore WeakReference.java#WeakReference
        (
            "Ljava/lang/ref/Reference;"
            | "Ljava/lang/ref/WeakReference;"
            | "Ljava/lang/ref/SoftReference;",
            "get",
            "()Ljava/lang/Object;",
        ) => CachedFastBuiltin::Func(fast_reference_get),

        // cite: libcore Enum.java#ordinal, compareTo
        ("Ljava/lang/Enum;", "ordinal", "()I") => CachedFastBuiltin::Func(fast_enum_ordinal),
        ("Ljava/lang/Enum;", "compareTo", "(Ljava/lang/Enum;)I" | "(Ljava/lang/Object;)I") => {
            CachedFastBuiltin::Func(fast_enum_compare_to)
        }

        // cite: libcore StringBuilder.java#StringBuilder, append, length, toString
        // cite: libcore AbstractStringBuilder.java#append, length
        ("Ljava/lang/StringBuilder;", "<init>", "()V") => {
            CachedFastBuiltin::Func(fast_string_builder_init_empty)
        }
        ("Ljava/lang/StringBuilder;", "<init>", "(I)V") => {
            CachedFastBuiltin::Func(fast_string_builder_init_capacity)
        }
        ("Ljava/lang/StringBuilder;", "<init>", "(Ljava/lang/String;)V") => {
            CachedFastBuiltin::Func(fast_string_builder_init_string)
        }
        (
            "Ljava/lang/StringBuilder;",
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        ) => CachedFastBuiltin::Func(fast_string_builder_append_string),
        (
            "Ljava/lang/StringBuilder;",
            "append",
            "(Ljava/lang/CharSequence;)Ljava/lang/StringBuilder;"
            | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;",
        ) => CachedFastBuiltin::Func(fast_string_builder_append_char_sequence),
        (
            "Ljava/lang/StringBuilder;",
            "append",
            "(C)Ljava/lang/StringBuilder;" | "(C)Ljava/lang/Appendable;",
        ) => CachedFastBuiltin::Func(fast_string_builder_append_char),
        ("Ljava/lang/StringBuilder;", "append", "(I)Ljava/lang/StringBuilder;") => {
            CachedFastBuiltin::Func(fast_string_builder_append_int)
        }
        ("Ljava/lang/StringBuilder;", "append", "(J)Ljava/lang/StringBuilder;") => {
            CachedFastBuiltin::Func(fast_string_builder_append_long)
        }
        ("Ljava/lang/StringBuilder;", "append", "(Z)Ljava/lang/StringBuilder;") => {
            CachedFastBuiltin::Func(fast_string_builder_append_boolean)
        }
        ("Ljava/lang/StringBuilder;", "append", "(F)Ljava/lang/StringBuilder;") => {
            CachedFastBuiltin::Func(fast_string_builder_append_float)
        }
        (
            "Ljava/lang/StringBuilder;",
            "append",
            "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        ) => CachedFastBuiltin::Func(fast_string_builder_append_object),
        ("Ljava/lang/StringBuilder;", "length", "()I") => {
            CachedFastBuiltin::Func(fast_string_builder_length)
        }
        ("Ljava/lang/StringBuilder;", "toString", "()Ljava/lang/String;") => {
            CachedFastBuiltin::Func(fast_string_builder_to_string)
        }

        _ => CachedFastBuiltin::None,
    }
}

// cite: libcore Object.java#equals
fn fast_object_equals(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 || !matches!(kind, DexInvokeKind::Virtual | DexInvokeKind::Interface) {
        return Ok(None);
    }
    let Some((tag0, word0)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some((tag1, word1)) = frame.read_tag_word(args[1]) else {
        return Ok(None);
    };
    if tag0 == RegTag::Null {
        return raw_int(i32::from(tag1 == RegTag::Null));
    }
    if tag1 == RegTag::Null {
        return raw_int(0);
    }
    match tag0 {
        RegTag::Object => {
            if matches!(tag1, RegTag::Object | RegTag::BoxedObject) && word0 == word1 {
                return raw_int(1);
            }
            let Some(layout) = fast_object_layout(handler.program, word0) else {
                return Ok(None);
            };
            let target = handler.program.layout_equals_target(layout, word0)?;
            match target {
                LayoutEqualsTarget::FrameworkOverride => Ok(None),
                LayoutEqualsTarget::Identity => raw_int(0),
                LayoutEqualsTarget::DexMethod(resolved) => {
                    let mut regs = DexInvocationRegisters::new();
                    regs.push(args[0]);
                    regs.push(args[1]);
                    let sub_inv = DexInvocationFrame::new(kind, false, 0, regs, frame);
                    let result = handler.program.execute_method_from_invocation_frame(
                        &resolved,
                        &sub_inv,
                        handler.depth + 2,
                    )?;
                    match result {
                        DexExecutionResult::Int(v) => raw_int(i32::from(v != 0)),
                        other => Ok(Some(invocation_result_from_execution(other))),
                    }
                }
            }
        }
        RegTag::String | RegTag::BoxedString => fast_string_equals(handler, frame, args, kind),
        RegTag::Reference | RegTag::BoxedReference => {
            let Some(r0) = frame.read_boxed_str(args[0]) else {
                return Ok(None);
            };
            if matches!(tag1, RegTag::Reference | RegTag::BoxedReference) {
                let Some(r1) = frame.read_boxed_str(args[1]) else {
                    return Ok(None);
                };
                if r0 == r1 {
                    return raw_int(1);
                }
                if !r0.starts_with("Ljava/util/") && !r1.starts_with("Ljava/util/") {
                    return raw_int(0);
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

// cite: libcore Object.java#hashCode
fn fast_object_hash_code(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 || !matches!(kind, DexInvokeKind::Virtual | DexInvokeKind::Interface) {
        return Ok(None);
    }
    let Some((tag, word)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    match tag {
        RegTag::Object => {
            let Some(layout) = fast_object_layout(handler.program, word) else {
                return Ok(None);
            };
            match handler.program.layout_hash_code_target(layout, word)? {
                LayoutHashCodeTarget::DexMethod(resolved) => {
                    let mut regs = DexInvocationRegisters::new();
                    regs.push(args[0]);
                    let sub_inv = DexInvocationFrame::new(kind, false, 0, regs, frame);
                    let result = handler.program.execute_method_from_invocation_frame(
                        &resolved,
                        &sub_inv,
                        handler.depth + 1,
                    )?;
                    return Ok(Some(invocation_result_from_execution(result)));
                }
                LayoutHashCodeTarget::FrameworkOverride => return Ok(None),
                LayoutHashCodeTarget::Identity => return raw_int(hash_object_id(word)),
            }
        }
        RegTag::String => fast_string_hash_code(handler, frame, args, kind),
        _ => Ok(None),
    }
}

// cite: libcore Object.java#getClass
fn fast_object_get_class(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((tag, word)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    match tag {
        RegTag::Object => {
            let Some(layout) = fast_object_layout(handler.program, word) else {
                return Ok(None);
            };
            let Some(class_ref) = handler.program.layout_class_ref(layout, word) else {
                return Ok(None);
            };
            Ok(Some(DexInvocationResult::RawValue(
                DexPendingResult::from_reference(class_ref),
            )))
        }
        RegTag::String => {
            thread_local! {
                static STRING_CLASS: Rc<str> = Rc::from("Ljava/lang/Class;:Ljava/lang/String;");
            }
            Ok(Some(DexInvocationResult::RawValue(
                DexPendingResult::from_reference(STRING_CLASS.with(Rc::clone)),
            )))
        }
        _ => Ok(None),
    }
}

// cite: libcore Integer.java#rotateLeft
fn fast_integer_rotate_left(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(v), Some(d)) = (
        frame.read_int_if_int(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    raw_int(v.rotate_left(d as u32))
}

// cite: libcore Integer.java#rotateRight
fn fast_integer_rotate_right(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(v), Some(d)) = (
        frame.read_int_if_int(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    raw_int(v.rotate_right(d as u32))
}

// cite: libcore Integer.java#bitCount
fn fast_integer_bit_count(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(v.count_ones() as i32)
}

// cite: libcore Integer.java#numberOfLeadingZeros
fn fast_integer_leading_zeros(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(v.leading_zeros() as i32)
}

// cite: libcore Integer.java#numberOfTrailingZeros
fn fast_integer_trailing_zeros(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(v.trailing_zeros() as i32)
}

// cite: libcore Integer.java#highestOneBit
fn fast_integer_highest_one_bit(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    let u = v as u32;
    let out = if u == 0 {
        0
    } else {
        (1u32 << (31 - u.leading_zeros())) as i32
    };
    raw_int(out)
}

// cite: libcore Integer.java#lowestOneBit
fn fast_integer_lowest_one_bit(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(v & v.wrapping_neg())
}

// cite: libcore Integer.java#signum
fn fast_integer_signum(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(v.signum())
}

// cite: libcore Integer.java#compare
fn fast_integer_compare(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        frame.read_int_if_int(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    raw_int(match a.cmp(&b) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

// cite: libcore Integer.java#hashCode
fn fast_integer_hash_code(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(v)
}

// cite: libcore Integer.java#valueOf
fn fast_integer_value_of(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_reference(cached_integer_box(v)),
    )))
}

// cite: libcore Integer.java#intValue
fn fast_integer_int_value(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((RegTag::Reference, _)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some(r) = frame.read_boxed_str(args[0]) else {
        return Ok(None);
    };
    let Some(rest) = r.strip_prefix("Ljava/lang/Integer;:") else {
        return Ok(None);
    };
    let Ok(v) = rest.parse::<i32>() else {
        return Ok(None);
    };
    raw_int(v)
}

#[inline]
fn read_wide_long(frame: &DexFrame, lo: u16, hi: u16) -> Option<i64> {
    let v = frame.read_long_if_long(lo)?;
    (frame.read_long_if_long(hi) == Some(v)).then_some(v)
}

// cite: libcore Long.java#numberOfTrailingZeros
fn fast_long_trailing_zeros(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_int(v.trailing_zeros() as i32)
}

// cite: libcore Long.java#numberOfLeadingZeros
fn fast_long_leading_zeros(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_int(v.leading_zeros() as i32)
}

// cite: libcore Long.java#bitCount
fn fast_long_bit_count(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_int(v.count_ones() as i32)
}

// cite: libcore Long.java#hashCode
fn fast_long_hash_code(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    let u = v as u64;
    raw_int((u ^ (u >> 32)) as i32)
}

// cite: libcore Long.java#signum
fn fast_long_signum(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_int(v.signum() as i32)
}

// cite: libcore Long.java#rotateLeft
fn fast_long_rotate_left(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 3 {
        return Ok(None);
    }
    let (Some(v), Some(d)) = (
        read_wide_long(frame, args[0], args[1]),
        frame.read_int_if_int(args[2]),
    ) else {
        return Ok(None);
    };
    raw_long(v.rotate_left(d as u32))
}

// cite: libcore Long.java#rotateRight
fn fast_long_rotate_right(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 3 {
        return Ok(None);
    }
    let (Some(v), Some(d)) = (
        read_wide_long(frame, args[0], args[1]),
        frame.read_int_if_int(args[2]),
    ) else {
        return Ok(None);
    };
    raw_long(v.rotate_right(d as u32))
}

// cite: libcore Long.java#compare
fn fast_long_compare(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 4 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        read_wide_long(frame, args[0], args[1]),
        read_wide_long(frame, args[2], args[3]),
    ) else {
        return Ok(None);
    };
    raw_int(match a.cmp(&b) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

// cite: libcore Long.java#compareUnsigned
fn fast_long_compare_unsigned(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 4 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        read_wide_long(frame, args[0], args[1]),
        read_wide_long(frame, args[2], args[3]),
    ) else {
        return Ok(None);
    };
    raw_int(match (a as u64).cmp(&(b as u64)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

// cite: libcore Long.java#valueOf
fn fast_long_value_of(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_reference(Rc::from(format!("Ljava/lang/Long;:{v}"))),
    )))
}

// cite: libcore Long.java#longValue
fn fast_long_long_value(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((RegTag::Reference, _)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some(r) = frame.read_boxed_str(args[0]) else {
        return Ok(None);
    };
    let Some(rest) = r.strip_prefix("Ljava/lang/Long;:") else {
        return Ok(None);
    };
    let Ok(v) = rest.parse::<i64>() else {
        return Ok(None);
    };
    raw_long(v)
}

// cite: libcore Boolean.java#booleanValue
fn fast_boolean_boolean_value(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((RegTag::Reference, _)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    match frame.read_boxed_str(args[0]) {
        Some("Ljava/lang/Boolean;:true") => raw_int(1),
        Some("Ljava/lang/Boolean;:false") => raw_int(0),
        _ => Ok(None),
    }
}

// cite: libcore Boolean.java#valueOf
fn fast_boolean_value_of(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    Ok(Some(DexInvocationResult::RawValue(
        DexPendingResult::from_reference(cached_boolean_box(v != 0)),
    )))
}

// cite: libcore Boolean.java#hashCode
fn fast_boolean_static_hash_code(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(if v != 0 { 1231 } else { 1237 })
}

// cite: libcore Float.java#intBitsToFloat
fn fast_float_int_bits_to_float(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_float(f32::from_bits(v as u32))
}

#[inline]
fn read_float_arg(frame: &DexFrame, reg: u16) -> Option<f32> {
    let (tag, word) = frame.read_tag_word(reg)?;
    match tag {
        RegTag::Float => Some(f32::from_bits(word as u32)),
        RegTag::Int => Some(f32::from_bits(word as u32)),
        _ => None,
    }
}

// cite: libcore Float.java#floatToRawIntBits
fn fast_float_to_raw_int_bits(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = read_float_arg(frame, args[0]) else {
        return Ok(None);
    };
    raw_int(v.to_bits() as i32)
}

// cite: libcore Float.java#floatToIntBits
fn fast_float_to_int_bits(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = read_float_arg(frame, args[0]) else {
        return Ok(None);
    };
    raw_int(if v.is_nan() {
        0x7fc0_0000
    } else {
        v.to_bits() as i32
    })
}

// cite: libcore Float.java#isNaN
fn fast_float_is_nan(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = read_float_arg(frame, args[0]) else {
        return Ok(None);
    };
    raw_int(i32::from(v.is_nan()))
}

// cite: libcore Float.java#isInfinite
fn fast_float_is_infinite(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(v) = read_float_arg(frame, args[0]) else {
        return Ok(None);
    };
    raw_int(i32::from(v.is_infinite()))
}

// cite: libcore Double.java#doubleToRawLongBits
fn fast_double_to_raw_long_bits(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_long(v)
}

// cite: libcore Double.java#longBitsToDouble
fn fast_double_long_bits_to_double(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_long(v)
}

// cite: libcore Double.java#isNaN
fn fast_double_is_nan(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_int(i32::from(f64::from_bits(v as u64).is_nan()))
}

// cite: libcore Math.java#min
fn fast_math_min_int(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        frame.read_int_if_int(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    raw_int(a.min(b))
}

// cite: libcore Math.java#max
fn fast_math_max_int(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        frame.read_int_if_int(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    raw_int(a.max(b))
}

// cite: libcore Math.java#abs
fn fast_math_abs_int(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(a) = frame.read_int_if_int(args[0]) else {
        return Ok(None);
    };
    raw_int(a.wrapping_abs())
}

// cite: libcore Math.java#min
fn fast_math_min_long(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 4 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        read_wide_long(frame, args[0], args[1]),
        read_wide_long(frame, args[2], args[3]),
    ) else {
        return Ok(None);
    };
    raw_long(a.min(b))
}

// cite: libcore Math.java#max
fn fast_math_max_long(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 4 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        read_wide_long(frame, args[0], args[1]),
        read_wide_long(frame, args[2], args[3]),
    ) else {
        return Ok(None);
    };
    raw_long(a.max(b))
}

// cite: libcore Math.java#abs
fn fast_math_abs_long(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(a) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_long(a.wrapping_abs())
}

// cite: libcore Math.java#min
fn fast_math_min_float(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        read_float_arg(frame, args[0]),
        read_float_arg(frame, args[1]),
    ) else {
        return Ok(None);
    };
    let out = if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 && (a.is_sign_negative() || b.is_sign_negative()) {
        -0.0
    } else if a < b {
        a
    } else {
        b
    };
    raw_float(out)
}

// cite: libcore Math.java#max
fn fast_math_max_float(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        read_float_arg(frame, args[0]),
        read_float_arg(frame, args[1]),
    ) else {
        return Ok(None);
    };
    let out = if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 && (a.is_sign_positive() || b.is_sign_positive()) {
        0.0
    } else if a > b {
        a
    } else {
        b
    };
    raw_float(out)
}

// cite: libcore Math.java#abs
fn fast_math_abs_float(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(a) = read_float_arg(frame, args[0]) else {
        return Ok(None);
    };
    raw_float(f32::from_bits(a.to_bits() & 0x7fff_ffff))
}

// cite: libcore Math.java#round
fn fast_math_round_float(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(a) = read_float_arg(frame, args[0]) else {
        return Ok(None);
    };
    if a.is_nan() {
        return raw_int(0);
    }
    let rounded = (a + 0.5).floor();
    let out = if rounded >= i32::MAX as f32 {
        i32::MAX
    } else if rounded <= i32::MIN as f32 {
        i32::MIN
    } else {
        rounded as i32
    };
    raw_int(out)
}

// cite: libcore Math.java#floor
fn fast_math_floor_double(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_long(f64::from_bits(v as u64).floor().to_bits() as i64)
}

// cite: libcore Math.java#ceil
fn fast_math_ceil_double(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_long(f64::from_bits(v as u64).ceil().to_bits() as i64)
}

// cite: libcore Math.java#sqrt
fn fast_math_sqrt_double(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(v) = read_wide_long(frame, args[0], args[1]) else {
        return Ok(None);
    };
    raw_long(f64::from_bits(v as u64).sqrt().to_bits() as i64)
}

// cite: libcore Thread.java#currentThread
fn fast_thread_current_thread(
    handler: &mut DexRunInvocationHandler<'_>,
    _frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if !args.is_empty() {
        return Ok(None);
    }
    raw_value(
        handler
            .program
            .runtime
            .vm
            .borrow()
            .current_guest_thread
            .clone(),
    )
}

// cite: libcore System.java#nanoTime
fn fast_system_nano_time(
    handler: &mut DexRunInvocationHandler<'_>,
    _frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if !args.is_empty() {
        return Ok(None);
    }
    raw_long(handler.program.runtime.current_monotonic_time_nanos())
}

// cite: libcore System.java#currentTimeMillis
fn fast_system_current_time_millis(
    handler: &mut DexRunInvocationHandler<'_>,
    _frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if !args.is_empty() {
        return Ok(None);
    }
    raw_long(handler.program.runtime.current_wall_clock_millis())
}

// cite: libcore System.java#identityHashCode
fn fast_system_identity_hash_code(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((tag, word)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    match tag {
        RegTag::Null => raw_int(0),
        RegTag::Object | RegTag::BoxedObject => raw_int(hash_object_id(word)),
        RegTag::String => {
            let Some(s) = frame.read_boxed_str(args[0]) else {
                return Ok(None);
            };
            raw_int(hash_prefixed_str(b"string:", s))
        }
        RegTag::Reference => {
            let Some(r) = frame.read_boxed_str(args[0]) else {
                return Ok(None);
            };
            raw_int(hash_prefixed_str(b"reference:", r))
        }
        _ => Ok(None),
    }
}

// cite: art array-inl.h#Memcpy
fn copy_to_range<T: Copy>(
    destination: &mut [T],
    position: usize,
    copied: &[T],
) -> Option<DexInvocationResult> {
    destination
        .get_mut(position..position.saturating_add(copied.len()))?
        .copy_from_slice(copied);
    Some(DexInvocationResult::Void)
}

// cite: libcore System.java#arraycopy
fn fast_system_arraycopy(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 5 {
        return Ok(None);
    }
    let (Some(src_id), Some(src_pos), Some(dst_id), Some(dst_pos), Some(length)) = (
        frame.read_object_id(args[0]),
        frame.read_int_if_int(args[1]),
        frame.read_object_id(args[2]),
        frame.read_int_if_int(args[3]),
        frame.read_int_if_int(args[4]),
    ) else {
        return Ok(None);
    };
    if src_pos < 0 || dst_pos < 0 || length < 0 {
        return Ok(None);
    }
    let (src_pos, dst_pos, length) = (src_pos as usize, dst_pos as usize, length as usize);
    let mut runtime = handler.program.runtime.heap.borrow_mut();
    if src_id == dst_id {
        let Some(arr) = runtime.array_entries.get_by_id_mut(src_id) else {
            return Ok(None);
        };
        let len = arr.len();
        if src_pos.saturating_add(length) > len || dst_pos.saturating_add(length) > len {
            return Ok(None);
        }
        arr.copy_within(src_pos..src_pos + length, dst_pos);
        return Ok(Some(DexInvocationResult::Void));
    }
    let Some(src_arr) = runtime.array_entries.get_by_id(src_id) else {
        return Ok(None);
    };
    if src_pos.saturating_add(length) > src_arr.len() {
        return Ok(None);
    }
    match src_arr {
        RuntimeArray::Byte(src) => {
            let copied = src[src_pos..src_pos + length].to_vec();
            let Some(RuntimeArray::Byte(dst)) = runtime.array_entries.get_by_id_mut(dst_id) else {
                return Ok(None);
            };
            Ok(copy_to_range(dst, dst_pos, &copied))
        }
        RuntimeArray::Int(src) => {
            let copied = src[src_pos..src_pos + length].to_vec();
            let Some(RuntimeArray::Int(dst)) = runtime.array_entries.get_by_id_mut(dst_id) else {
                return Ok(None);
            };
            Ok(copy_to_range(dst, dst_pos, &copied))
        }
        RuntimeArray::Long(src) => {
            let copied = src[src_pos..src_pos + length].to_vec();
            let Some(RuntimeArray::Long(dst)) = runtime.array_entries.get_by_id_mut(dst_id) else {
                return Ok(None);
            };
            Ok(copy_to_range(dst, dst_pos, &copied))
        }
        RuntimeArray::Object {
            tags, words, boxed, ..
        } => {
            let st: Vec<u8> = tags[src_pos..src_pos + length].to_vec();
            let sw: Vec<u64> = words[src_pos..src_pos + length].to_vec();
            let sb: Vec<Option<Rc<str>>> = if boxed.is_empty() {
                Vec::new()
            } else {
                (0..length)
                    .map(|off| boxed.get(src_pos + off).and_then(Clone::clone))
                    .collect()
            };
            let Some(RuntimeArray::Object {
                tags: dt,
                words: dw,
                boxed: db,
                ..
            }) = runtime.array_entries.get_by_id_mut(dst_id)
            else {
                return Ok(None);
            };
            if dst_pos.saturating_add(length) > dt.len() {
                return Ok(None);
            }
            dt[dst_pos..dst_pos + length].copy_from_slice(&st);
            dw[dst_pos..dst_pos + length].copy_from_slice(&sw);
            if sb.is_empty() {
                if !db.is_empty() {
                    let end = (dst_pos + length).min(db.len());
                    if dst_pos < end {
                        for entry in &mut db[dst_pos..end] {
                            *entry = None;
                        }
                    }
                }
            } else {
                for (off, val) in sb.into_iter().enumerate() {
                    if val.is_some() && db.len() <= dst_pos + off {
                        db.resize_with(dst_pos + off + 1, || None);
                    }
                    if let Some(slot) = db.get_mut(dst_pos + off) {
                        *slot = val;
                    }
                }
            }
            Ok(Some(DexInvocationResult::Void))
        }
    }
}

// cite: libcore String.java#length
// cite: libcore CharSequence.java#length
fn fast_string_length(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((tag, word)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let len = match tag {
        RegTag::String => {
            let Some(text) = frame.read_boxed_str(args[0]) else {
                return Ok(None);
            };
            if text.is_ascii() {
                text.len()
            } else {
                text.encode_utf16().count()
            }
        }
        RegTag::Object | RegTag::BoxedObject => {
            let runtime = handler.program.runtime.framework.text.borrow();
            let Some(text) = runtime
                .string_values
                .get_id(word)
                .or_else(|| runtime.string_builder_values.get_id(word))
            else {
                return Ok(None);
            };
            if text.is_ascii() {
                text.len()
            } else {
                text.encode_utf16().count()
            }
        }
        _ => return Ok(None),
    };
    let Ok(len) = i32::try_from(len) else {
        return Ok(None);
    };
    raw_int(len)
}

// cite: libcore String.java#charAt
// cite: libcore CharSequence.java#charAt
fn fast_string_char_at(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some((tag, word)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some(index) = frame.read_int_if_int(args[1]) else {
        return Ok(None);
    };
    let Ok(index) = usize::try_from(index) else {
        return Ok(None);
    };
    let code_unit = match tag {
        RegTag::String => {
            let Some(text) = frame.read_boxed_str(args[0]) else {
                return Ok(None);
            };
            if text.is_ascii() {
                let Some(&b) = text.as_bytes().get(index) else {
                    return Ok(None);
                };
                i32::from(b)
            } else {
                let Some(u) = text.encode_utf16().nth(index) else {
                    return Ok(None);
                };
                i32::from(u)
            }
        }
        RegTag::Object | RegTag::BoxedObject => {
            let runtime = handler.program.runtime.framework.text.borrow();
            let Some(text) = runtime
                .string_values
                .get_id(word)
                .or_else(|| runtime.string_builder_values.get_id(word))
            else {
                return Ok(None);
            };
            if text.is_ascii() {
                let Some(&b) = text.as_bytes().get(index) else {
                    return Ok(None);
                };
                i32::from(b)
            } else {
                let Some(u) = text.encode_utf16().nth(index) else {
                    return Ok(None);
                };
                i32::from(u)
            }
        }
        _ => return Ok(None),
    };
    raw_int(code_unit)
}

// cite: libcore String.java#isEmpty
fn fast_string_is_empty(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((RegTag::String, _)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some(text) = frame.read_boxed_str(args[0]) else {
        return Ok(None);
    };
    raw_int(i32::from(text.is_empty()))
}

// cite: libcore String.java#hashCode
fn fast_string_hash_code(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some((RegTag::String, _)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some(text) = frame.read_boxed_str(args[0]) else {
        return Ok(None);
    };
    let mut hash = 0i32;
    if text.is_ascii() {
        for &b in text.as_bytes() {
            hash = hash.wrapping_mul(31).wrapping_add(i32::from(b));
        }
    } else {
        for unit in text.encode_utf16() {
            hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
        }
    }
    raw_int(hash)
}

// cite: libcore String.java#equals
fn fast_string_equals(
    _handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some((tag0, word0)) = frame.read_tag_word(args[0]) else {
        return Ok(None);
    };
    let Some((tag1, word1)) = frame.read_tag_word(args[1]) else {
        return Ok(None);
    };
    if !matches!(tag0, RegTag::String | RegTag::BoxedString) {
        return Ok(None);
    }
    match tag1 {
        RegTag::String if tag0 == RegTag::String => raw_int(i32::from(word0 == word1)),
        RegTag::String | RegTag::BoxedString => {
            let (Some(s0), Some(s1)) =
                (frame.read_boxed_str(args[0]), frame.read_boxed_str(args[1]))
            else {
                return Ok(None);
            };
            raw_int(i32::from(s0 == s1))
        }
        RegTag::Object | RegTag::BoxedObject => Ok(None),
        _ => raw_int(0),
    }
}

// cite: libcore Reference.java#get
// cite: libcore WeakReference.java#WeakReference
fn fast_reference_get(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(id) = frame.read_registered_object_id(args[0]) else {
        return Ok(None);
    };
    let Some(layout) = fast_object_layout(handler.program, id) else {
        return Ok(None);
    };
    if !handler.program.layout_is_plain_reference(layout, id) {
        return Ok(None);
    }
    let value = handler
        .program
        .runtime
        .framework
        .collections
        .borrow()
        .weak_reference_values
        .get_id(id)
        .cloned()
        .unwrap_or(DexValue::Null);
    raw_value(value)
}

fn fast_enum_ordinal_for_reg(program: &DexProgram, frame: &DexFrame, reg: u16) -> Option<i32> {
    let (tag, word) = frame.read_tag_word(reg)?;
    match tag {
        RegTag::Object | RegTag::BoxedObject => program
            .runtime
            .heap
            .borrow()
            .enum_ordinal_by_id(word)
            .or_else(|| {
                let mut buf = [0u8; 32];
                let key = format_object_id_key(word, &mut buf);
                program
                    .runtime
                    .heap
                    .borrow()
                    .enum_values
                    .get(key)
                    .map(|v| v.ordinal)
            }),
        RegTag::Reference => {
            let value = frame.read_value(reg).ok()?;
            program.enum_ordinal_value(&value)
        }
        _ => None,
    }
}

// cite: libcore Enum.java#ordinal
fn fast_enum_ordinal(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(ord) = fast_enum_ordinal_for_reg(handler.program, frame, args[0]) else {
        return Ok(None);
    };
    raw_int(ord)
}

// cite: libcore Enum.java#compareTo
fn fast_enum_compare_to(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(a), Some(b)) = (
        fast_enum_ordinal_for_reg(handler.program, frame, args[0]),
        fast_enum_ordinal_for_reg(handler.program, frame, args[1]),
    ) else {
        return Ok(None);
    };
    raw_int(a - b)
}

#[inline]
fn fast_string_builder_return(frame: &DexFrame, reg: u16) -> Result<Option<DexInvocationResult>> {
    if let Some(id) = frame.read_registered_object_id(reg) {
        return raw_object_id(id);
    }
    let Ok(val) = frame.read_value(reg) else {
        return Ok(None);
    };
    raw_value(val)
}

// cite: libcore StringBuilder.java#StringBuilder
fn fast_string_builder_init_empty(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .insert_id(id, String::new());
    Ok(Some(DexInvocationResult::Void))
}

// cite: libcore StringBuilder.java#StringBuilder
fn fast_string_builder_init_capacity(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(id), Some(cap)) = (
        frame.read_object_id(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    if cap < 0 {
        return Ok(None);
    }
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .insert_id(id, String::with_capacity((cap as usize).min(4096)));
    Ok(Some(DexInvocationResult::Void))
}

// cite: libcore StringBuilder.java#StringBuilder
fn fast_string_builder_init_string(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    let Some((RegTag::String, _)) = frame.read_tag_word(args[1]) else {
        return Ok(None);
    };
    let Some(text) = frame.read_boxed_str(args[1]) else {
        return Ok(None);
    };
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .insert_id(id, text.to_owned());
    Ok(Some(DexInvocationResult::Void))
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_string(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    let Some((tag1, _)) = frame.read_tag_word(args[1]) else {
        return Ok(None);
    };
    let text = match tag1 {
        RegTag::Null => "null",
        RegTag::String => {
            let Some(s) = frame.read_boxed_str(args[1]) else {
                return Ok(None);
            };
            s
        }
        _ => return Ok(None),
    };
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .entry_id_or_default(id)
        .push_str(text);
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_char_sequence(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    let Some((tag1, word1)) = frame.read_tag_word(args[1]) else {
        return Ok(None);
    };
    match tag1 {
        RegTag::Null => {
            handler
                .program
                .runtime
                .framework
                .text
                .borrow_mut()
                .string_builder_values
                .entry_id_or_default(id)
                .push_str("null");
            fast_string_builder_return(frame, args[0])
        }
        RegTag::String => {
            let Some(s) = frame.read_boxed_str(args[1]) else {
                return Ok(None);
            };
            handler
                .program
                .runtime
                .framework
                .text
                .borrow_mut()
                .string_builder_values
                .entry_id_or_default(id)
                .push_str(s);
            fast_string_builder_return(frame, args[0])
        }
        RegTag::Object | RegTag::BoxedObject => {
            let other = {
                let runtime = handler.program.runtime.framework.text.borrow();
                runtime.string_builder_values.get_id(word1).cloned()
            };
            let Some(other) = other else {
                return Ok(None);
            };
            handler
                .program
                .runtime
                .framework
                .text
                .borrow_mut()
                .string_builder_values
                .entry_id_or_default(id)
                .push_str(&other);
            fast_string_builder_return(frame, args[0])
        }
        _ => Ok(None),
    }
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_char(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(id), Some(code)) = (
        frame.read_object_id(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    let Some(ch) = char::from_u32(code as u32) else {
        return Ok(None);
    };
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .entry_id_or_default(id)
        .push(ch);
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_int(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    use std::fmt::Write;
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(id), Some(val)) = (
        frame.read_object_id(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    let mut runtime = handler.program.runtime.framework.text.borrow_mut();
    let buf = runtime.string_builder_values.entry_id_or_default(id);
    let _ = write!(buf, "{val}");
    drop(runtime);
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_long(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    use std::fmt::Write;
    if args.len() != 3 {
        return Ok(None);
    }
    let (Some(id), Some(val)) = (
        frame.read_object_id(args[0]),
        read_wide_long(frame, args[1], args[2]),
    ) else {
        return Ok(None);
    };
    let mut runtime = handler.program.runtime.framework.text.borrow_mut();
    let buf = runtime.string_builder_values.entry_id_or_default(id);
    let _ = write!(buf, "{val}");
    drop(runtime);
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_boolean(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(id), Some(val)) = (
        frame.read_object_id(args[0]),
        frame.read_int_if_int(args[1]),
    ) else {
        return Ok(None);
    };
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .entry_id_or_default(id)
        .push_str(if val == 0 { "false" } else { "true" });
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_float(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let (Some(id), Some(val)) = (
        frame.read_object_id(args[0]),
        read_float_arg(frame, args[1]),
    ) else {
        return Ok(None);
    };
    let formatted = java_float_to_string(val);
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .entry_id_or_default(id)
        .push_str(&formatted);
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#append
fn fast_string_builder_append_object(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    let Some((tag1, _)) = frame.read_tag_word(args[1]) else {
        return Ok(None);
    };
    let text = match tag1 {
        RegTag::Null => "null",
        RegTag::String => {
            let Some(s) = frame.read_boxed_str(args[1]) else {
                return Ok(None);
            };
            s
        }
        RegTag::Reference => {
            let Some(r) = frame.read_boxed_str(args[1]) else {
                return Ok(None);
            };
            if let Some(v) = r
                .strip_prefix("Ljava/lang/Integer;:")
                .or_else(|| r.strip_prefix("Ljava/lang/Long;:"))
                .or_else(|| r.strip_prefix("Ljava/lang/Boolean;:"))
            {
                v
            } else {
                return Ok(None);
            }
        }
        _ => return Ok(None),
    };
    handler
        .program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_builder_values
        .entry_id_or_default(id)
        .push_str(text);
    fast_string_builder_return(frame, args[0])
}

// cite: libcore AbstractStringBuilder.java#length
fn fast_string_builder_length(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    let runtime = handler.program.runtime.framework.text.borrow();
    let Some(text) = runtime.string_builder_values.get_id(id) else {
        return Ok(None);
    };
    let len = if text.is_ascii() {
        text.len()
    } else {
        text.encode_utf16().count()
    };
    let Ok(len) = i32::try_from(len) else {
        return Ok(None);
    };
    raw_int(len)
}

// cite: libcore StringBuilder.java#toString
fn fast_string_builder_to_string(
    handler: &mut DexRunInvocationHandler<'_>,
    frame: &DexFrame,
    args: &[u16],
    _kind: DexInvokeKind,
) -> Result<Option<DexInvocationResult>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let Some(id) = frame.read_object_id(args[0]) else {
        return Ok(None);
    };
    let value: Rc<str> = handler
        .program
        .runtime
        .framework
        .text
        .borrow()
        .string_builder_values
        .get_id(id)
        .map_or_else(|| Rc::from(""), |s| Rc::from(s.as_str()));
    raw_value(DexValue::String(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invoke_fast(
        program: &DexProgram,
        class: &str,
        name: &str,
        return_type: &str,
        parameters: &[&str],
        kind: DexInvokeKind,
        frame: &DexFrame,
        args: &[u16],
    ) -> Option<DexValue> {
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: String::new(),
                return_type: return_type.to_owned(),
                parameters: parameters.iter().map(|s| (*s).to_owned()).collect(),
            },
        };
        let CachedFastBuiltin::Func(func) = resolve_fast_frame_builtin(&method) else {
            return None;
        };
        let mut handler = DexRunInvocationHandler {
            program,
            current_dex_file_index: 0,
            current_class_descriptor: None,
            depth: 0,
        };
        let res = func(&mut handler, frame, args, kind).unwrap()?;
        match res {
            DexInvocationResult::Void => Some(DexValue::Uninitialized),
            DexInvocationResult::Value(v) => Some(v),
            DexInvocationResult::RawValue(raw) => Some(raw.into_value().unwrap()),
            _ => None,
        }
    }

    #[test]
    fn fast_builtin_hash_matches_stable_hash_i32() {
        // cite: libcore Object.java#hashCode
        for id in [0u64, 1, 7, 42, 99999, u64::MAX] {
            assert_eq!(hash_object_id(id), stable_hash_i32(&format!("object:{id}")));
        }
        assert_eq!(
            hash_prefixed_str(b"string:", "hello"),
            stable_hash_i32("string:hello")
        );
        assert_eq!(
            hash_prefixed_str(b"reference:", "Ljava/lang/Integer;:7"),
            stable_hash_i32("reference:Ljava/lang/Integer;:7")
        );
    }

    #[test]
    fn fast_builtin_integer_long_boolean_and_string_match_libcore() {
        // cite: libcore Integer.java#rotateLeft, bitCount, valueOf
        // cite: libcore Long.java#numberOfTrailingZeros
        // cite: libcore String.java#length, charAt, hashCode
        let program = DexProgram::new(Vec::new());
        let mut frame = DexFrame::new_zeroed(8);
        frame.set_int(0, 0x1234_5678).unwrap();
        frame.set_int(1, 4).unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/Integer;",
                "rotateLeft",
                "I",
                &["I", "I"],
                DexInvokeKind::Static,
                &frame,
                &[0, 1],
            ),
            Some(DexValue::Int(0x1234_5678i32.rotate_left(4)))
        );
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/Integer;",
                "bitCount",
                "I",
                &["I"],
                DexInvokeKind::Static,
                &frame,
                &[0],
            ),
            Some(DexValue::Int(0x1234_5678i32.count_ones() as i32))
        );
        frame.set_long_pair(2, 0x1000).unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/Long;",
                "numberOfTrailingZeros",
                "I",
                &["J"],
                DexInvokeKind::Static,
                &frame,
                &[2, 3],
            ),
            Some(DexValue::Int(12))
        );
        frame
            .set_register(4, DexValue::String(Rc::from("a\u{1F600}z")))
            .unwrap();
        frame.set_int(5, 3).unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/String;",
                "length",
                "I",
                &[],
                DexInvokeKind::Virtual,
                &frame,
                &[4],
            ),
            Some(DexValue::Int(4))
        );
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/String;",
                "charAt",
                "C",
                &["I"],
                DexInvokeKind::Virtual,
                &frame,
                &[4, 5],
            ),
            Some(DexValue::Int(i32::from(b'z')))
        );
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/String;",
                "hashCode",
                "I",
                &[],
                DexInvokeKind::Virtual,
                &frame,
                &[4],
            ),
            Some(DexValue::Int(
                "a\u{1F600}z"
                    .encode_utf16()
                    .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
            ))
        );
    }

    #[test]
    fn fast_builtin_string_builder_matches_spec() {
        // cite: libcore StringBuilder.java#StringBuilder, append, length, toString
        // cite: frameworks-base Matrix.java#setTranslate, preTranslate
        // cite: frameworks-base RenderNode.java#hasDisplayList, getUniqueId
        let program = DexProgram::new(Vec::new());
        let _scope = program.enter_object_class_scope();
        let sb = program.allocate_object("Ljava/lang/StringBuilder;".to_owned());
        let mut frame = DexFrame::new_zeroed(10);
        frame.set_register(0, sb.clone()).unwrap();
        frame
            .set_register(1, DexValue::String(Rc::from("hi-")))
            .unwrap();
        frame.set_int(2, 42).unwrap();
        frame.set_int(3, i32::from(b'!')).unwrap();
        frame.set_long_pair(4, 999).unwrap();

        invoke_fast(
            &program,
            "Ljava/lang/StringBuilder;",
            "<init>",
            "V",
            &[],
            DexInvokeKind::Direct,
            &frame,
            &[0],
        )
        .unwrap();
        invoke_fast(
            &program,
            "Ljava/lang/StringBuilder;",
            "append",
            "Ljava/lang/StringBuilder;",
            &["Ljava/lang/String;"],
            DexInvokeKind::Virtual,
            &frame,
            &[0, 1],
        )
        .unwrap();
        invoke_fast(
            &program,
            "Ljava/lang/StringBuilder;",
            "append",
            "Ljava/lang/StringBuilder;",
            &["I"],
            DexInvokeKind::Virtual,
            &frame,
            &[0, 2],
        )
        .unwrap();
        invoke_fast(
            &program,
            "Ljava/lang/StringBuilder;",
            "append",
            "Ljava/lang/StringBuilder;",
            &["C"],
            DexInvokeKind::Virtual,
            &frame,
            &[0, 3],
        )
        .unwrap();
        invoke_fast(
            &program,
            "Ljava/lang/StringBuilder;",
            "append",
            "Ljava/lang/StringBuilder;",
            &["J"],
            DexInvokeKind::Virtual,
            &frame,
            &[0, 4, 5],
        )
        .unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/StringBuilder;",
                "toString",
                "Ljava/lang/String;",
                &[],
                DexInvokeKind::Virtual,
                &frame,
                &[0],
            ),
            Some(DexValue::String(Rc::from("hi-42!999")))
        );
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/StringBuilder;",
                "length",
                "I",
                &[],
                DexInvokeKind::Virtual,
                &frame,
                &[0],
            ),
            Some(DexValue::Int(9))
        );
    }

    // cite: libcore CharSequence.java#charAt, length
    // cite: libcore Reference.java#get
    #[test]
    fn fast_char_sequence_and_reference_get_match_contract() {
        let program = DexProgram::new(Vec::new());
        let _scope = program.enter_object_class_scope();
        let sb = program.allocate_object("Ljava/lang/StringBuilder;".to_owned());
        let weak = program.allocate_object("Ljava/lang/ref/WeakReference;".to_owned());
        let referent = program.allocate_object("Ljava/lang/Object;".to_owned());
        {
            program
                .runtime
                .framework
                .text
                .borrow_mut()
                .string_builder_values
                .insert_value(&sb, "hello".to_owned());
            program
                .runtime
                .framework
                .collections
                .borrow_mut()
                .weak_reference_values
                .insert_value(&weak, referent.clone());
        }

        let mut frame = DexFrame::new_zeroed(8);
        frame.set_register(0, sb).unwrap();
        frame.set_int(1, 1).unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/CharSequence;",
                "length",
                "I",
                &[],
                DexInvokeKind::Interface,
                &frame,
                &[0],
            ),
            Some(DexValue::Int(5))
        );
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/CharSequence;",
                "charAt",
                "C",
                &["I"],
                DexInvokeKind::Interface,
                &frame,
                &[0, 1],
            ),
            Some(DexValue::Int(i32::from(b'e')))
        );

        frame.set_register(2, weak).unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/ref/Reference;",
                "get",
                "Ljava/lang/Object;",
                &[],
                DexInvokeKind::Virtual,
                &frame,
                &[2],
            ),
            Some(referent)
        );

        let empty_weak = program.allocate_object("Ljava/lang/ref/WeakReference;".to_owned());
        frame.set_register(7, empty_weak).unwrap();
        assert_eq!(
            invoke_fast(
                &program,
                "Ljava/lang/ref/WeakReference;",
                "get",
                "Ljava/lang/Object;",
                &[],
                DexInvokeKind::Virtual,
                &frame,
                &[7],
            ),
            Some(DexValue::Null)
        );
    }
}
