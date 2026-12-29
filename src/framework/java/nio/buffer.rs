use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{NioArrayBacking, NioBuffer, NioBufferKind};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const NATIVE_LITTLE_ENDIAN: bool = cfg!(target_endian = "little");

macro_rules! typed_buffer_class {
    ($class:literal, $element:literal, $allocate:ident, $wrap:ident, $wrap_range:ident) => {
        FrameworkClassSpec {
            descriptor: $class,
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
                    proto: concat!("(I)", $class),
                    handler: $allocate,
                },
                MethodSpec {
                    name: "wrap",
                    proto: concat!("([", $element, ")", $class),
                    handler: $wrap,
                },
                MethodSpec {
                    name: "wrap",
                    proto: concat!("([", $element, "II)", $class),
                    handler: $wrap_range,
                },
                MethodSpec {
                    name: "order",
                    proto: "()Ljava/nio/ByteOrder;",
                    handler: buffer_get_order,
                },
                MethodSpec {
                    name: "position",
                    proto: concat!("(I)", $class),
                    handler: buffer_set_position,
                },
                MethodSpec {
                    name: "limit",
                    proto: concat!("(I)", $class),
                    handler: buffer_set_limit,
                },
                MethodSpec {
                    name: "clear",
                    proto: concat!("()", $class),
                    handler: buffer_clear,
                },
                MethodSpec {
                    name: "flip",
                    proto: concat!("()", $class),
                    handler: buffer_flip,
                },
                MethodSpec {
                    name: "rewind",
                    proto: concat!("()", $class),
                    handler: buffer_rewind,
                },
                MethodSpec {
                    name: "get",
                    proto: concat!("()", $element),
                    handler: typed_get_synced,
                },
                MethodSpec {
                    name: "get",
                    proto: concat!("(I)", $element),
                    handler: typed_get_at_synced,
                },
                MethodSpec {
                    name: "get",
                    proto: concat!("([", $element, ")", $class),
                    handler: typed_get_array_synced,
                },
                MethodSpec {
                    name: "get",
                    proto: concat!("([", $element, "II)", $class),
                    handler: typed_get_array_range_synced,
                },
                MethodSpec {
                    name: "put",
                    proto: concat!("(", $element, ")", $class),
                    handler: typed_put_synced,
                },
                MethodSpec {
                    name: "put",
                    proto: concat!("(I", $element, ")", $class),
                    handler: typed_put_at_synced,
                },
                MethodSpec {
                    name: "put",
                    proto: concat!("([", $element, ")", $class),
                    handler: typed_put_array_synced,
                },
                MethodSpec {
                    name: "put",
                    proto: concat!("([", $element, "II)", $class),
                    handler: typed_put_array_range_synced,
                },
                MethodSpec {
                    name: "put",
                    proto: concat!("(", $class, ")", $class),
                    handler: typed_put_buffer_synced,
                },
                MethodSpec {
                    name: "slice",
                    proto: concat!("()", $class),
                    handler: typed_slice,
                },
                MethodSpec {
                    name: "slice",
                    proto: concat!("(II)", $class),
                    handler: typed_slice_at,
                },
                MethodSpec {
                    name: "mismatch",
                    proto: concat!("(", $class, ")I"),
                    handler: typed_mismatch_synced,
                },
                MethodSpec {
                    name: "hasArray",
                    proto: "()Z",
                    handler: typed_has_array,
                },
                MethodSpec {
                    name: "array",
                    proto: concat!("()[", $element),
                    handler: typed_array,
                },
                MethodSpec {
                    name: "arrayOffset",
                    proto: "()I",
                    handler: typed_array_offset,
                },
                MethodSpec {
                    name: "duplicate",
                    proto: concat!("()", $class),
                    handler: typed_duplicate,
                },
                MethodSpec {
                    name: "asReadOnlyBuffer",
                    proto: concat!("()", $class),
                    handler: typed_as_read_only,
                },
                MethodSpec {
                    name: "compact",
                    proto: concat!("()", $class),
                    handler: typed_compact_synced,
                },
                MethodSpec {
                    name: "equals",
                    proto: "(Ljava/lang/Object;)Z",
                    handler: typed_equals_synced,
                },
                MethodSpec {
                    name: "hashCode",
                    proto: "()I",
                    handler: typed_hash_code_synced,
                },
                MethodSpec {
                    name: "compareTo",
                    proto: concat!("(", $class, ")I"),
                    handler: typed_compare_to_synced,
                },
                MethodSpec {
                    name: "compareTo",
                    proto: "(Ljava/lang/Object;)I",
                    handler: typed_compare_to_synced,
                },
                MethodSpec {
                    name: "toString",
                    proto: "()Ljava/lang/String;",
                    handler: typed_to_string,
                },
            ],
        }
    };
}

