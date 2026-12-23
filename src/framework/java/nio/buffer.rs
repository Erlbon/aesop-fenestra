use std::cell::RefCell;
use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{NioArrayBacking, NioBuffer, NioBufferKind};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const NATIVE_LITTLE_ENDIAN: bool = cfg!(target_endian = "little");

// cite: libcore Buffer.java#Buffer, capacity, position, limit, mark, reset, clear, flip, rewind, remaining, hasRemaining, isDirect, isReadOnly
// cite: libcore ByteOrder.java#ByteOrder, BIG_ENDIAN, LITTLE_ENDIAN, nativeOrder
// cite: libcore ByteBuffer.java#ByteBuffer, allocate, allocateDirect, wrap, order, get, put, getShort, putShort, getInt, putInt, getFloat, putFloat, asFloatBuffer, asIntBuffer, asShortBuffer, duplicate, slice
// cite: libcore FloatBuffer.java#FloatBuffer, allocate, wrap, get, put, order
// cite: libcore IntBuffer.java#IntBuffer, allocate, wrap, get, put, order
// cite: libcore ShortBuffer.java#ShortBuffer, allocate, wrap, get, put, order
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/nio/Buffer;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "capacity",
                proto: "()I",
                handler: buffer_capacity,
            },
            MethodSpec {
                name: "position",
                proto: "()I",
                handler: buffer_get_position,
            },
            MethodSpec {
                name: "position",
                proto: "(I)Ljava/nio/Buffer;",
                handler: buffer_set_position,
            },
            MethodSpec {
                name: "limit",
                proto: "()I",
                handler: buffer_get_limit,
            },
            MethodSpec {
                name: "limit",
                proto: "(I)Ljava/nio/Buffer;",
                handler: buffer_set_limit,
            },
            MethodSpec {
                name: "mark",
                proto: "()Ljava/nio/Buffer;",
                handler: buffer_mark,
            },
            MethodSpec {
                name: "reset",
                proto: "()Ljava/nio/Buffer;",
                handler: buffer_reset,
            },
            MethodSpec {
                name: "clear",
                proto: "()Ljava/nio/Buffer;",
                handler: buffer_clear,
            },
            MethodSpec {
                name: "flip",
                proto: "()Ljava/nio/Buffer;",
                handler: buffer_flip,
            },
            MethodSpec {
                name: "rewind",
                proto: "()Ljava/nio/Buffer;",
                handler: buffer_rewind,
            },
            MethodSpec {
                name: "remaining",
                proto: "()I",
                handler: buffer_remaining,
            },
            MethodSpec {
                name: "hasRemaining",
                proto: "()Z",
                handler: buffer_has_remaining,
            },
            MethodSpec {
                name: "isDirect",
                proto: "()Z",
                handler: buffer_is_direct,
            },
            MethodSpec {
                name: "isReadOnly",
                proto: "()Z",
                handler: return_false,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/ByteOrder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "BIG_ENDIAN",
                type_descriptor: "Ljava/nio/ByteOrder;",
                value: StaticFieldValue::Dynamic(byte_order_big_endian),
            },
            StaticFieldSpec {
                name: "LITTLE_ENDIAN",
                type_descriptor: "Ljava/nio/ByteOrder;",
                value: StaticFieldValue::Dynamic(byte_order_little_endian),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "nativeOrder",
                proto: "()Ljava/nio/ByteOrder;",
                handler: byte_order_native_order,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: byte_order_to_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/ByteBuffer;",
        superclass: Some("Ljava/nio/Buffer;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "allocate",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_allocate,
            },
            MethodSpec {
                name: "allocateDirect",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_allocate_direct,
            },
            MethodSpec {
                name: "wrap",
                proto: "([B)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_wrap,
            },
            MethodSpec {
                name: "wrap",
                proto: "([BII)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_wrap_range,
            },
            MethodSpec {
                name: "order",
                proto: "()Ljava/nio/ByteOrder;",
                handler: buffer_get_order,
            },
            MethodSpec {
                name: "order",
                proto: "(Ljava/nio/ByteOrder;)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_set_order,
            },
            MethodSpec {
                name: "position",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: buffer_set_position,
            },
            MethodSpec {
                name: "limit",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: buffer_set_limit,
            },
            MethodSpec {
                name: "clear",
                proto: "()Ljava/nio/ByteBuffer;",
                handler: buffer_clear,
            },
            MethodSpec {
                name: "flip",
                proto: "()Ljava/nio/ByteBuffer;",
                handler: buffer_flip,
            },
            MethodSpec {
                name: "rewind",
                proto: "()Ljava/nio/ByteBuffer;",
                handler: buffer_rewind,
            },
            MethodSpec {
                name: "get",
                proto: "()B",
                handler: byte_buffer_get_synced,
            },
            MethodSpec {
                name: "get",
                proto: "(I)B",
                handler: byte_buffer_get_at_synced,
            },
            MethodSpec {
                name: "get",
                proto: "([B)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_get_array_synced,
            },
            MethodSpec {
                name: "get",
                proto: "([BII)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_get_array_range_synced,
            },
            MethodSpec {
                name: "put",
                proto: "(B)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_synced,
            },
            MethodSpec {
                name: "put",
                proto: "(IB)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_at_synced,
            },
            MethodSpec {
                name: "put",
                proto: "([B)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_array_synced,
            },
            MethodSpec {
                name: "put",
                proto: "([BII)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_array_range_synced,
            },
            // cite: libcore ByteBuffer.java#put
            MethodSpec {
                name: "put",
                proto: "(Ljava/nio/ByteBuffer;)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_buffer_synced,
            },
            MethodSpec {
                name: "getShort",
                proto: "()S",
                handler: byte_buffer_get_short_synced,
            },
            MethodSpec {
                name: "getShort",
                proto: "(I)S",
                handler: byte_buffer_get_short_at_synced,
            },
            MethodSpec {
                name: "putShort",
                proto: "(S)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_short_synced,
            },
            MethodSpec {
                name: "putShort",
                proto: "(IS)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_short_at_synced,
            },
            MethodSpec {
                name: "getInt",
                proto: "()I",
                handler: byte_buffer_get_int_synced,
            },
            MethodSpec {
                name: "getInt",
                proto: "(I)I",
                handler: byte_buffer_get_int_at_synced,
            },
            MethodSpec {
                name: "putInt",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_int_synced,
            },
            MethodSpec {
                name: "putInt",
                proto: "(II)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_int_at_synced,
            },
            // cite: libcore ByteBuffer.java#getLong, putLong, getDouble, putDouble
            MethodSpec {
                name: "getLong",
                proto: "()J",
                handler: byte_buffer_get_long_synced,
            },
            MethodSpec {
                name: "getLong",
                proto: "(I)J",
                handler: byte_buffer_get_long_at_synced,
            },
            MethodSpec {
                name: "putLong",
                proto: "(J)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_long_synced,
            },
            MethodSpec {
                name: "putLong",
                proto: "(IJ)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_long_at_synced,
            },
            MethodSpec {
                name: "getDouble",
                proto: "()D",
                handler: byte_buffer_get_long_synced,
            },
            MethodSpec {
                name: "getDouble",
                proto: "(I)D",
                handler: byte_buffer_get_long_at_synced,
            },
            MethodSpec {
                name: "putDouble",
                proto: "(D)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_long_synced,
            },
            MethodSpec {
                name: "putDouble",
                proto: "(ID)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_long_at_synced,
            },
            MethodSpec {
                name: "getFloat",
                proto: "()F",
                handler: byte_buffer_get_float_synced,
            },
            MethodSpec {
                name: "getFloat",
                proto: "(I)F",
                handler: byte_buffer_get_float_at_synced,
            },
            MethodSpec {
                name: "putFloat",
                proto: "(F)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_float_synced,
            },
            MethodSpec {
                name: "putFloat",
                proto: "(IF)Ljava/nio/ByteBuffer;",
                handler: byte_buffer_put_float_at_synced,
            },
            MethodSpec {
                name: "asFloatBuffer",
                proto: "()Ljava/nio/FloatBuffer;",
                handler: byte_buffer_as_float_buffer,
            },
            MethodSpec {
                name: "asIntBuffer",
                proto: "()Ljava/nio/IntBuffer;",
                handler: byte_buffer_as_int_buffer,
            },
            MethodSpec {
                name: "asShortBuffer",
                proto: "()Ljava/nio/ShortBuffer;",
                handler: byte_buffer_as_short_buffer,
            },
            MethodSpec {
                name: "duplicate",
                proto: "()Ljava/nio/ByteBuffer;",
                handler: byte_buffer_duplicate,
            },
            MethodSpec {
                name: "slice",
                proto: "()Ljava/nio/ByteBuffer;",
                handler: byte_buffer_slice,
            },
            MethodSpec {
                name: "compact",
                proto: "()Ljava/nio/ByteBuffer;",
                handler: byte_buffer_compact_synced,
            },
            MethodSpec {
                name: "array",
                proto: "()[B",
                handler: byte_buffer_array,
            },
            MethodSpec {
                name: "hasArray",
                proto: "()Z",
                handler: buffer_has_array,
            },
            MethodSpec {
                name: "arrayOffset",
                proto: "()I",
                handler: return_zero,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/FloatBuffer;",
        superclass: Some("Ljava/nio/Buffer;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "allocate",
                proto: "(I)Ljava/nio/FloatBuffer;",
                handler: float_buffer_allocate,
            },
            MethodSpec {
                name: "wrap",
                proto: "([F)Ljava/nio/FloatBuffer;",
                handler: float_buffer_wrap,
            },
            MethodSpec {
                name: "wrap",
                proto: "([FII)Ljava/nio/FloatBuffer;",
                handler: float_buffer_wrap_range,
            },
            MethodSpec {
                name: "order",
                proto: "()Ljava/nio/ByteOrder;",
                handler: buffer_get_order,
            },
            MethodSpec {
                name: "position",
                proto: "(I)Ljava/nio/FloatBuffer;",
                handler: buffer_set_position,
            },
            MethodSpec {
                name: "limit",
                proto: "(I)Ljava/nio/FloatBuffer;",
                handler: buffer_set_limit,
            },
            MethodSpec {
                name: "clear",
                proto: "()Ljava/nio/FloatBuffer;",
                handler: buffer_clear,
            },
            MethodSpec {
                name: "flip",
                proto: "()Ljava/nio/FloatBuffer;",
                handler: buffer_flip,
            },
            MethodSpec {
                name: "rewind",
                proto: "()Ljava/nio/FloatBuffer;",
                handler: buffer_rewind,
            },
            MethodSpec {
                name: "get",
                proto: "()F",
                handler: float_buffer_get,
            },
            MethodSpec {
                name: "get",
                proto: "(I)F",
                handler: float_buffer_get_at,
            },
            MethodSpec {
                name: "get",
                proto: "([F)Ljava/nio/FloatBuffer;",
                handler: float_buffer_get_array,
            },
            MethodSpec {
                name: "get",
                proto: "([FII)Ljava/nio/FloatBuffer;",
                handler: float_buffer_get_array_range,
            },
            MethodSpec {
                name: "put",
                proto: "(F)Ljava/nio/FloatBuffer;",
                handler: float_buffer_put,
            },
            MethodSpec {
                name: "put",
                proto: "(IF)Ljava/nio/FloatBuffer;",
                handler: float_buffer_put_at,
            },
            MethodSpec {
                name: "put",
                proto: "([F)Ljava/nio/FloatBuffer;",
                handler: float_buffer_put_array,
            },
            MethodSpec {
                name: "put",
                proto: "([FII)Ljava/nio/FloatBuffer;",
                handler: float_buffer_put_array_range,
            },
            MethodSpec {
                name: "put",
                proto: "(Ljava/nio/FloatBuffer;)Ljava/nio/FloatBuffer;",
                handler: float_buffer_put_buffer,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/IntBuffer;",
        superclass: Some("Ljava/nio/Buffer;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "allocate",
                proto: "(I)Ljava/nio/IntBuffer;",
                handler: int_buffer_allocate,
            },
            MethodSpec {
                name: "wrap",
                proto: "([I)Ljava/nio/IntBuffer;",
                handler: int_buffer_wrap,
            },
            MethodSpec {
                name: "wrap",
                proto: "([III)Ljava/nio/IntBuffer;",
                handler: int_buffer_wrap_range,
            },
            MethodSpec {
                name: "order",
                proto: "()Ljava/nio/ByteOrder;",
                handler: buffer_get_order,
            },
            MethodSpec {
                name: "position",
                proto: "(I)Ljava/nio/IntBuffer;",
                handler: buffer_set_position,
            },
            MethodSpec {
                name: "limit",
                proto: "(I)Ljava/nio/IntBuffer;",
                handler: buffer_set_limit,
            },
            MethodSpec {
                name: "clear",
                proto: "()Ljava/nio/IntBuffer;",
                handler: buffer_clear,
            },
            MethodSpec {
                name: "flip",
                proto: "()Ljava/nio/IntBuffer;",
                handler: buffer_flip,
            },
            MethodSpec {
                name: "rewind",
                proto: "()Ljava/nio/IntBuffer;",
                handler: buffer_rewind,
            },
            MethodSpec {
                name: "get",
                proto: "()I",
                handler: int_buffer_get,
            },
            MethodSpec {
                name: "get",
                proto: "(I)I",
                handler: int_buffer_get_at,
            },
            MethodSpec {
                name: "put",
                proto: "(I)Ljava/nio/IntBuffer;",
                handler: int_buffer_put,
            },
            MethodSpec {
                name: "put",
                proto: "(II)Ljava/nio/IntBuffer;",
                handler: int_buffer_put_at,
            },
            MethodSpec {
                name: "put",
                proto: "([I)Ljava/nio/IntBuffer;",
                handler: int_buffer_put_array,
            },
            MethodSpec {
                name: "put",
                proto: "([III)Ljava/nio/IntBuffer;",
                handler: int_buffer_put_array_range,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/ShortBuffer;",
        superclass: Some("Ljava/nio/Buffer;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "allocate",
                proto: "(I)Ljava/nio/ShortBuffer;",
                handler: short_buffer_allocate,
            },
            MethodSpec {
                name: "wrap",
                proto: "([S)Ljava/nio/ShortBuffer;",
                handler: short_buffer_wrap,
            },
            MethodSpec {
                name: "wrap",
                proto: "([SII)Ljava/nio/ShortBuffer;",
                handler: short_buffer_wrap_range,
            },
            MethodSpec {
                name: "order",
                proto: "()Ljava/nio/ByteOrder;",
                handler: buffer_get_order,
            },
            MethodSpec {
                name: "position",
                proto: "(I)Ljava/nio/ShortBuffer;",
                handler: buffer_set_position,
            },
            MethodSpec {
                name: "limit",
                proto: "(I)Ljava/nio/ShortBuffer;",
                handler: buffer_set_limit,
            },
            MethodSpec {
                name: "clear",
                proto: "()Ljava/nio/ShortBuffer;",
                handler: buffer_clear,
            },
            MethodSpec {
                name: "flip",
                proto: "()Ljava/nio/ShortBuffer;",
                handler: buffer_flip,
            },
            MethodSpec {
                name: "rewind",
                proto: "()Ljava/nio/ShortBuffer;",
                handler: buffer_rewind,
            },
            MethodSpec {
                name: "get",
                proto: "()S",
                handler: short_buffer_get,
            },
            MethodSpec {
                name: "get",
                proto: "(I)S",
                handler: short_buffer_get_at,
            },
            MethodSpec {
                name: "put",
                proto: "(S)Ljava/nio/ShortBuffer;",
                handler: short_buffer_put,
            },
            MethodSpec {
                name: "put",
                proto: "(IS)Ljava/nio/ShortBuffer;",
                handler: short_buffer_put_at,
            },
            MethodSpec {
                name: "put",
                proto: "([S)Ljava/nio/ShortBuffer;",
                handler: short_buffer_put_array,
            },
            MethodSpec {
                name: "put",
                proto: "([SII)Ljava/nio/ShortBuffer;",
                handler: short_buffer_put_array_range,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/BufferOverflowException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn byte_order_ref(little_endian: bool) -> DexValue {
    DexValue::Reference(Rc::from(if little_endian {
        "Ljava/nio/ByteOrder;:LITTLE_ENDIAN"
    } else {
        "Ljava/nio/ByteOrder;:BIG_ENDIAN"
    }))
}

fn byte_order_big_endian(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(byte_order_ref(false))
}

fn byte_order_little_endian(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(byte_order_ref(true))
}

fn byte_order_native_order(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(byte_order_ref(
        NATIVE_LITTLE_ENDIAN,
    ))))
}

fn byte_order_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let text = match call.arg(0) {
        Some(DexValue::Reference(r)) if r.ends_with(":LITTLE_ENDIAN") => "LITTLE_ENDIAN",
        _ => "BIG_ENDIAN",
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text,
    )))))
}

