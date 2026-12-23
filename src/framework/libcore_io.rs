use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

pub(crate) const ALL_CLASS_GROUPS: &[&[FrameworkClassSpec]] = &[CLASSES];

// cite: libcore Memory.java#Memory, unsafeBulkGet, unsafeBulkPut, peekInt, peekLong, peekShort, pokeInt, pokeLong, pokeShort, memmove, peekByte, peekByteArray, peekCharArray, peekDoubleArray, peekFloatArray, peekIntArray, peekLongArray, peekShortArray, pokeByte, pokeByteArray, pokeCharArray, pokeDoubleArray, pokeFloatArray, pokeIntArray, pokeLongArray, pokeShortArray
const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Llibcore/io/Memory;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "unsafeBulkGet",
            proto: "(Ljava/lang/Object;II[BIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "unsafeBulkPut",
            proto: "([BIILjava/lang/Object;IIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekInt",
            proto: "([BILjava/nio/ByteOrder;)I",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekLong",
            proto: "([BILjava/nio/ByteOrder;)J",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekShort",
            proto: "([BILjava/nio/ByteOrder;)S",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeInt",
            proto: "([BIILjava/nio/ByteOrder;)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeLong",
            proto: "([BIJLjava/nio/ByteOrder;)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeShort",
            proto: "([BISLjava/nio/ByteOrder;)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "memmove",
            proto: "(Ljava/lang/Object;ILjava/lang/Object;IJ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekByte",
            proto: "(J)B",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekInt",
            proto: "(JZ)I",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekLong",
            proto: "(JZ)J",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekShort",
            proto: "(JZ)S",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekByteArray",
            proto: "(J[BII)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekCharArray",
            proto: "(J[CIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekDoubleArray",
            proto: "(J[DIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekFloatArray",
            proto: "(J[FIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekIntArray",
            proto: "(J[IIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekLongArray",
            proto: "(J[JIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "peekShortArray",
            proto: "(J[SIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeByte",
            proto: "(JB)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeInt",
            proto: "(JIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeLong",
            proto: "(JJZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeShort",
            proto: "(JSZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeByteArray",
            proto: "(J[BII)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeCharArray",
            proto: "(J[CIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeDoubleArray",
            proto: "(J[DIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeFloatArray",
            proto: "(J[FIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeIntArray",
            proto: "(J[IIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeLongArray",
            proto: "(J[JIIZ)V",
            handler: native_memory,
        },
        MethodSpec {
            name: "pokeShortArray",
            proto: "(J[SIIZ)V",
            handler: native_memory,
        },
    ],
}];

pub(crate) fn has_complete_method_table(class_descriptor: &str) -> bool {
    class_descriptor == "Llibcore/io/Memory;"
}

fn native_memory(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(None)
}