// cite: libcore Buffer.java#Buffer, capacity, position, limit, mark, reset, clear, flip, rewind, remaining, hasRemaining, isDirect, isReadOnly
// cite: libcore ByteOrder.java#ByteOrder, BIG_ENDIAN, LITTLE_ENDIAN, nativeOrder
// cite: libcore ByteBuffer.java#ByteBuffer, allocate, allocateDirect, wrap, order, get, put, getShort, putShort, getInt, putInt, getFloat, putFloat, asFloatBuffer, asIntBuffer, asShortBuffer, asLongBuffer, asDoubleBuffer, duplicate, slice
// cite: libcore FloatBuffer.java#FloatBuffer, allocate, wrap, get, put, order, slice, duplicate, asReadOnlyBuffer, compact, equals, hashCode, compareTo, toString
// cite: libcore IntBuffer.java#IntBuffer, allocate, wrap, get, put, order, slice, duplicate, asReadOnlyBuffer, compact, equals, hashCode, compareTo, toString
// cite: libcore ShortBuffer.java#ShortBuffer, allocate, wrap, get, put, order, slice, duplicate, asReadOnlyBuffer, compact, equals, hashCode, compareTo, toString
// cite: libcore LongBuffer.java#LongBuffer, allocate, wrap, get, put, order, slice, duplicate, asReadOnlyBuffer, compact, equals, hashCode, compareTo, toString
// cite: libcore DoubleBuffer.java#DoubleBuffer, allocate, wrap, get, put, order, slice, duplicate, asReadOnlyBuffer, compact, equals, hashCode, compareTo, toString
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
                handler: buffer_is_read_only,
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
                name: "asLongBuffer",
                proto: "()Ljava/nio/LongBuffer;",
                handler: byte_buffer_as_long_buffer,
            },
            MethodSpec {
                name: "asDoubleBuffer",
                proto: "()Ljava/nio/DoubleBuffer;",
                handler: byte_buffer_as_double_buffer,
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
    typed_buffer_class!(
        "Ljava/nio/FloatBuffer;",
        "F",
        float_buffer_allocate,
        float_buffer_wrap,
        float_buffer_wrap_range
    ),
    typed_buffer_class!(
        "Ljava/nio/IntBuffer;",
        "I",
        int_buffer_allocate,
        int_buffer_wrap,
        int_buffer_wrap_range
    ),
    typed_buffer_class!(
        "Ljava/nio/ShortBuffer;",
        "S",
        short_buffer_allocate,
        short_buffer_wrap,
        short_buffer_wrap_range
    ),
    typed_buffer_class!(
        "Ljava/nio/LongBuffer;",
        "J",
        long_buffer_allocate,
        long_buffer_wrap,
        long_buffer_wrap_range
    ),
    typed_buffer_class!(
        "Ljava/nio/DoubleBuffer;",
        "D",
        double_buffer_allocate,
        double_buffer_wrap,
        double_buffer_wrap_range
    ),
    FrameworkClassSpec {
        descriptor: "Ljava/nio/InvalidMarkException;",
        superclass: Some("Ljava/lang/IllegalStateException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/ReadOnlyBufferException;",
        superclass: Some("Ljava/lang/UnsupportedOperationException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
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

struct ArrayBacking {
    array: DexValue,
    offset: usize,
    storage: Rc<RefCell<Vec<u8>>>,
    element: NioBufferKind,
    little_endian: bool,
}

fn array_backing_of(call: &FrameworkCall<'_>, key: &str) -> Option<ArrayBacking> {
    let nio = call.nio();
    let buf = nio.buffers.get(key)?;
    let element = if buf.view {
        NioBufferKind::Byte
    } else {
        buf.kind
    };
    if element == NioBufferKind::Char {
        return None;
    }
    let backing = buf.array_backing.as_ref()?;
    Some(ArrayBacking {
        array: backing.array.clone(),
        offset: backing.offset,
        storage: Rc::clone(&buf.storage),
        element,
        little_endian: buf.little_endian,
    })
}

fn encode_bits(bits: u64, size: usize, little_endian: bool) -> Vec<u8> {
    if little_endian {
        bits.to_le_bytes()[..size].to_vec()
    } else {
        bits.to_be_bytes()[8 - size..].to_vec()
    }
}

fn decode_bits(chunk: &[u8], little_endian: bool) -> u64 {
    let fold = |acc: u64, byte: &u8| (acc << 8) | u64::from(*byte);
    if little_endian {
        chunk.iter().rev().fold(0, fold)
    } else {
        chunk.iter().fold(0, fold)
    }
}

fn sync_range_in(call: &FrameworkCall<'_>, key: &str, bytes: Range<usize>) {
    let Some(backing) = array_backing_of(call, key) else {
        return;
    };
    let size = backing.element.element_size();
    let mut storage = backing.storage.borrow_mut();
    let first = bytes.start / size;
    let last = bytes.end.div_ceil(size).min(storage.len() / size);
    for index in first..last {
        let bits = call
            .vm()
            .array_get(&backing.array, backing.offset + index)
            .and_then(|value| element_bits(backing.element, &value))
            .unwrap_or(0);
        storage[index * size..(index + 1) * size].copy_from_slice(&encode_bits(
            bits,
            size,
            backing.little_endian,
        ));
    }
}

fn sync_range_out(call: &FrameworkCall<'_>, key: &str, bytes: Range<usize>) {
    let Some(backing) = array_backing_of(call, key) else {
        return;
    };
    let size = backing.element.element_size();
    let storage = backing.storage.borrow();
    let first = bytes.start / size;
    let last = bytes.end.div_ceil(size).min(storage.len() / size);
    for index in first..last {
        let bits = decode_bits(
            &storage[index * size..(index + 1) * size],
            backing.little_endian,
        );
        call.vm().array_set(
            &backing.array,
            backing.offset + index,
            element_value(backing.element, bits),
        );
    }
}

// cite: libcore ByteBuffer.java#wrap, array, arrayOffset
// cite: libcore LongBuffer.java#wrap, array, arrayOffset
pub(crate) fn sync_backing_in(call: &FrameworkCall<'_>, key: &str) {
    sync_range_in(call, key, 0..usize::MAX);
}

// cite: libcore ByteBuffer.java#wrap, array, arrayOffset
pub(crate) fn sync_backing_out(call: &FrameworkCall<'_>, key: &str) {
    sync_range_out(call, key, 0..usize::MAX);
}

fn sync_remaining_in(call: &FrameworkCall<'_>, key: &str) {
    let range = {
        let nio = call.nio();
        let Some(buf) = nio.buffers.get(key) else {
            return;
        };
        remaining_span(call, buf)
    };
    sync_range_in(call, key, range);
}

type BufferHandler = fn(&mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>>;
type Span = fn(&FrameworkCall<'_>, &NioBuffer) -> Range<usize>;

fn element_span(buf: &NioBuffer, index: usize, width: usize) -> Range<usize> {
    let start = index.saturating_mul(buf.kind.element_size());
    start..start.saturating_add(width)
}

fn next_element(_call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    element_span(buf, buf.position, buf.kind.element_size())
}

fn element_at(call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    match call.arg(1) {
        Some(DexValue::Int(index)) if *index >= 0 => {
            element_span(buf, *index as usize, buf.kind.element_size())
        }
        _ => 0..0,
    }
}

fn next_wide<const WIDTH: usize>(_call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    element_span(buf, buf.position, WIDTH)
}

fn wide_at<const WIDTH: usize>(call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    match call.arg(1) {
        Some(DexValue::Int(index)) if *index >= 0 => element_span(buf, *index as usize, WIDTH),
        _ => 0..0,
    }
}

fn bulk_span(buf: &NioBuffer, count: usize) -> Range<usize> {
    element_span(
        buf,
        buf.position,
        count.saturating_mul(buf.kind.element_size()),
    )
}

fn bulk_array(call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    let count = call.arg(1).and_then(|array| call.vm().array_len(array));
    bulk_span(buf, count.unwrap_or(0))
}

fn bulk_range(call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    match call.arg(3) {
        Some(DexValue::Int(length)) if *length >= 0 => bulk_span(buf, *length as usize),
        _ => 0..0,
    }
}

fn remaining_span(_call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    element_span(buf, buf.position, buf.remaining() * buf.kind.element_size())
}

fn up_to_limit(_call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    0..buf.limit.saturating_mul(buf.kind.element_size())
}

fn source_remaining(call: &FrameworkCall<'_>, buf: &NioBuffer) -> Range<usize> {
    let count = call.arg(1).map_or(0, |source| {
        call.nio()
            .buffers
            .get(&call.value_identity_key(source))
            .map_or(0, NioBuffer::remaining)
    });
    bulk_span(buf, count)
}

fn receiver_span(call: &FrameworkCall<'_>, span: Span) -> Option<(String, Range<usize>)> {
    let key = receiver_key(call)?;
    let range = {
        let nio = call.nio();
        let buf = nio.buffers.get(&key)?;
        let relative = span(call, buf);
        buf.byte_offset.saturating_add(relative.start)..buf.byte_offset.saturating_add(relative.end)
    };
    Some((key, range))
}

fn receiver_key(call: &FrameworkCall<'_>) -> Option<String> {
    call.arg(0)
        .map(|receiver| call.value_identity_key(receiver))
}

fn with_backing_read(
    call: &mut FrameworkCall<'_>,
    span: Span,
    handler: BufferHandler,
) -> Result<Option<DexExecutionResult>> {
    if let Some((key, range)) = receiver_span(call, span) {
        sync_range_in(call, &key, range);
    }
    handler(call)
}

fn with_backing_write(
    call: &mut FrameworkCall<'_>,
    span: Span,
    handler: BufferHandler,
) -> Result<Option<DexExecutionResult>> {
    let touched = receiver_span(call, span);
    if let Some((key, range)) = &touched {
        sync_range_in(call, key, range.clone());
    }
    let result = handler(call);
    if let Some((key, range)) = touched {
        sync_range_out(call, &key, range);
    }
    result
}

macro_rules! backing_read {
    ($name:ident, $inner:ident, $span:expr) => {
        fn $name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            with_backing_read(call, $span, $inner)
        }
    };
}

macro_rules! backing_write {
    ($name:ident, $inner:ident, $span:expr) => {
        fn $name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            with_backing_write(call, $span, $inner)
        }
    };
}

backing_read!(byte_buffer_get_synced, byte_buffer_get, next_element);
backing_read!(byte_buffer_get_at_synced, byte_buffer_get_at, element_at);
backing_read!(
    byte_buffer_get_array_synced,
    byte_buffer_get_array,
    bulk_array
);
backing_read!(
    byte_buffer_get_array_range_synced,
    byte_buffer_get_array_range,
    bulk_range
);
backing_read!(
    byte_buffer_get_short_synced,
    byte_buffer_get_short,
    next_wide::<2>
);
backing_read!(
    byte_buffer_get_short_at_synced,
    byte_buffer_get_short_at,
    wide_at::<2>
);
backing_read!(
    byte_buffer_get_int_synced,
    byte_buffer_get_int,
    next_wide::<4>
);
backing_read!(
    byte_buffer_get_int_at_synced,
    byte_buffer_get_int_at,
    wide_at::<4>
);
backing_read!(
    byte_buffer_get_long_synced,
    byte_buffer_get_long,
    next_wide::<8>
);
backing_read!(
    byte_buffer_get_long_at_synced,
    byte_buffer_get_long_at,
    wide_at::<8>
);
backing_write!(
    byte_buffer_put_long_synced,
    byte_buffer_put_long,
    next_wide::<8>
);
backing_write!(
    byte_buffer_put_long_at_synced,
    byte_buffer_put_long_at,
    wide_at::<8>
);
backing_read!(
    byte_buffer_get_float_synced,
    byte_buffer_get_float,
    next_wide::<4>
);
backing_read!(
    byte_buffer_get_float_at_synced,
    byte_buffer_get_float_at,
    wide_at::<4>
);
backing_write!(byte_buffer_put_synced, byte_buffer_put, next_element);
backing_write!(byte_buffer_put_at_synced, byte_buffer_put_at, element_at);
backing_write!(
    byte_buffer_put_array_synced,
    byte_buffer_put_array,
    bulk_array
);
backing_write!(
    byte_buffer_put_array_range_synced,
    byte_buffer_put_array_range,
    bulk_range
);
backing_write!(
    byte_buffer_put_buffer_synced,
    byte_buffer_put_buffer,
    source_remaining
);
backing_write!(
    byte_buffer_put_short_synced,
    byte_buffer_put_short,
    next_wide::<2>
);
backing_write!(
    byte_buffer_put_short_at_synced,
    byte_buffer_put_short_at,
    wide_at::<2>
);
backing_write!(
    byte_buffer_put_int_synced,
    byte_buffer_put_int,
    next_wide::<4>
);
backing_write!(
    byte_buffer_put_int_at_synced,
    byte_buffer_put_int_at,
    wide_at::<4>
);
backing_write!(
    byte_buffer_put_float_synced,
    byte_buffer_put_float,
    next_wide::<4>
);
backing_write!(
    byte_buffer_put_float_at_synced,
    byte_buffer_put_float_at,
    wide_at::<4>
);
backing_write!(byte_buffer_compact_synced, byte_buffer_compact, up_to_limit);
backing_read!(typed_get_synced, typed_get, next_element);
backing_read!(typed_get_at_synced, typed_get_at, element_at);
backing_read!(typed_get_array_synced, typed_get_array, bulk_array);
backing_read!(
    typed_get_array_range_synced,
    typed_get_array_range,
    bulk_range
);
backing_read!(typed_equals_synced, typed_equals, remaining_span);
backing_read!(typed_hash_code_synced, typed_hash_code, remaining_span);
backing_read!(typed_compare_to_synced, typed_compare_to, remaining_span);
backing_read!(typed_mismatch_synced, typed_mismatch, remaining_span);
backing_write!(typed_put_synced, typed_put, next_element);
backing_write!(typed_put_at_synced, typed_put_at, element_at);
backing_write!(typed_put_array_synced, typed_put_array, bulk_array);
backing_write!(
    typed_put_array_range_synced,
    typed_put_array_range,
    bulk_range
);
backing_write!(typed_put_buffer_synced, typed_put_buffer, source_remaining);
backing_write!(typed_compact_synced, typed_compact, up_to_limit);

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
    let Some(mark) = buf.mark else {
        drop(nio);
        return Ok(Some(throw_invalid_mark(call)));
    };
    buf.position = mark;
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
    sync_remaining_in(call, &src_key);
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

fn kind_name(kind: NioBufferKind) -> &'static str {
    match kind {
        NioBufferKind::Byte => "Byte",
        NioBufferKind::Char => "Char",
        NioBufferKind::Double => "Double",
        NioBufferKind::Float => "Float",
        NioBufferKind::Int => "Int",
        NioBufferKind::Long => "Long",
        NioBufferKind::Short => "Short",
    }
}

fn array_descriptor(kind: NioBufferKind) -> &'static str {
    match kind {
        NioBufferKind::Byte => "[B",
        NioBufferKind::Char => "[C",
        NioBufferKind::Double => "[D",
        NioBufferKind::Float => "[F",
        NioBufferKind::Int => "[I",
        NioBufferKind::Long => "[J",
        NioBufferKind::Short => "[S",
    }
}

fn class_descriptor(kind: NioBufferKind) -> String {
    format!("Ljava/nio/{}Buffer;", kind_name(kind))
}

// cite: libcore ByteBuffer.java#asLongBuffer, asDoubleBuffer
fn create_typed_view(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    kind: NioBufferKind,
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
            read_only: parent.read_only,
            view: true,
            kind,
            array_backing: parent.array_backing.clone(),
        }
    };
    Some(alloc_buffer(call, &class_descriptor(kind), view))
}