fn return_false(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn throw_iae(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/IllegalArgumentException;"))
}

fn throw_ioobe(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/IndexOutOfBoundsException;"))
}

// cite: libcore BufferUnderflowException.java#BufferUnderflowException
fn throw_buffer_underflow(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/nio/BufferUnderflowException;"))
}

// cite: libcore BufferOverflowException.java#BufferOverflowException
fn throw_buffer_overflow(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/nio/BufferOverflowException;"))
}

fn read_f32_arg(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(v) => Some(*v),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

fn alloc_buffer(call: &FrameworkCall<'_>, descriptor: &str, buffer: NioBuffer) -> DexValue {
    let obj = call.alloc_object(descriptor);
    let key = call.value_identity_key(&obj);
    call.nio_mut().buffers.insert(key, buffer);
    obj
}

fn byte_backing(
    call: &FrameworkCall<'_>,
    key: &str,
) -> Option<(DexValue, usize, Rc<RefCell<Vec<u8>>>)> {
    let nio = call.nio();
    let buf = nio.buffers.get(key)?;
    if buf.kind != NioBufferKind::Byte {
        return None;
    }
    let backing = buf.array_backing.as_ref()?;
    Some((
        backing.array.clone(),
        backing.offset,
        Rc::clone(&buf.storage),
    ))
}

// cite: libcore ByteBuffer.java#wrap, array, arrayOffset
pub(super) fn sync_backing_in(call: &FrameworkCall<'_>, key: &str) {
    let Some((array, offset, storage)) = byte_backing(call, key) else {
        return;
    };
    let length = storage.borrow().len();
    let bytes: Vec<u8> = (0..length)
        .map(|index| match call.vm().array_get(&array, offset + index) {
            Some(DexValue::Int(value)) => value as u8,
            _ => 0,
        })
        .collect();
    *storage.borrow_mut() = bytes;
}

// cite: libcore ByteBuffer.java#wrap, array, arrayOffset
fn sync_backing_out(call: &FrameworkCall<'_>, key: &str) {
    let Some((array, offset, storage)) = byte_backing(call, key) else {
        return;
    };
    let bytes = storage.borrow().clone();
    for (index, byte) in bytes.into_iter().enumerate() {
        call.vm()
            .array_set(&array, offset + index, DexValue::Int(i32::from(byte as i8)));
    }
}

type BufferHandler = fn(&mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>>;

fn receiver_key(call: &FrameworkCall<'_>) -> Option<String> {
    call.arg(0)
        .map(|receiver| call.value_identity_key(receiver))
}

fn with_backing_read(
    call: &mut FrameworkCall<'_>,
    handler: BufferHandler,
) -> Result<Option<DexExecutionResult>> {
    if let Some(key) = receiver_key(call) {
        sync_backing_in(call, &key);
    }
    handler(call)
}

fn with_backing_write(
    call: &mut FrameworkCall<'_>,
    handler: BufferHandler,
) -> Result<Option<DexExecutionResult>> {
    let key = receiver_key(call);
    if let Some(key) = &key {
        sync_backing_in(call, key);
    }
    let result = handler(call);
    if let Some(key) = &key {
        sync_backing_out(call, key);
    }
    result
}

macro_rules! backing_read {
    ($name:ident, $inner:ident) => {
        fn $name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            with_backing_read(call, $inner)
        }
    };
}

macro_rules! backing_write {
    ($name:ident, $inner:ident) => {
        fn $name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            with_backing_write(call, $inner)
        }
    };
}

backing_read!(byte_buffer_get_synced, byte_buffer_get);
backing_read!(byte_buffer_get_at_synced, byte_buffer_get_at);
backing_read!(byte_buffer_get_array_synced, byte_buffer_get_array);
backing_read!(
    byte_buffer_get_array_range_synced,
    byte_buffer_get_array_range
);
backing_read!(byte_buffer_get_short_synced, byte_buffer_get_short);
backing_read!(byte_buffer_get_short_at_synced, byte_buffer_get_short_at);
backing_read!(byte_buffer_get_int_synced, byte_buffer_get_int);
backing_read!(byte_buffer_get_int_at_synced, byte_buffer_get_int_at);
backing_read!(byte_buffer_get_long_synced, byte_buffer_get_long);
backing_read!(byte_buffer_get_long_at_synced, byte_buffer_get_long_at);
backing_write!(byte_buffer_put_long_synced, byte_buffer_put_long);
backing_write!(byte_buffer_put_long_at_synced, byte_buffer_put_long_at);
backing_read!(byte_buffer_get_float_synced, byte_buffer_get_float);
backing_read!(byte_buffer_get_float_at_synced, byte_buffer_get_float_at);
backing_write!(byte_buffer_put_synced, byte_buffer_put);
backing_write!(byte_buffer_put_at_synced, byte_buffer_put_at);
backing_write!(byte_buffer_put_array_synced, byte_buffer_put_array);
backing_write!(
    byte_buffer_put_array_range_synced,
    byte_buffer_put_array_range
);
backing_write!(byte_buffer_put_buffer_synced, byte_buffer_put_buffer);
backing_write!(byte_buffer_put_short_synced, byte_buffer_put_short);
backing_write!(byte_buffer_put_short_at_synced, byte_buffer_put_short_at);
backing_write!(byte_buffer_put_int_synced, byte_buffer_put_int);
backing_write!(byte_buffer_put_int_at_synced, byte_buffer_put_int_at);
backing_write!(byte_buffer_put_float_synced, byte_buffer_put_float);
backing_write!(byte_buffer_put_float_at_synced, byte_buffer_put_float_at);
backing_write!(byte_buffer_compact_synced, byte_buffer_compact);

// cite: libcore ByteBuffer.java#compact
fn byte_buffer_compact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    let remaining = buf.remaining();
    let start = buf.byte_offset + buf.position;
    buf.storage
        .borrow_mut()
        .copy_within(start..start + remaining, buf.byte_offset);
    buf.position = remaining;
    buf.limit = buf.capacity;
    buf.mark = None;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_capacity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(cap) = call.nio().buffers.get(&key).map(|b| b.capacity as i32) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(cap)))
}

