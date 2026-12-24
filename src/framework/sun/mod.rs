use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::java::lang::reflect_impl::{
    class_reference_descriptor_from_value, unsafe_array_layout,
};
use crate::framework::vm::ClassInitializationResult;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
};

pub(crate) mod reflect;

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] =
    &[CLASSES, JDK_CLASSES, reflect::CLASSES];

const JDK_UNSAFE: &str = "Ljdk/internal/misc/Unsafe;";

const fn array_base_offset_of(name: &'static str, component: u8) -> StaticFieldSpec {
    match unsafe_array_layout(component) {
        Some((base, _)) => StaticFieldSpec::int(name, base),
        None => panic!(),
    }
}

const fn array_index_scale_of(name: &'static str, component: u8) -> StaticFieldSpec {
    match unsafe_array_layout(component) {
        Some((_, scale)) => StaticFieldSpec::int(name, scale),
        None => panic!(),
    }
}

// cite: libcore Unsafe.java#Unsafe, theUnsafe, ARRAY_BOOLEAN_BASE_OFFSET, ARRAY_BOOLEAN_INDEX_SCALE
const JDK_CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: JDK_UNSAFE,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[
        StaticFieldSpec {
            name: "theUnsafe",
            type_descriptor: JDK_UNSAFE,
            value: StaticFieldValue::Dynamic(the_jdk_unsafe),
        },
        StaticFieldSpec::int("ADDRESS_SIZE", 8),
        array_base_offset_of("ARRAY_BOOLEAN_BASE_OFFSET", b'Z'),
        array_base_offset_of("ARRAY_BYTE_BASE_OFFSET", b'B'),
        array_base_offset_of("ARRAY_SHORT_BASE_OFFSET", b'S'),
        array_base_offset_of("ARRAY_CHAR_BASE_OFFSET", b'C'),
        array_base_offset_of("ARRAY_INT_BASE_OFFSET", b'I'),
        array_base_offset_of("ARRAY_LONG_BASE_OFFSET", b'J'),
        array_base_offset_of("ARRAY_FLOAT_BASE_OFFSET", b'F'),
        array_base_offset_of("ARRAY_DOUBLE_BASE_OFFSET", b'D'),
        array_base_offset_of("ARRAY_OBJECT_BASE_OFFSET", b'L'),
        array_index_scale_of("ARRAY_BOOLEAN_INDEX_SCALE", b'Z'),
        array_index_scale_of("ARRAY_BYTE_INDEX_SCALE", b'B'),
        array_index_scale_of("ARRAY_SHORT_INDEX_SCALE", b'S'),
        array_index_scale_of("ARRAY_CHAR_INDEX_SCALE", b'C'),
        array_index_scale_of("ARRAY_INT_INDEX_SCALE", b'I'),
        array_index_scale_of("ARRAY_LONG_INDEX_SCALE", b'J'),
        array_index_scale_of("ARRAY_FLOAT_INDEX_SCALE", b'F'),
        array_index_scale_of("ARRAY_DOUBLE_INDEX_SCALE", b'D'),
        array_index_scale_of("ARRAY_OBJECT_INDEX_SCALE", b'L'),
    ],
    instance_fields: &[],
    methods: &[
        // cite: libcore Unsafe.java#getUnsafe, objectFieldOffset, ensureClassInitialized, arrayBaseOffset, arrayIndexScale, loadFence, storeStoreFence
        MethodSpec {
            name: "getUnsafe",
            proto: "()Ljdk/internal/misc/Unsafe;",
            handler: get_jdk_unsafe,
        },
        MethodSpec {
            name: "objectFieldOffset",
            proto: "(Ljava/lang/reflect/Field;)J",
            handler: object_field_offset,
        },
        MethodSpec {
            name: "objectFieldOffset",
            proto: "(Ljava/lang/Class;Ljava/lang/String;)J",
            handler: named_field_offset,
        },
        MethodSpec {
            name: "ensureClassInitialized",
            proto: "(Ljava/lang/Class;)V",
            handler: ensure_class_initialized,
        },
        MethodSpec {
            name: "arrayBaseOffset",
            proto: "(Ljava/lang/Class;)I",
            handler: array_base_offset,
        },
        MethodSpec {
            name: "arrayIndexScale",
            proto: "(Ljava/lang/Class;)I",
            handler: array_index_scale,
        },
        MethodSpec {
            name: "loadFence",
            proto: "()V",
            handler: fence,
        },
        MethodSpec {
            name: "storeStoreFence",
            proto: "()V",
            handler: fence,
        },
        // cite: libcore Unsafe.java#getReference, getReferenceVolatile, getReferenceAcquire, putReference, putReferenceVolatile, putReferenceRelease, compareAndSetReference, weakCompareAndSetReference, getAndSetReference
        MethodSpec {
            name: "getReference",
            proto: "(Ljava/lang/Object;J)Ljava/lang/Object;",
            handler: get_object_volatile,
        },
        MethodSpec {
            name: "getReferenceVolatile",
            proto: "(Ljava/lang/Object;J)Ljava/lang/Object;",
            handler: get_object_volatile,
        },
        MethodSpec {
            name: "getReferenceAcquire",
            proto: "(Ljava/lang/Object;J)Ljava/lang/Object;",
            handler: get_object_volatile,
        },
        MethodSpec {
            name: "putReference",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)V",
            handler: put_object_volatile,
        },
        MethodSpec {
            name: "putReferenceVolatile",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)V",
            handler: put_object_volatile,
        },
        MethodSpec {
            name: "putReferenceRelease",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)V",
            handler: put_object_volatile,
        },
        MethodSpec {
            name: "compareAndSetReference",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;Ljava/lang/Object;)Z",
            handler: compare_and_swap_object,
        },
        MethodSpec {
            name: "weakCompareAndSetReference",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;Ljava/lang/Object;)Z",
            handler: compare_and_swap_object,
        },
        MethodSpec {
            name: "getAndSetReference",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)Ljava/lang/Object;",
            handler: get_and_set_object,
        },
        // cite: libcore Unsafe.java#getInt, getIntVolatile, getIntUnaligned, putInt, putIntVolatile, putIntRelease, putIntOpaque, compareAndSetInt, getAndSetInt, getAndAddInt, getAndBitwiseAndInt
        MethodSpec {
            name: "getInt",
            proto: "(Ljava/lang/Object;J)I",
            handler: get_int_volatile,
        },
        MethodSpec {
            name: "getIntVolatile",
            proto: "(Ljava/lang/Object;J)I",
            handler: get_int_volatile,
        },
        MethodSpec {
            name: "getIntUnaligned",
            proto: "(Ljava/lang/Object;J)I",
            handler: get_int_volatile,
        },
        MethodSpec {
            name: "putInt",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "putIntVolatile",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "putIntRelease",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "putIntOpaque",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "compareAndSetInt",
            proto: "(Ljava/lang/Object;JII)Z",
            handler: compare_and_swap_int,
        },
        MethodSpec {
            name: "getAndSetInt",
            proto: "(Ljava/lang/Object;JI)I",
            handler: get_and_set_int,
        },
        MethodSpec {
            name: "getAndAddInt",
            proto: "(Ljava/lang/Object;JI)I",
            handler: get_and_add_int,
        },
        MethodSpec {
            name: "getAndBitwiseAndInt",
            proto: "(Ljava/lang/Object;JI)I",
            handler: get_and_bitwise_and_int,
        },
        // cite: libcore Unsafe.java#getLong, getLongVolatile, getLongOpaque, getLongUnaligned, putLong, putLongVolatile, putLongRelease, compareAndSetLong, getAndSetLong, getAndAddLong
        MethodSpec {
            name: "getLong",
            proto: "(Ljava/lang/Object;J)J",
            handler: get_long_volatile,
        },
        MethodSpec {
            name: "getLongVolatile",
            proto: "(Ljava/lang/Object;J)J",
            handler: get_long_volatile,
        },
        MethodSpec {
            name: "getLongOpaque",
            proto: "(Ljava/lang/Object;J)J",
            handler: get_long_volatile,
        },
        MethodSpec {
            name: "getLongUnaligned",
            proto: "(Ljava/lang/Object;J)J",
            handler: get_long_volatile,
        },
        MethodSpec {
            name: "putLong",
            proto: "(Ljava/lang/Object;JJ)V",
            handler: put_long_volatile,
        },
        MethodSpec {
            name: "putLongVolatile",
            proto: "(Ljava/lang/Object;JJ)V",
            handler: put_long_volatile,
        },
        MethodSpec {
            name: "putLongRelease",
            proto: "(Ljava/lang/Object;JJ)V",
            handler: put_long_volatile,
        },
        MethodSpec {
            name: "compareAndSetLong",
            proto: "(Ljava/lang/Object;JJJ)Z",
            handler: compare_and_swap_long,
        },
        MethodSpec {
            name: "getAndSetLong",
            proto: "(Ljava/lang/Object;JJ)J",
            handler: get_and_set_long,
        },
        MethodSpec {
            name: "getAndAddLong",
            proto: "(Ljava/lang/Object;JJ)J",
            handler: get_and_add_long,
        },
    ],
}];