macro_rules! byte_buffer_view {
    ($name:ident, $kind:expr) => {
        fn $name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            let Some([receiver]) = call.args() else {
                return Ok(None);
            };
            Ok(create_typed_view(call, receiver, $kind).map(DexExecutionResult::Value))
        }
    };
}

byte_buffer_view!(byte_buffer_as_float_buffer, NioBufferKind::Float);
byte_buffer_view!(byte_buffer_as_int_buffer, NioBufferKind::Int);
byte_buffer_view!(byte_buffer_as_short_buffer, NioBufferKind::Short);
byte_buffer_view!(byte_buffer_as_long_buffer, NioBufferKind::Long);
byte_buffer_view!(byte_buffer_as_double_buffer, NioBufferKind::Double);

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
            read_only: false,
            view: false,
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
    if let Some(backing) = array_backing_of(call, &key) {
        return Ok(Some(DexExecutionResult::Value(backing.array)));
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

fn element_bits(kind: NioBufferKind, value: &DexValue) -> Option<u64> {
    match (kind, value) {
        (NioBufferKind::Byte, DexValue::Int(v)) => Some(u64::from(*v as u8)),
        (NioBufferKind::Short | NioBufferKind::Int, DexValue::Int(v)) => Some(u64::from(*v as u32)),
        (NioBufferKind::Float, v) => read_f32_arg(v).map(|f| u64::from(f.to_bits())),
        (NioBufferKind::Long | NioBufferKind::Double, DexValue::Long(v)) => Some(*v as u64),
        _ => None,
    }
}

fn element_value(kind: NioBufferKind, bits: u64) -> DexValue {
    match kind {
        NioBufferKind::Byte => DexValue::Int(i32::from(bits as u8 as i8)),
        NioBufferKind::Short => DexValue::Int(i32::from(bits as u16 as i16)),
        NioBufferKind::Float => DexValue::Float(f32::from_bits(bits as u32)),
        NioBufferKind::Long | NioBufferKind::Double => DexValue::Long(bits as i64),
        NioBufferKind::Int | NioBufferKind::Char => DexValue::Int(bits as u32 as i32),
    }
}

fn element_result(value: DexValue) -> DexExecutionResult {
    match value {
        DexValue::Int(v) => DexExecutionResult::Int(v),
        other => DexExecutionResult::Value(other),
    }
}

fn element_real(kind: NioBufferKind, bits: u64) -> Option<f64> {
    match kind {
        NioBufferKind::Float => Some(f64::from(f32::from_bits(bits as u32))),
        NioBufferKind::Double => Some(f64::from_bits(bits)),
        _ => None,
    }
}

fn element_integer(kind: NioBufferKind, bits: u64) -> i64 {
    match kind {
        NioBufferKind::Short => i64::from(bits as u16 as i16),
        NioBufferKind::Int => i64::from(bits as u32 as i32),
        _ => bits as i64,
    }
}

// cite: libcore FloatBuffer.java#compare, equals
fn element_order(kind: NioBufferKind, x: u64, y: u64) -> i32 {
    let (Some(a), Some(b)) = (element_real(kind, x), element_real(kind, y)) else {
        return element_integer(kind, x).cmp(&element_integer(kind, y)) as i32;
    };
    if a < b {
        -1
    } else if a > b {
        1
    } else if a == b {
        0
    } else if a.is_nan() {
        i32::from(!b.is_nan())
    } else {
        -1
    }
}

// cite: libcore LongBuffer.java#hashCode
fn element_hash(kind: NioBufferKind, bits: u64) -> i32 {
    match element_real(kind, bits) {
        Some(real) => real as i32,
        None => element_integer(kind, bits) as i32,
    }
}

// cite: libcore Buffer.java#reset
fn throw_invalid_mark(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/nio/InvalidMarkException;"))
}

// cite: libcore ReadOnlyBufferException.java#ReadOnlyBufferException
fn throw_read_only(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/nio/ReadOnlyBufferException;"))
}

// cite: libcore LongBuffer.java#allocate
fn typed_allocate(
    call: &FrameworkCall<'_>,
    kind: NioBufferKind,
) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(requested)]) = call.args() else {
        return Ok(None);
    };
    let Ok(capacity) = usize::try_from(*requested) else {
        return Ok(Some(throw_iae(call)));
    };
    let Some(array) = call
        .vm()
        .allocate_array(array_descriptor(kind).to_owned(), *requested)
    else {
        return Ok(Some(throw_iae(call)));
    };
    let mut buf = NioBuffer::allocate(kind, capacity, false);
    buf.little_endian = NATIVE_LITTLE_ENDIAN;
    buf.array_backing = Some(NioArrayBacking { array, offset: 0 });
    let obj = alloc_buffer(call, &class_descriptor(kind), buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn typed_wrap(call: &FrameworkCall<'_>, kind: NioBufferKind) -> Result<Option<DexExecutionResult>> {
    let Some([array]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(array) else {
        return Ok(None);
    };
    typed_wrap_slice(call, kind, array, 0, len)
}

fn typed_wrap_range(
    call: &FrameworkCall<'_>,
    kind: NioBufferKind,
) -> Result<Option<DexExecutionResult>> {
    let Some([array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    typed_wrap_slice(call, kind, array, off, count)
}

// cite: libcore LongBuffer.java#wrap
fn typed_wrap_slice(
    call: &FrameworkCall<'_>,
    kind: NioBufferKind,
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
    let mut buf = NioBuffer::allocate(kind, len, false);
    buf.little_endian = NATIVE_LITTLE_ENDIAN;
    for index in 0..len {
        let bits = call
            .vm()
            .array_get(array, index)
            .and_then(|value| element_bits(kind, &value))
            .unwrap_or(0);
        buf.write_element(index, bits);
    }
    buf.array_backing = Some(NioArrayBacking {
        array: array.clone(),
        offset: 0,
    });
    buf.position = offset;
    buf.limit = offset + length;
    let obj = alloc_buffer(call, &class_descriptor(kind), buf);
    Ok(Some(DexExecutionResult::Value(obj)))
}

macro_rules! typed_constructors {
    ($kind:expr, $allocate:ident, $wrap:ident, $wrap_range:ident) => {
        fn $allocate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            typed_allocate(call, $kind)
        }

        fn $wrap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            typed_wrap(call, $kind)
        }

        fn $wrap_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            typed_wrap_range(call, $kind)
        }
    };
}

typed_constructors!(
    NioBufferKind::Float,
    float_buffer_allocate,
    float_buffer_wrap,
    float_buffer_wrap_range
);
typed_constructors!(
    NioBufferKind::Int,
    int_buffer_allocate,
    int_buffer_wrap,
    int_buffer_wrap_range
);
typed_constructors!(
    NioBufferKind::Short,
    short_buffer_allocate,
    short_buffer_wrap,
    short_buffer_wrap_range
);
typed_constructors!(
    NioBufferKind::Long,
    long_buffer_allocate,
    long_buffer_wrap,
    long_buffer_wrap_range
);
typed_constructors!(
    NioBufferKind::Double,
    double_buffer_allocate,
    double_buffer_wrap,
    double_buffer_wrap_range
);

// cite: libcore LongBuffer.java#get
// cite: libcore Buffer.java#nextGetIndex
fn typed_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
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
        return Ok(Some(throw_buffer_underflow(call)));
    }
    let Some(bits) = buf.read_element(buf.position) else {
        return Ok(None);
    };
    buf.position += 1;
    Ok(Some(element_result(element_value(buf.kind, bits))))
}