fn buffer_get_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(pos) = call.nio().buffers.get(&key).map(|b| b.position as i32) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(pos)))
}

fn buffer_set_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(new_pos)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    let Ok(pos) = usize::try_from(*new_pos) else {
        drop(nio);
        return Ok(Some(throw_iae(call)));
    };
    if pos > buf.limit {
        drop(nio);
        return Ok(Some(throw_iae(call)));
    }
    buf.position = pos;
    if buf.mark.is_some_and(|m| m > pos) {
        buf.mark = None;
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_get_limit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(lim) = call.nio().buffers.get(&key).map(|b| b.limit as i32) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(lim)))
}

fn buffer_set_limit(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(new_limit)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    let Ok(lim) = usize::try_from(*new_limit) else {
        drop(nio);
        return Ok(Some(throw_iae(call)));
    };
    if lim > buf.capacity {
        drop(nio);
        return Ok(Some(throw_iae(call)));
    }
    buf.limit = lim;
    if buf.position > lim {
        buf.position = lim;
    }
    if buf.mark.is_some_and(|m| m > lim) {
        buf.mark = None;
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_mark(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    buf.mark = Some(buf.position);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if let Some(mark) = buf.mark {
        buf.position = mark;
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    buf.position = 0;
    buf.limit = buf.capacity;
    buf.mark = None;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_flip(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    buf.limit = buf.position;
    buf.position = 0;
    buf.mark = None;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_rewind(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    buf.position = 0;
    buf.mark = None;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn buffer_remaining(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(rem) = call.nio().buffers.get(&key).map(|b| b.remaining() as i32) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(rem)))
}

fn buffer_has_remaining(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(has) = call.nio().buffers.get(&key).map(|b| b.position < b.limit) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(has))))
}

fn buffer_is_direct(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(direct) = call.nio().buffers.get(&key).map(|b| b.direct) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(direct))))
}