// cite: libcore Unsafe.java#Unsafe, theUnsafe
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Lsun/misc/Unsafe;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[StaticFieldSpec {
        name: "theUnsafe",
        type_descriptor: "Lsun/misc/Unsafe;",
        value: StaticFieldValue::Dynamic(the_unsafe),
    }],
    instance_fields: &[],
    methods: &[
        // cite: libcore Unsafe.java#getUnsafe
        MethodSpec {
            name: "getUnsafe",
            proto: "()Lsun/misc/Unsafe;",
            handler: get_unsafe,
        },
        // cite: libcore Unsafe.java#objectFieldOffset, compareAndSwapObject, putObjectVolatile, getObjectVolatile, getAndSetObject, putOrderedObject, putObject, getObject
        MethodSpec {
            name: "objectFieldOffset",
            proto: "(Ljava/lang/reflect/Field;)J",
            handler: object_field_offset,
        },
        MethodSpec {
            name: "compareAndSwapObject",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;Ljava/lang/Object;)Z",
            handler: compare_and_swap_object,
        },
        MethodSpec {
            name: "putObjectVolatile",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)V",
            handler: put_object_volatile,
        },
        MethodSpec {
            name: "putOrderedObject",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)V",
            handler: put_object_volatile,
        },
        MethodSpec {
            name: "putObject",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)V",
            handler: put_object_volatile,
        },
        MethodSpec {
            name: "getObjectVolatile",
            proto: "(Ljava/lang/Object;J)Ljava/lang/Object;",
            handler: get_object_volatile,
        },
        MethodSpec {
            name: "getObject",
            proto: "(Ljava/lang/Object;J)Ljava/lang/Object;",
            handler: get_object_volatile,
        },
        MethodSpec {
            name: "getAndSetObject",
            proto: "(Ljava/lang/Object;JLjava/lang/Object;)Ljava/lang/Object;",
            handler: get_and_set_object,
        },
        // cite: libcore Unsafe.java#allocateInstance
        MethodSpec {
            name: "allocateInstance",
            proto: "(Ljava/lang/Class;)Ljava/lang/Object;",
            handler: allocate_instance,
        },
        // cite: libcore Unsafe.java#getByte, getChar, putChar, getShort, putShort
        MethodSpec {
            name: "getByte",
            proto: "(Ljava/lang/Object;J)B",
            handler: get_byte,
        },
        MethodSpec {
            name: "getChar",
            proto: "(Ljava/lang/Object;J)C",
            handler: get_char,
        },
        MethodSpec {
            name: "putChar",
            proto: "(Ljava/lang/Object;JC)V",
            handler: put_char,
        },
        MethodSpec {
            name: "getShort",
            proto: "(Ljava/lang/Object;J)S",
            handler: get_short,
        },
        MethodSpec {
            name: "putShort",
            proto: "(Ljava/lang/Object;JS)V",
            handler: put_short,
        },
        // cite: libcore Unsafe.java#arrayBaseOffset, arrayIndexScale
        MethodSpec {
            name: "arrayBaseOffset",
            proto: "(Ljava/lang/Class;)I",
            handler: array_base_offset,
        },
        MethodSpec {
            name: "arrayIndexScale",
            proto: "(Ljava/lang/Class;)I",
            handler: array_index_scale,
        },
        // cite: libcore Unsafe.java#getIntVolatile, getInt, putIntVolatile, putInt, putOrderedInt, compareAndSwapInt, getAndSetInt, getAndAddInt
        MethodSpec {
            name: "getIntVolatile",
            proto: "(Ljava/lang/Object;J)I",
            handler: get_int_volatile,
        },
        MethodSpec {
            name: "getInt",
            proto: "(Ljava/lang/Object;J)I",
            handler: get_int_volatile,
        },
        MethodSpec {
            name: "putIntVolatile",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "putInt",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "putOrderedInt",
            proto: "(Ljava/lang/Object;JI)V",
            handler: put_int_volatile,
        },
        MethodSpec {
            name: "compareAndSwapInt",
            proto: "(Ljava/lang/Object;JII)Z",
            handler: compare_and_swap_int,
        },
        MethodSpec {
            name: "getAndSetInt",
            proto: "(Ljava/lang/Object;JI)I",
            handler: get_and_set_int,
        },
        MethodSpec {
            name: "getAndAddInt",
            proto: "(Ljava/lang/Object;JI)I",
            handler: get_and_add_int,
        },
        // cite: libcore Unsafe.java#getLongVolatile, getLong, putLongVolatile, putLong, putOrderedLong, compareAndSwapLong, getAndSetLong, getAndAddLong
        MethodSpec {
            name: "getLongVolatile",
            proto: "(Ljava/lang/Object;J)J",
            handler: get_long_volatile,
        },
        MethodSpec {
            name: "getLong",
            proto: "(Ljava/lang/Object;J)J",
            handler: get_long_volatile,
        },
        MethodSpec {
            name: "putLongVolatile",
            proto: "(Ljava/lang/Object;JJ)V",
            handler: put_long_volatile,
        },
        MethodSpec {
            name: "putLong",
            proto: "(Ljava/lang/Object;JJ)V",
            handler: put_long_volatile,
        },
        MethodSpec {
            name: "putOrderedLong",
            proto: "(Ljava/lang/Object;JJ)V",
            handler: put_long_volatile,
        },
        MethodSpec {
            name: "compareAndSwapLong",
            proto: "(Ljava/lang/Object;JJJ)Z",
            handler: compare_and_swap_long,
        },
        MethodSpec {
            name: "getAndSetLong",
            proto: "(Ljava/lang/Object;JJ)J",
            handler: get_and_set_long,
        },
        MethodSpec {
            name: "getAndAddLong",
            proto: "(Ljava/lang/Object;JJ)J",
            handler: get_and_add_long,
        },
        // cite: libcore Unsafe.java#getBoolean, putBoolean, putByte, getFloat, putFloat, getDouble, putDouble
        MethodSpec {
            name: "getBoolean",
            proto: "(Ljava/lang/Object;J)Z",
            handler: get_boolean,
        },
        MethodSpec {
            name: "putBoolean",
            proto: "(Ljava/lang/Object;JZ)V",
            handler: put_boolean,
        },
        MethodSpec {
            name: "getFloat",
            proto: "(Ljava/lang/Object;J)F",
            handler: get_float,
        },
        MethodSpec {
            name: "putFloat",
            proto: "(Ljava/lang/Object;JF)V",
            handler: put_float,
        },
        MethodSpec {
            name: "getDouble",
            proto: "(Ljava/lang/Object;J)D",
            handler: get_double,
        },
        MethodSpec {
            name: "putDouble",
            proto: "(Ljava/lang/Object;JD)V",
            handler: put_double,
        },
        MethodSpec {
            name: "putByte",
            proto: "(Ljava/lang/Object;JB)V",
            handler: put_byte,
        },
    ],
}];