// cite: libcore LongBuffer.java#get
// cite: libcore Buffer.java#checkIndex
fn typed_get_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Some(idx) = usize::try_from(*index).ok().filter(|idx| *idx < buf.limit) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    let Some(bits) = buf.read_element(idx) else {
        return Ok(None);
    };
    Ok(Some(element_result(element_value(buf.kind, bits))))
}

fn typed_get_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dst]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(dst) else {
        return Ok(None);
    };
    typed_get_into_array(call, receiver, dst, 0, len)
}

fn typed_get_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, dst, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    typed_get_into_array(call, receiver, dst, off, count)
}

// cite: libcore LongBuffer.java#get
// cite: libcore Buffer.java#checkBounds
fn typed_get_into_array(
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
    let (kind, values) = {
        let mut nio = call.nio_mut();
        let Some(buf) = nio.buffers.get_mut(&key) else {
            return Ok(None);
        };
        if length > buf.remaining() {
            drop(nio);
            return Ok(Some(throw_buffer_underflow(call)));
        }
        let values: Vec<u64> = (0..length)
            .map(|i| buf.read_element(buf.position + i).unwrap_or(0))
            .collect();
        buf.position += length;
        (buf.kind, values)
    };
    for (idx, bits) in values.into_iter().enumerate() {
        call.vm()
            .array_set(dst, offset + idx, element_value(kind, bits));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore LongBuffer.java#put
// cite: libcore Buffer.java#nextPutIndex
fn typed_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, value, ..]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    let Some(bits) = element_bits(buf.kind, value) else {
        return Ok(None);
    };
    if buf.read_only {
        drop(nio);
        return Ok(Some(throw_read_only(call)));
    }
    if buf.position >= buf.limit {
        drop(nio);
        return Ok(Some(throw_buffer_overflow(call)));
    }
    buf.write_element(buf.position, bits);
    buf.position += 1;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore LongBuffer.java#put
// cite: libcore Buffer.java#checkIndex
fn typed_put_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), value, ..]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Some(bits) = element_bits(buf.kind, value) else {
        return Ok(None);
    };
    if buf.read_only {
        drop(nio);
        return Ok(Some(throw_read_only(call)));
    }
    let Some(idx) = usize::try_from(*index).ok().filter(|idx| *idx < buf.limit) else {
        drop(nio);
        return Ok(Some(throw_ioobe(call)));
    };
    buf.write_element(idx, bits);
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