fn buffer_has_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(has_arr) = call.nio().buffers.get(&key).map(|b| !b.direct) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(has_arr))))
}

fn buffer_get_order(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(le) = call.nio().buffers.get(&key).map(|b| b.little_endian) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(byte_order_ref(le))))
}

fn byte_buffer_set_order(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, order]) = call.args() else {
        return Ok(None);
    };
    let le = matches!(order, DexValue::Reference(r) if r.ends_with(":LITTLE_ENDIAN"));
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    buf.little_endian = le;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore ByteBuffer.java#allocate, HeapByteBuffer
fn byte_buffer_allocate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap_arg)]) = call.args() else {
        return Ok(None);
    };
    let cap_arg = &(*cap_arg);
    let Ok(cap) = usize::try_from(*cap_arg) else {
        return Ok(Some(throw_iae(call)));
    };
    let Some(array) = call.vm().allocate_array("[B".to_owned(), *cap_arg) else {
        return Ok(Some(throw_iae(call)));
    };
    let mut buf = NioBuffer::allocate(NioBufferKind::Byte, cap, false);
    buf.array_backing = Some(NioArrayBacking { array, offset: 0 });
    let obj = alloc_buffer(call, "Ljava/nio/ByteBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn byte_buffer_allocate_direct(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    let Ok(cap) = usize::try_from(*cap) else {
        return Ok(Some(throw_iae(call)));
    };
    let obj = alloc_buffer(
        call,
        "Ljava/nio/ByteBuffer;",
        NioBuffer::allocate(NioBufferKind::Byte, cap, true),
    );
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn byte_buffer_wrap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    let mut bytes = Vec::with_capacity(len);
    for idx in 0..len {
        let v = match call.vm().array_get(array, idx) {
            Some(DexValue::Int(b)) => b as u8,
            _ => 0,
        };
        bytes.push(v);
    }
    let mut buf = NioBuffer::from_bytes(bytes, NioBufferKind::Byte, false);
    buf.array_backing = Some(NioArrayBacking {
        array: array.clone(),
        offset: 0,
    });
    let obj = alloc_buffer(call, "Ljava/nio/ByteBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn byte_buffer_wrap_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    if off.saturating_add(count) > len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut bytes = Vec::with_capacity(len);
    for idx in 0..len {
        let v = match call.vm().array_get(array, idx) {
            Some(DexValue::Int(b)) => b as u8,
            _ => 0,
        };
        bytes.push(v);
    }
    let mut buf = NioBuffer::from_bytes(bytes, NioBufferKind::Byte, false);
    buf.array_backing = Some(NioArrayBacking {
        array: array.clone(),
        offset: 0,
    });
    buf.position = off;
    buf.limit = off + count;
    let obj = alloc_buffer(call, "Ljava/nio/ByteBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn byte_buffer_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let b = buf.storage.borrow()[buf.byte_offset + buf.position] as i8;
    buf.position += 1;
    Ok(Some(DexExecutionResult::Int(i32::from(b))))
}

fn byte_buffer_get_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let b = buf.storage.borrow()[buf.byte_offset + idx] as i8;
    Ok(Some(DexExecutionResult::Int(i32::from(b))))
}

