use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
};

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[CLASSES];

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

fn get_and_set_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_and_set_int(invocation)
        .map(DexExecutionResult::Int))
}

fn get_and_add_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .unsafe_get_and_add_int(invocation)
        .map(DexExecutionResult::Int))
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