fn typed_put_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    let Some(len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    typed_put_from_array(call, receiver, src, 0, len)
}

fn typed_put_array_range(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(off), Ok(count)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    typed_put_from_array(call, receiver, src, off, count)
}

// cite: libcore HeapLongBuffer.java#put
// cite: libcore Buffer.java#checkBounds
fn typed_put_from_array(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    src: &DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    let Some((kind, read_only)) = call
        .nio()
        .buffers
        .get(&key)
        .map(|buf| (buf.kind, buf.read_only))
    else {
        return Ok(None);
    };
    if read_only {
        return Ok(Some(throw_read_only(call)));
    }
    let Some(src_len) = call.vm().array_len(src) else {
        return Ok(None);
    };
    if offset.saturating_add(length) > src_len {
        return Ok(Some(throw_ioobe(call)));
    }
    let values: Vec<u64> = (offset..offset + length)
        .map(|idx| {
            call.vm()
                .array_get(src, idx)
                .and_then(|value| element_bits(kind, &value))
                .unwrap_or(0)
        })
        .collect();
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if length > buf.remaining() {
        drop(nio);
        return Ok(Some(throw_buffer_overflow(call)));
    }
    for (i, bits) in values.into_iter().enumerate() {
        buf.write_element(buf.position + i, bits);
    }
    buf.position += length;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore HeapLongBuffer.java#put
fn typed_put_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, src]) = call.args() else {
        return Ok(None);
    };
    if matches!(src, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let dst_key = call.value_identity_key(receiver);
    let src_key = call.value_identity_key(src);
    if dst_key == src_key {
        return Ok(Some(throw_iae(call)));
    }
    sync_remaining_in(call, &src_key);
    let mut nio = call.nio_mut();
    let values: Vec<u64> = {
        let Some(src_buf) = nio.buffers.get(&src_key) else {
            return Ok(None);
        };
        (src_buf.position..src_buf.limit)
            .map(|i| src_buf.read_element(i).unwrap_or(0))
            .collect()
    };
    let Some(dst_buf) = nio.buffers.get_mut(&dst_key) else {
        return Ok(None);
    };
    if dst_buf.read_only {
        drop(nio);
        return Ok(Some(throw_read_only(call)));
    }
    if values.len() > dst_buf.remaining() {
        drop(nio);
        return Ok(Some(throw_buffer_overflow(call)));
    }
    let count = values.len();
    for (i, bits) in values.into_iter().enumerate() {
        dst_buf.write_element(dst_buf.position + i, bits);
    }
    dst_buf.position += count;
    if let Some(src_buf) = nio.buffers.get_mut(&src_key) {
        src_buf.position += count;
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore HeapLongBuffer.java#slice
// cite: libcore ByteBufferAsLongBuffer.java#slice
// cite: libcore Buffer.java#checkIndex
fn typed_slice(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    typed_slice_range(call, receiver, None)
}

fn typed_slice_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(index), Ok(length)) = (usize::try_from(*index), usize::try_from(*length)) else {
        return Ok(Some(throw_ioobe(call)));
    };
    typed_slice_range(call, receiver, Some((index, length)))
}