fn byte_buffer_get_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dst]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(dst) else {
        return Ok(None);
    };
    byte_buffer_get_into_array(call, receiver, dst, 0, len)
}

fn byte_buffer_get_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dst, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    byte_buffer_get_into_array(call, receiver, dst, off, count)
}

fn byte_buffer_get_into_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    dst: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(dst_len) = call.vm().array_len(dst) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > dst_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let key = call.value_identity_key(receiver);
    let slice = {
        let mut nio = call.nio_mut();
        let Some(buf) = nio.buffers.get_mut(&key) else {
            return Ok(None);
        };
        if length > buf.remaining() {
            drop(nio);
            return Ok(Some(throw_ioobe(call)));
        }
        let start = buf.byte_offset + buf.position;
        let out = buf.storage.borrow()[start..start + length].to_vec();
        buf.position += length;
        out
    };
    for (idx, b) in slice.into_iter().enumerate() {
        call.vm()
            .array_set(dst, offset + idx, DexValue::Int(i32::from(b as i8)));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let idx = buf.byte_offset + buf.position;
    buf.storage.borrow_mut()[idx] = *value as u8;
    buf.position += 1;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.storage.borrow_mut()[buf.byte_offset + idx] = *value as u8;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    byte_buffer_put_from_array(call, receiver, src, 0, len)
}

fn byte_buffer_put_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    byte_buffer_put_from_array(call, receiver, src, off, count)
}