fn the_unsafe(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from("Lsun/misc/Unsafe;:theUnsafe")))
}

fn the_jdk_unsafe(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(jdk_unsafe())
}

fn jdk_unsafe() -> DexValue {
    DexValue::Reference(Rc::from("Ljdk/internal/misc/Unsafe;:theUnsafe"))
}

// cite: libcore Unsafe.java#getUnsafe
fn get_jdk_unsafe(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(jdk_unsafe())))
}

// cite: libcore Unsafe.java#loadFence, storeStoreFence
fn fence(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Unsafe.java#objectFieldOffset
fn named_field_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, class, name]) = call.args() else {
        return Ok(None);
    };
    let (Some(class), Some(name)) = (
        class_reference_descriptor_from_value(class),
        call.vm().string_text(name),
    ) else {
        return Ok(Some(null_pointer_exception(call)));
    };
    Ok(call
        .vm()
        .unsafe_named_field_offset(class, &name)
        .map(|offset| DexExecutionResult::Value(DexValue::Long(offset))))
}

fn null_pointer_exception(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/NullPointerException;"))
}

fn initialize_class(
    call: &FrameworkCall<'_>,
    descriptor: &str,
    result: Option<DexValue>,
) -> Result<Option<DexExecutionResult>> {
    let initialization = call
        .vm()
        .ensure_class_initialized(descriptor, call.depth() + 1)?;
    Ok(Some(match initialization {
        ClassInitializationResult::Complete => {
            result.map_or(DexExecutionResult::Void, DexExecutionResult::Value)
        }
        ClassInitializationResult::Throw(exception) => DexExecutionResult::Throw(exception),
        ClassInitializationResult::Parked(mut execution) => {
            if let Some(result) = result {
                execution.replace_void_result_after_current_steps(result);
            }
            DexExecutionResult::Parked(execution)
        }
    }))
}