fn typed_slice_range(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    range: Option<(usize, usize)>,
) -> Result<Option<DexExecutionResult>> {
    let key = call.value_identity_key(receiver);
    let (kind, slice) = {
        let nio = call.nio();
        let Some(parent) = nio.buffers.get(&key) else {
            return Ok(None);
        };
        let (index, cap) = range.unwrap_or((parent.position, parent.remaining()));
        if index.saturating_add(cap) > parent.limit {
            drop(nio);
            return Ok(Some(throw_ioobe(call)));
        }
        let slice = NioBuffer {
            storage: Rc::clone(&parent.storage),
            byte_offset: parent.byte_offset + index * parent.kind.element_size(),
            capacity: cap,
            position: 0,
            limit: cap,
            mark: None,
            little_endian: parent.little_endian,
            direct: parent.direct,
            read_only: parent.read_only,
            view: parent.view,
            kind: parent.kind,
            array_backing: parent.array_backing.clone(),
        };
        (parent.kind, slice)
    };
    let obj = alloc_buffer(call, &class_descriptor(kind), slice);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn typed_duplicate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    typed_clone(call, false)
}

fn typed_as_read_only(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    typed_clone(call, true)
}

// cite: libcore HeapLongBuffer.java#duplicate, asReadOnlyBuffer
fn typed_clone(call: &FrameworkCall<'_>, read_only: bool) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(mut cloned) = call.nio().buffers.get(&key).cloned() else {
        return Ok(None);
    };
    cloned.read_only |= read_only;
    let obj = alloc_buffer(call, &class_descriptor(cloned.kind), cloned);
    Ok(Some(DexExecutionResult::Value(obj)))
}