fn byte_buffer_put_from_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    src: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(src_len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > src_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut bytes = Vec::with_capacity(length);
    for idx in offset..offset + length {
        let v = match call.vm().array_get(src, idx) {
            Some(DexValue::Int(b)) => b as u8,
            _ => 0,
        };
        bytes.push(v);
    }
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if length > buf.remaining() {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let start = buf.byte_offset + buf.position;
    buf.storage.borrow_mut()[start..start + length].copy_from_slice(&bytes);
    buf.position += length;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore ByteBuffer.java#put
fn byte_buffer_put_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    if matches!(src, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let receiver = receiver.clone();
    let dst_key = call.value_identity_key(&receiver);
    let src_key = call.value_identity_key(src);
    if dst_key == src_key {
        return Ok(Some(throw_iae(call)));
    }
    let mut nio = call.nio_mut();
    let (bytes, count) = {
        let Some(src_buf) = nio.buffers.get(&src_key) else {
            return Ok(None);
        };
        let count = src_buf.remaining();
        let start = src_buf.byte_offset + src_buf.position;
        let bytes = src_buf.storage.borrow()[start..start + count].to_vec();
        (bytes, count)
    };
    let Some(dst_buf) = nio.buffers.get_mut(&dst_key) else {
        return Ok(None);
    };
    if count > dst_buf.remaining() {
        drop(nio);
        return Ok(Some(throw_buffer_overflow(call)));
    }
    let start = dst_buf.byte_offset + dst_buf.position;
    dst_buf.storage.borrow_mut()[start..start + count].copy_from_slice(&bytes);
    dst_buf.position += count;
    if let Some(src_buf) = nio.buffers.get_mut(&src_key) {
        src_buf.position += count;
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn byte_buffer_get_short(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 2 {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u16_at(buf.position).unwrap_or(0) as i16;
    buf.position += 2;
    Ok(Some(DexExecutionResult::Int(i32::from(v))))
}

fn byte_buffer_get_short_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx.saturating_add(2) > buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u16_at(idx).unwrap_or(0) as i16;
    Ok(Some(DexExecutionResult::Int(i32::from(v))))
}

fn byte_buffer_put_short(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 2 {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u16_at(buf.position, *value as u16);
    buf.position += 2;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put_short_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx.saturating_add(2) > buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u16_at(idx, *value as u16);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 4 {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u32_at(buf.position).unwrap_or(0) as i32;
    buf.position += 4;
    Ok(Some(DexExecutionResult::Int(v)))
}

fn byte_buffer_get_int_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx.saturating_add(4) > buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u32_at(idx).unwrap_or(0) as i32;
    Ok(Some(DexExecutionResult::Int(v)))
}

fn byte_buffer_put_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 4 {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(buf.position, *value as u32);
    buf.position += 4;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put_int_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx.saturating_add(4) > buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(idx, *value as u32);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore ByteBuffer.java#getLong, getDouble
fn byte_buffer_get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 8 {
        drop(nio);
        return Ok(Some(throw_buffer_underflow(call)));
    }
    let v = buf.read_u64_at(buf.position).unwrap_or(0) as i64;
    buf.position += 8;
    Ok(Some(DexExecutionResult::Value(DexValue::Long(v))))
}

fn byte_buffer_get_long_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Some(idx) = usize::try_from(*index)
        .ok()
        .filter(|idx| idx.saturating_add(8) <= buf.limit)
    else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    let v = buf.read_u64_at(idx).unwrap_or(0) as i64;
    Ok(Some(DexExecutionResult::Value(DexValue::Long(v))))
}

// cite: libcore ByteBuffer.java#putLong, putDouble
fn byte_buffer_put_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Long(value), DexValue::Long(high)]) = call.args() else {
        return Ok(None);
    };
    if value != high {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 8 {
        drop(nio);
        return Ok(Some(throw_buffer_overflow(call)));
    }
    buf.write_u64_at(buf.position, *value as u64);
    buf.position += 8;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put_long_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Long(value), DexValue::Long(high)]) =
        call.args()
    else {
        return Ok(None);
    };
    if value != high {
        return Ok(None);
    }
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Some(idx) = usize::try_from(*index)
        .ok()
        .filter(|idx| idx.saturating_add(8) <= buf.limit)
    else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    buf.write_u64_at(idx, *value as u64);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_get_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 4 {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let bits = buf.read_u32_at(buf.position).unwrap_or(0);
    buf.position += 4;
    Ok(Some(DexExecutionResult::Value(DexValue::Float(
        f32::from_bits(bits),
    ))))
}

fn byte_buffer_get_float_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx.saturating_add(4) > buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let bits = buf.read_u32_at(idx).unwrap_or(0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(
        f32::from_bits(bits),
    ))))
}

fn byte_buffer_put_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, raw_value]) = call.args() else {
        return Ok(None);
    };
    let Some(value) = read_f32_arg(raw_value) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.remaining() < 4 {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(buf.position, value.to_bits());
    buf.position += 4;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn byte_buffer_put_float_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), raw_value]) = call.args() else {
        return Ok(None);
    };
    let Some(value) = read_f32_arg(raw_value) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx.saturating_add(4) > buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(idx, value.to_bits());
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn create_typed_view(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    kind: NioBufferKind,
    descriptor: &str,
) -> Option<DexValue> {
    let key = call.value_identity_key(receiver);
    let view = {
        let nio = call.nio();
        let parent = nio.buffers.get(&key)?;
        let cap = parent.remaining() / kind.element_size();
        NioBuffer {
            storage: Rc::clone(&parent.storage),
            byte_offset: parent.byte_offset + parent.position,
            capacity: cap,
            position: 0,
            limit: cap,
            mark: None,
            little_endian: parent.little_endian,
            direct: parent.direct,
            kind,
            array_backing: None,
        }
    };
    Some(alloc_buffer(call, descriptor, view))
}

fn byte_buffer_as_float_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(create_typed_view(
        call,
        receiver,
        NioBufferKind::Float,
        "Ljava/nio/FloatBuffer;",
    )
    .map(DexExecutionResult::Value))
}

fn byte_buffer_as_int_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(
        create_typed_view(call, receiver, NioBufferKind::Int, "Ljava/nio/IntBuffer;")
            .map(DexExecutionResult::Value),
    )
}

fn byte_buffer_as_short_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(create_typed_view(
        call,
        receiver,
        NioBufferKind::Short,
        "Ljava/nio/ShortBuffer;",
    )
    .map(DexExecutionResult::Value))
}