// cite: libcore Unsafe.java#ensureClassInitialized
fn ensure_class_initialized(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match call.arg(1).and_then(class_reference_descriptor_from_value) {
        Some(class) => initialize_class(call, class, None),
        None => Ok(Some(null_pointer_exception(call))),
    }
}

// cite: libcore Unsafe.java#allocateInstance
fn allocate_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    match call.arg(1).and_then(class_reference_descriptor_from_value) {
        Some(class) => initialize_class(call, class, Some(call.alloc_object(class))),
        None => Ok(Some(null_pointer_exception(call))),
    }
}

// cite: libcore Unsafe.java#getUnsafe
fn get_unsafe(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let exception = call
        .vm()
        .allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Ljava/lang/SecurityException;".to_owned(),
            detail_message: Some("Unsafe access denied".to_owned()),
        });
    Ok(Some(DexExecutionResult::Throw(exception)))
}

fn object_field_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_object_field_offset(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn array_base_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_array_base_offset(invocation)
        .map(DexExecutionResult::Int))
}

fn array_index_scale(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_array_index_scale(invocation)
        .map(DexExecutionResult::Int))
}

fn compare_and_swap_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_compare_and_swap_object(invocation)
        .map(DexExecutionResult::Int))
}

fn put_object_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_put_object_volatile(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_object_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_object_volatile(invocation)
        .map(DexExecutionResult::Value))
}