// cite: libcore HeapLongBuffer.java#compact
fn typed_compact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    if buf.read_only {
        drop(nio);
        return Ok(Some(throw_read_only(call)));
    }
    let size = buf.kind.element_size();
    let remaining = buf.remaining();
    let start = buf.byte_offset + buf.position * size;
    buf.storage
        .borrow_mut()
        .copy_within(start..start + remaining * size, buf.byte_offset);
    buf.position = remaining;
    buf.limit = buf.capacity;
    buf.mark = None;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: libcore LongBuffer.java#equals
fn typed_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let other_key = call.value_identity_key(other);
    sync_remaining_in(call, &other_key);
    let nio = call.nio();
    let Some(this) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let Some(that) = nio.buffers.get(&other_key) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let equal = key == other_key
        || (this.kind == that.kind
            && this.remaining() == that.remaining()
            && (0..this.remaining()).all(|i| {
                let x = this.read_element(this.position + i).unwrap_or(0);
                let y = that.read_element(that.position + i).unwrap_or(0);
                element_order(this.kind, x, y) == 0
            }));
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

// cite: libcore LongBuffer.java#hashCode
fn typed_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let hash = (buf.position..buf.limit).rev().fold(1i32, |hash, index| {
        let bits = buf.read_element(index).unwrap_or(0);
        hash.wrapping_mul(31)
            .wrapping_add(element_hash(buf.kind, bits))
    });
    Ok(Some(DexExecutionResult::Int(hash)))
}