fn byte_buffer_duplicate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(cloned) = call.nio().buffers.get(&key).cloned() else {
        return Ok(None);
    };
    let obj = alloc_buffer(call, "Ljava/nio/ByteBuffer;", cloned);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn byte_buffer_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let slice = {
        let nio = call.nio();
        let Some(parent) = nio.buffers.get(&key) else {
            return Ok(None);
        };
        let cap = parent.remaining();
        NioBuffer {
            storage: Rc::clone(&parent.storage),
            byte_offset: parent.byte_offset + parent.position,
            capacity: cap,
            position: 0,
            limit: cap,
            mark: None,
            little_endian: false,
            direct: parent.direct,
            kind: NioBufferKind::Byte,
            array_backing: None,
        }
    };
    let obj = alloc_buffer(call, "Ljava/nio/ByteBuffer;", slice);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn byte_buffer_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some((array, _, _)) = byte_backing(call, &key) {
        return Ok(Some(DexExecutionResult::Value(array)));
    }
    let bytes = {
        let nio = call.nio();
        let Some(buf) = nio.buffers.get(&key) else {
            return Ok(None);
        };
        let copy = buf.storage.borrow().clone();
        copy
    };
    let elements = bytes
        .into_iter()
        .map(|b| DexValue::Int(i32::from(b as i8)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[B", elements),
    )))
}

fn float_buffer_allocate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    let Ok(cap) = usize::try_from(*cap) else {
        return Ok(Some(throw_iae(call)));
    };
    let mut buf = NioBuffer::allocate(NioBufferKind::Float, cap, false);
    buf.little_endian = NATIVE_LITTLE_ENDIAN;
    let obj = alloc_buffer(call, "Ljava/nio/FloatBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn float_buffer_wrap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    float_buffer_wrap_slice(call, array, 0, len)
}

fn float_buffer_wrap_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    float_buffer_wrap_slice(call, array, off, count)
}

fn float_buffer_wrap_slice(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut bytes = Vec::with_capacity(len * 4);
    for idx in 0..len {
        let bits = match call.vm().array_get(array, idx) {
            Some(ref v) => read_f32_arg(v).unwrap_or(0.0).to_bits(),
            None => 0,
        };
        let encoded = if NATIVE_LITTLE_ENDIAN {
            bits.to_le_bytes()
        } else {
            bits.to_be_bytes()
        };
        bytes.extend_from_slice(&encoded);
    }
    let mut buf = NioBuffer::from_bytes(bytes, NioBufferKind::Float, NATIVE_LITTLE_ENDIAN);
    buf.position = offset;
    buf.limit = offset + length;
    let obj = alloc_buffer(call, "Ljava/nio/FloatBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn float_buffer_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let bits = buf.read_u32_at(buf.position * 4).unwrap_or(0);
    buf.position += 1;
    Ok(Some(DexExecutionResult::Value(DexValue::Float(
        f32::from_bits(bits),
    ))))
}

fn float_buffer_get_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let bits = buf.read_u32_at(idx * 4).unwrap_or(0);
    Ok(Some(DexExecutionResult::Value(DexValue::Float(
        f32::from_bits(bits),
    ))))
}

fn float_buffer_get_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dst]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(dst) else {
        return Ok(None);
    };
    float_buffer_get_into_array(call, receiver, dst, 0, len)
}

fn float_buffer_get_array_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dst, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    float_buffer_get_into_array(call, receiver, dst, off, count)
}

fn float_buffer_get_into_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    dst: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(dst_len) = call.vm().array_len(dst) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > dst_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let key = call.value_identity_key(receiver);
    let values = {
        let mut nio = call.nio_mut();
        let Some(buf) = nio.buffers.get_mut(&key) else {
            return Ok(None);
        };
        if length > buf.remaining() {
            drop(nio);
            return Ok(Some(throw_ioobe(call)));
        }
        let mut out = Vec::with_capacity(length);
        for i in 0..length {
            let bits = buf.read_u32_at((buf.position + i) * 4).unwrap_or(0);
            out.push(f32::from_bits(bits));
        }
        buf.position += length;
        out
    };
    for (idx, val) in values.into_iter().enumerate() {
        call.vm().array_set(dst, offset + idx, DexValue::Float(val));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn float_buffer_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, raw_value]) = call.args() else {
        return Ok(None);
    };
    let Some(value) = read_f32_arg(raw_value) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(buf.position * 4, value.to_bits());
    buf.position += 1;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn float_buffer_put_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), raw_value]) = call.args() else {
        return Ok(None);
    };
    let Some(value) = read_f32_arg(raw_value) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(idx * 4, value.to_bits());
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn float_buffer_put_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    float_buffer_put_from_array(call, receiver, src, 0, len)
}

fn float_buffer_put_array_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    float_buffer_put_from_array(call, receiver, src, off, count)
}