fn get_and_set_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_and_set_object(invocation)
        .map(DexExecutionResult::Value))
}

fn get_int_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_int_volatile(invocation)
        .map(DexExecutionResult::Int))
}

fn put_int_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_put_int_volatile(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn compare_and_swap_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_compare_and_swap_int(invocation)
        .map(DexExecutionResult::Int))
}

fn get_and_update_int(
    call: &mut FrameworkCall<'_>,
    update: fn(i32, i32) -> i32,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_and_update_int(invocation, update)
        .map(DexExecutionResult::Int))
}

fn get_and_set_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_and_update_int(call, |_, next| next)
}

fn get_and_add_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_and_update_int(call, i32::wrapping_add)
}

// cite: libcore Unsafe.java#getAndBitwiseAndInt
fn get_and_bitwise_and_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_and_update_int(call, |current, mask| current & mask)
}

fn get_long_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_long_volatile(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn put_long_volatile(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_put_long_volatile(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn compare_and_swap_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_compare_and_swap_long(invocation)
        .map(DexExecutionResult::Int))
}

fn get_and_set_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_and_set_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn get_and_add_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_and_add_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn get_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_primitive(call, "Z")
}

fn put_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    put_primitive(call, "Z")
}

fn get_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_primitive(call, "F")
}

fn put_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    put_primitive(call, "F")
}

fn get_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_primitive(call, "D")
}

fn put_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    put_primitive(call, "D")
}

fn put_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    put_primitive(call, "B")
}

fn get_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_primitive(call, "B")
}

fn get_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_primitive(call, "C")
}

fn put_char(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    put_primitive(call, "C")
}

fn get_short(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    get_primitive(call, "S")
}

fn put_short(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    put_primitive(call, "S")
}

fn get_primitive(
    call: &mut FrameworkCall<'_>,
    type_descriptor: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_primitive(invocation, type_descriptor)
        .map(DexExecutionResult::Value))
}

fn put_primitive(
    call: &mut FrameworkCall<'_>,
    type_descriptor: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_put_primitive(invocation, type_descriptor)
        .map(|()| DexExecutionResult::Void))
}