// cite: libcore LongBuffer.java#compareTo
fn typed_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    if matches!(other, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let key = call.value_identity_key(receiver);
    let other_key = call.value_identity_key(other);
    sync_remaining_in(call, &other_key);
    let nio = call.nio();
    let (Some(this), Some(that)) = (nio.buffers.get(&key), nio.buffers.get(&other_key)) else {
        return Ok(None);
    };
    let shared = this.remaining().min(that.remaining());
    for i in 0..shared {
        let x = this.read_element(this.position + i).unwrap_or(0);
        let y = that.read_element(that.position + i).unwrap_or(0);
        let order = element_order(this.kind, x, y);
        if order != 0 {
            return Ok(Some(DexExecutionResult::Int(order)));
        }
    }
    Ok(Some(DexExecutionResult::Int(
        this.remaining() as i32 - that.remaining() as i32,
    )))
}

// cite: libcore LongBuffer.java#mismatch
// cite: libcore BufferMismatch.java#mismatch
fn typed_mismatch(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    if matches!(other, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let key = call.value_identity_key(receiver);
    let other_key = call.value_identity_key(other);
    sync_remaining_in(call, &other_key);
    let nio = call.nio();
    let (Some(this), Some(that)) = (nio.buffers.get(&key), nio.buffers.get(&other_key)) else {
        return Ok(None);
    };
    let shared = this.remaining().min(that.remaining());
    let first_difference = (0..shared).find(|i| {
        let x = this.read_element(this.position + i).unwrap_or(0);
        let y = that.read_element(that.position + i).unwrap_or(0);
        element_order(this.kind, x, y) != 0
    });
    let index = match first_difference {
        Some(index) => index as i32,
        None if this.remaining() == that.remaining() => -1,
        None => shared as i32,
    };
    Ok(Some(DexExecutionResult::Int(index)))
}

// cite: libcore LongBuffer.java#hasArray, array, arrayOffset
fn typed_array_parts(
    call: &FrameworkCall<'_>,
) -> Option<std::result::Result<(DexValue, i32), DexExecutionResult>> {
    let receiver = call.arg(0)?;
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let buf = nio.buffers.get(&key)?;
    let Some(backing) = buf.array_backing.as_ref().filter(|_| !buf.view) else {
        drop(nio);
        return Some(Err(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/UnsupportedOperationException;"),
        )));
    };
    if buf.read_only {
        drop(nio);
        return Some(Err(throw_read_only(call)));
    }
    let offset = buf.byte_offset / buf.kind.element_size();
    Some(Ok((backing.array.clone(), offset as i32)))
}

fn typed_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(typed_array_parts(call).map(|parts| match parts {
        Ok((array, _)) => DexExecutionResult::Value(array),
        Err(thrown) => thrown,
    }))
}

fn typed_array_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(typed_array_parts(call).map(|parts| match parts {
        Ok((_, offset)) => DexExecutionResult::Int(offset),
        Err(thrown) => thrown,
    }))
}

// cite: libcore LongBuffer.java#hasArray
fn typed_has_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(has_array) = call
        .nio()
        .buffers
        .get(&key)
        .map(|buf| buf.array_backing.is_some() && !buf.view && !buf.read_only)
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(has_array))))
}

// cite: libcore LongBuffer.java#toString
fn typed_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let nio = call.nio();
    let Some(buf) = nio.buffers.get(&key) else {
        return Ok(None);
    };
    let name = kind_name(buf.kind);
    let class = if buf.view {
        format!("ByteBufferAs{name}Buffer")
    } else {
        format!("Heap{name}Buffer")
    };
    let text = format!(
        "java.nio.{class}[pos={} lim={} cap={}]",
        buf.position, buf.limit, buf.capacity
    );
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text.as_str(),
    )))))
}

fn buffer_is_read_only(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let Some(read_only) = call.nio().buffers.get(&key).map(|b| b.read_only) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(read_only))))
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