fn float_buffer_put_from_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    src: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(src_len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > src_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut values = Vec::with_capacity(length);
    for idx in offset..offset + length {
        let bits = match call.vm().array_get(src, idx) {
            Some(ref v) => read_f32_arg(v).unwrap_or(0.0).to_bits(),
            None => 0,
        };
        values.push(bits);
    }
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if length > buf.remaining() {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    for (i, bits) in values.into_iter().enumerate() {
        buf.write_u32_at((buf.position + i) * 4, bits);
    }
    buf.position += length;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn float_buffer_put_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    let dst_key = call.value_identity_key(receiver);
    let src_key = call.value_identity_key(src);
    if dst_key == src_key {
        return Ok(Some(throw_iae(call)));
    }
    let mut nio = call.nio_mut();
    let src_values = {
        let Some(src_buf) = nio.buffers.get_mut(&src_key) else {
            return Ok(None);
        };
        let count = src_buf.remaining();
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(src_buf.read_u32_at((src_buf.position + i) * 4).unwrap_or(0));
        }
        out
    };
    let Some(dst_buf) = nio.buffers.get_mut(&dst_key) else {
        return Ok(None);
    };
    if src_values.len() > dst_buf.remaining() {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    for (i, bits) in src_values.iter().copied().enumerate() {
        dst_buf.write_u32_at((dst_buf.position + i) * 4, bits);
    }
    dst_buf.position += src_values.len();
    if let Some(src_buf) = nio.buffers.get_mut(&src_key) {
        src_buf.position += src_values.len();
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn int_buffer_allocate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    let Ok(cap) = usize::try_from(*cap) else {
        return Ok(Some(throw_iae(call)));
    };
    let mut buf = NioBuffer::allocate(NioBufferKind::Int, cap, false);
    buf.little_endian = NATIVE_LITTLE_ENDIAN;
    let obj = alloc_buffer(call, "Ljava/nio/IntBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn int_buffer_wrap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    int_buffer_wrap_slice(call, array, 0, len)
}

fn int_buffer_wrap_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    int_buffer_wrap_slice(call, array, off, count)
}

fn int_buffer_wrap_slice(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut bytes = Vec::with_capacity(len * 4);
    for idx in 0..len {
        let val = match call.vm().array_get(array, idx) {
            Some(DexValue::Int(v)) => v as u32,
            _ => 0,
        };
        let encoded = if NATIVE_LITTLE_ENDIAN {
            val.to_le_bytes()
        } else {
            val.to_be_bytes()
        };
        bytes.extend_from_slice(&encoded);
    }
    let mut buf = NioBuffer::from_bytes(bytes, NioBufferKind::Int, NATIVE_LITTLE_ENDIAN);
    buf.position = offset;
    buf.limit = offset + length;
    let obj = alloc_buffer(call, "Ljava/nio/IntBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn int_buffer_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u32_at(buf.position * 4).unwrap_or(0) as i32;
    buf.position += 1;
    Ok(Some(DexExecutionResult::Int(v)))
}

fn int_buffer_get_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u32_at(idx * 4).unwrap_or(0) as i32;
    Ok(Some(DexExecutionResult::Int(v)))
}

fn int_buffer_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(buf.position * 4, *value as u32);
    buf.position += 1;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn int_buffer_put_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u32_at(idx * 4, *value as u32);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn int_buffer_put_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    int_buffer_put_from_array(call, receiver, src, 0, len)
}

fn int_buffer_put_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    int_buffer_put_from_array(call, receiver, src, off, count)
}

fn int_buffer_put_from_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    src: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(src_len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > src_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut values = Vec::with_capacity(length);
    for idx in offset..offset + length {
        let v = match call.vm().array_get(src, idx) {
            Some(DexValue::Int(n)) => n as u32,
            _ => 0,
        };
        values.push(v);
    }
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if length > buf.remaining() {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    for (i, val) in values.into_iter().enumerate() {
        buf.write_u32_at((buf.position + i) * 4, val);
    }
    buf.position += length;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn short_buffer_allocate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    let Ok(cap) = usize::try_from(*cap) else {
        return Ok(Some(throw_iae(call)));
    };
    let mut buf = NioBuffer::allocate(NioBufferKind::Short, cap, false);
    buf.little_endian = NATIVE_LITTLE_ENDIAN;
    let obj = alloc_buffer(call, "Ljava/nio/ShortBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn short_buffer_wrap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    short_buffer_wrap_slice(call, array, 0, len)
}

fn short_buffer_wrap_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    short_buffer_wrap_slice(call, array, off, count)
}

fn short_buffer_wrap_slice(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut bytes = Vec::with_capacity(len * 2);
    for idx in 0..len {
        let val = match call.vm().array_get(array, idx) {
            Some(DexValue::Int(v)) => v as u16,
            _ => 0,
        };
        let encoded = if NATIVE_LITTLE_ENDIAN {
            val.to_le_bytes()
        } else {
            val.to_be_bytes()
        };
        bytes.extend_from_slice(&encoded);
    }
    let mut buf = NioBuffer::from_bytes(bytes, NioBufferKind::Short, NATIVE_LITTLE_ENDIAN);
    buf.position = offset;
    buf.limit = offset + length;
    let obj = alloc_buffer(call, "Ljava/nio/ShortBuffer;", buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn short_buffer_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u16_at(buf.position * 2).unwrap_or(0) as i16;
    buf.position += 1;
    Ok(Some(DexExecutionResult::Int(i32::from(v))))
}

fn short_buffer_get_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    let v = buf.read_u16_at(idx * 2).unwrap_or(0) as i16;
    Ok(Some(DexExecutionResult::Int(i32::from(v))))
}

fn short_buffer_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u16_at(buf.position * 2, *value as u16);
    buf.position += 1;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn short_buffer_put_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(value)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Ok(idx) = usize::try_from(*index) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    if idx >= buf.limit {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    buf.write_u16_at(idx * 2, *value as u16);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn short_buffer_put_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    short_buffer_put_from_array(call, receiver, src, 0, len)
}

fn short_buffer_put_array_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    short_buffer_put_from_array(call, receiver, src, off, count)
}

fn short_buffer_put_from_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    src: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let Some(src_len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > src_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let mut values = Vec::with_capacity(length);
    for idx in offset..offset + length {
        let v = match call.vm().array_get(src, idx) {
            Some(DexValue::Int(n)) => n as u16,
            _ => 0,
        };
        values.push(v);
    }
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if length > buf.remaining() {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    }
    for (i, val) in values.into_iter().enumerate() {
        buf.write_u16_at((buf.position + i) * 2, val);
    }
    buf.position += length;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

pub(super) fn remaining_byte_room(call: &FrameworkCall<'_>, key: &str) -> Option<usize> {
    let nio = call.nio();
    let buffer = nio.buffers.get(key)?;
    (buffer.kind == NioBufferKind::Byte).then(|| buffer.remaining())
}

// cite: libcore ByteBuffer.java#put
pub(super) fn append_bytes(call: &FrameworkCall<'_>, key: &str, bytes: &[u8]) -> bool {
    {
        let mut nio = call.nio_mut();
        let Some(buffer) = nio.buffers.get_mut(key) else {
            return false;
        };
        if buffer.kind != NioBufferKind::Byte || bytes.len() > buffer.remaining() {
            return false;
        }
        let start = buffer.byte_offset + buffer.position;
        let mut storage = buffer.storage.borrow_mut();
        let Some(target) = storage.get_mut(start..start + bytes.len()) else {
            return false;
        };
        target.copy_from_slice(bytes);
        drop(storage);
        buffer.position += bytes.len();
    }
    sync_backing_out(call, key);
    true
}
