use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::impls::filter_output_stream_out_field;
use crate::framework::java::net::socket_io;
use crate::framework::java::text::impls as java_text;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkRegistry, InstanceFieldSpec,
    MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore Closeable.java#Closeable
// cite: libcore Flushable.java#Flushable
// cite: libcore Serializable.java#Serializable
// cite: libcore InputStream.java#InputStream
// cite: libcore ByteArrayInputStream.java#ByteArrayInputStream
// cite: libcore FileDescriptor.java#FileDescriptor
// cite: libcore OutputStream.java#OutputStream
// cite: libcore FilterOutputStream.java#FilterOutputStream
// cite: libcore ByteArrayOutputStream.java#ByteArrayOutputStream
// cite: libcore PrintStream.java#PrintStream
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/io/Closeable;",
        superclass: None,
        interfaces: &["Ljava/lang/AutoCloseable;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Closeable.java#close
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: closeable_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/Flushable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/Serializable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/IOException;",
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileNotFoundException;",
        superclass: Some("Ljava/io/IOException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore UTFDataFormatException.java#UTFDataFormatException
    FrameworkClassSpec {
        descriptor: "Ljava/io/UTFDataFormatException;",
        superclass: Some("Ljava/io/IOException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/InputStream;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore InputStream.java#read, skip, available, mark, reset, markSupported, close
            MethodSpec {
                name: "read",
                proto: "()I",
                handler: input_stream_read_byte,
            },
            MethodSpec {
                name: "read",
                proto: "([B)I",
                handler: input_stream_read_bytes,
            },
            MethodSpec {
                name: "read",
                proto: "([BII)I",
                handler: input_stream_read_bytes_range,
            },
            MethodSpec {
                name: "skip",
                proto: "(J)J",
                handler: input_stream_skip,
            },
            MethodSpec {
                name: "available",
                proto: "()I",
                handler: input_stream_available,
            },
            MethodSpec {
                name: "mark",
                proto: "(I)V",
                handler: input_stream_mark,
            },
            MethodSpec {
                name: "reset",
                proto: "()V",
                handler: input_stream_reset,
            },
            MethodSpec {
                name: "markSupported",
                proto: "()Z",
                handler: input_stream_mark_supported_false,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: input_stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/ByteArrayInputStream;",
        superclass: Some("Ljava/io/InputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ByteArrayInputStream.java#ByteArrayInputStream, read, skip, available, markSupported, mark, reset, close
            MethodSpec {
                name: "<init>",
                proto: "([B)V",
                handler: byte_array_input_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "([BII)V",
                handler: byte_array_input_stream_init_range,
            },
            MethodSpec {
                name: "read",
                proto: "()I",
                handler: input_stream_read_byte,
            },
            MethodSpec {
                name: "read",
                proto: "([BII)I",
                handler: input_stream_read_bytes_range,
            },
            MethodSpec {
                name: "skip",
                proto: "(J)J",
                handler: input_stream_skip,
            },
            MethodSpec {
                name: "available",
                proto: "()I",
                handler: input_stream_available,
            },
            MethodSpec {
                name: "markSupported",
                proto: "()Z",
                handler: input_stream_mark_supported_true,
            },
            MethodSpec {
                name: "mark",
                proto: "(I)V",
                handler: input_stream_mark,
            },
            MethodSpec {
                name: "reset",
                proto: "()V",
                handler: input_stream_reset,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    // cite: libcore EOFException.java#EOFException
    FrameworkClassSpec {
        descriptor: "Ljava/io/EOFException;",
        superclass: Some("Ljava/io/IOException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: libcore FilterInputStream.java#FilterInputStream
    FrameworkClassSpec {
        descriptor: "Ljava/io/FilterInputStream;",
        superclass: Some("Ljava/io/InputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[InstanceFieldSpec {
            name: "in",
            type_descriptor: "Ljava/io/InputStream;",
            default: filter_input_stream_in_default,
            writable: true,
        }],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/DataInputStream;",
        superclass: Some("Ljava/io/FilterInputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore DataInputStream.java#DataInputStream, readInt, readLong, readFully
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/InputStream;)V",
                handler: data_input_stream_init,
            },
            MethodSpec {
                name: "readInt",
                proto: "()I",
                handler: data_input_stream_read_int,
            },
            MethodSpec {
                name: "readLong",
                proto: "()J",
                handler: data_input_stream_read_long,
            },
            // cite: libcore DataInputStream.java#readShort, readByte, readBoolean, readFloat, readDouble, readUTF
            MethodSpec {
                name: "readShort",
                proto: "()S",
                handler: data_input_stream_read_short,
            },
            MethodSpec {
                name: "readByte",
                proto: "()B",
                handler: data_input_stream_read_byte,
            },
            MethodSpec {
                name: "readBoolean",
                proto: "()Z",
                handler: data_input_stream_read_boolean,
            },
            MethodSpec {
                name: "readFloat",
                proto: "()F",
                handler: data_input_stream_read_float,
            },
            MethodSpec {
                name: "readDouble",
                proto: "()D",
                handler: data_input_stream_read_double,
            },
            MethodSpec {
                name: "readUTF",
                proto: "()Ljava/lang/String;",
                handler: data_input_stream_read_utf,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileDescriptor;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileDescriptor.java#FileDescriptor, valid
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "valid",
                proto: "()Z",
                handler: input_stream_mark_supported_true,
            },
            // cite: libcore FileDescriptor.java#sync
            MethodSpec {
                name: "sync",
                proto: "()V",
                handler: file_descriptor_sync,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileInputStream;",
        superclass: Some("Ljava/io/InputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileInputStream.java#FileInputStream
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;)V",
                handler: file_input_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: file_input_stream_init,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/OutputStream;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;", "Ljava/io/Flushable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore OutputStream.java#write, flush, close
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: output_stream_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([B)V",
                handler: output_stream_write_bytes,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: output_stream_write_bytes_range,
            },
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: output_stream_flush,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: output_stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FilterOutputStream;",
        superclass: Some("Ljava/io/OutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FilterOutputStream.java#FilterOutputStream, write, flush, close
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/OutputStream;)V",
                handler: filter_output_stream_init,
            },
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: output_stream_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([B)V",
                handler: output_stream_write_bytes,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: output_stream_write_bytes_range,
            },
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: output_stream_flush,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: output_stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/FileOutputStream;",
        superclass: Some("Ljava/io/OutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileOutputStream.java#FileOutputStream, getChannel, getFD, write, flush, close
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;)V",
                handler: file_output_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;Z)V",
                handler: file_output_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: file_output_stream_init_name,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Z)V",
                handler: file_output_stream_init_name,
            },
            MethodSpec {
                name: "getChannel",
                proto: "()Ljava/nio/channels/FileChannel;",
                handler: file_output_stream_get_channel,
            },
            MethodSpec {
                name: "getFD",
                proto: "()Ljava/io/FileDescriptor;",
                handler: file_output_stream_get_fd,
            },
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: output_stream_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([B)V",
                handler: output_stream_write_bytes,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: output_stream_write_bytes_range,
            },
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: output_stream_flush,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: output_stream_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/ByteArrayOutputStream;",
        superclass: Some("Ljava/io/OutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ByteArrayOutputStream.java#ByteArrayOutputStream, write, reset, toByteArray, size, toString
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: byte_array_output_stream_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: byte_array_output_stream_init,
            },
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: output_stream_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([B)V",
                handler: output_stream_write_bytes,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: output_stream_write_bytes_range,
            },
            MethodSpec {
                name: "reset",
                proto: "()V",
                handler: byte_array_output_stream_reset,
            },
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: byte_array_output_stream_size,
            },
            MethodSpec {
                name: "toByteArray",
                proto: "()[B",
                handler: byte_array_output_stream_to_byte_array,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: byte_array_output_stream_to_string,
            },
            MethodSpec {
                name: "toString",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: byte_array_output_stream_to_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/DataOutputStream;",
        superclass: Some("Ljava/io/FilterOutputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore DataOutputStream.java#DataOutputStream, write, writeBoolean, writeByte, writeShort, writeChar, writeInt, writeLong, writeFloat, writeDouble, writeBytes, writeChars, writeUTF, flush, size
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/OutputStream;)V",
                handler: data_output_stream_init,
            },
            MethodSpec {
                name: "write",
                proto: "(I)V",
                handler: data_output_stream_write_byte,
            },
            MethodSpec {
                name: "write",
                proto: "([B)V",
                handler: data_output_stream_write_bytes_array,
            },
            MethodSpec {
                name: "write",
                proto: "([BII)V",
                handler: data_output_stream_write_bytes_range,
            },
            MethodSpec {
                name: "writeBoolean",
                proto: "(Z)V",
                handler: data_output_stream_write_boolean,
            },
            MethodSpec {
                name: "writeByte",
                proto: "(I)V",
                handler: data_output_stream_write_byte,
            },
            MethodSpec {
                name: "writeShort",
                proto: "(I)V",
                handler: data_output_stream_write_short,
            },
            MethodSpec {
                name: "writeChar",
                proto: "(I)V",
                handler: data_output_stream_write_short,
            },
            MethodSpec {
                name: "writeInt",
                proto: "(I)V",
                handler: data_output_stream_write_int,
            },
            MethodSpec {
                name: "writeLong",
                proto: "(J)V",
                handler: data_output_stream_write_long,
            },
            MethodSpec {
                name: "writeFloat",
                proto: "(F)V",
                handler: data_output_stream_write_float,
            },
            MethodSpec {
                name: "writeDouble",
                proto: "(D)V",
                handler: data_output_stream_write_double,
            },
            MethodSpec {
                name: "writeBytes",
                proto: "(Ljava/lang/String;)V",
                handler: data_output_stream_write_bytes_string,
            },
            MethodSpec {
                name: "writeChars",
                proto: "(Ljava/lang/String;)V",
                handler: data_output_stream_write_chars_string,
            },
            MethodSpec {
                name: "writeUTF",
                proto: "(Ljava/lang/String;)V",
                handler: data_output_stream_write_utf,
            },
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: output_stream_flush,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: output_stream_close,
            },
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: data_output_stream_size,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/io/PrintStream;",
        superclass: Some("Ljava/io/FilterOutputStream;"),
        interfaces: &["Ljava/lang/Appendable;", "Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore PrintStream.java#checkError, format, printf
            MethodSpec {
                name: "checkError",
                proto: "()Z",
                handler: print_stream_check_error,
            },
            MethodSpec {
                name: "format",
                proto: "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;",
                handler: print_stream_format,
            },
            MethodSpec {
                name: "printf",
                proto: "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintStream;",
                handler: print_stream_format,
            },
            MethodSpec {
                name: "print",
                proto: "(Ljava/lang/Object;)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "print",
                proto: "(Ljava/lang/String;)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "print",
                proto: "(I)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "print",
                proto: "(Z)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "println",
                proto: "(Ljava/lang/Object;)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "println",
                proto: "(Ljava/lang/String;)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "println",
                proto: "(I)V",
                handler: print_stream_write,
            },
            MethodSpec {
                name: "println",
                proto: "(Z)V",
                handler: print_stream_write,
            },
        ],
    },
];

// cite: libcore PrintStream.java#checkError
fn print_stream_check_error(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).map(|_| DexExecutionResult::Int(0)))
}

// cite: libcore PrintStream.java#format, printf
fn print_stream_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .string_format(invocation, call.depth() + 1)?
        .and_then(|_| call.arg(0).cloned())
        .map(DexExecutionResult::Value))
}

fn print_stream_write(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if java_text::print_stream_write(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn filter_input_stream_in_default(
    _ctx: &FrameworkFieldContext<'_>,
    _receiver: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Closeable.java#close
fn closeable_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let Some(receiver_desc) = call.value_class_descriptor(&receiver).map(str::to_owned) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    if receiver_desc == "Ljava/io/Closeable;" {
        return Ok(Some(DexExecutionResult::Void));
    }
    let close_method = DexMethodId {
        class_descriptor: receiver_desc.clone(),
        name: "close".to_owned(),
        proto: DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    if let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&receiver_desc, &close_method)?
    {
        let result =
            call.vm()
                .execute_method(None, &resolved, Some(&[receiver]), call.depth() + 1)?;
        return Ok(Some(result));
    }
    let registry = FrameworkRegistry::global();
    let mut cursor = Some(receiver_desc.as_str());
    while let Some(desc) = cursor {
        if desc != "Ljava/io/Closeable;" {
            if let Some(handler) = registry.method(desc, "close", "()V") {
                return handler(call);
            }
        }
        cursor = registry.class(desc).and_then(|spec| spec.superclass);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn input_stream_read_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(key) = call.vm().resolve_input_stream_key(receiver) else {
        return Ok(Some(DexExecutionResult::Int(-1)));
    };
    if let Some(exit) = socket_io::ensure_buffered(call, &key, 1)? {
        return Ok(Some(exit));
    }
    let mut io_net = call.io_net_mut();
    let Some(stream) = io_net.input_stream_values.get_mut(&key) else {
        return Ok(Some(DexExecutionResult::Int(-1)));
    };
    if stream.position >= stream.bytes.len() {
        return Ok(Some(DexExecutionResult::Int(-1)));
    }
    let byte = i32::from(stream.bytes[stream.position]);
    stream.position += 1;
    Ok(Some(DexExecutionResult::Int(byte)))
}

fn input_stream_read_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(len) = call.vm().array_len(&args[1]) else {
        return Ok(None);
    };
    input_stream_read_into(call, &args[0], &args[1], 0, len)
}

fn input_stream_read_bytes_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 {
        return Ok(None);
    }
    let crate::dex_interpreter::DexValue::Int(offset) = args[2] else {
        return Ok(None);
    };
    let crate::dex_interpreter::DexValue::Int(length) = args[3] else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(offset), usize::try_from(length)) else {
        return Ok(None);
    };
    input_stream_read_into(call, &args[0], &args[1], offset, length)
}

fn input_stream_read_into(
    call: &mut FrameworkCall<'_>,
    receiver: &crate::dex_interpreter::DexValue,
    buffer: &crate::dex_interpreter::DexValue,
    offset: usize,
    length: usize,
) -> Result<Option<DexExecutionResult>> {
    if length == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let Some(key) = call.vm().resolve_input_stream_key(receiver) else {
        return Ok(Some(DexExecutionResult::Int(-1)));
    };
    if let Some(exit) = socket_io::ensure_buffered(call, &key, 1)? {
        return Ok(Some(exit));
    }
    let chunk: Vec<u8> = {
        let mut io_net = call.io_net_mut();
        let Some(stream) = io_net.input_stream_values.get_mut(&key) else {
            return Ok(Some(DexExecutionResult::Int(-1)));
        };
        if stream.position >= stream.bytes.len() {
            return Ok(Some(DexExecutionResult::Int(-1)));
        }
        let available = (stream.bytes.len() - stream.position).min(length);
        let slice = stream.bytes[stream.position..stream.position + available].to_vec();
        stream.position += available;
        slice
    };
    for (idx, byte) in chunk.iter().enumerate() {
        call.vm().array_set(
            buffer,
            offset + idx,
            crate::dex_interpreter::DexValue::Int(i32::from(*byte as i8)),
        );
    }
    Ok(Some(DexExecutionResult::Int(chunk.len() as i32)))
}

// cite: libcore DataInputStream.java#DataInputStream
fn data_input_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_reader_delegate(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: libcore DataInputStream.java#readFully
fn data_input_stream_read_fully(
    call: &mut FrameworkCall<'_>,
    receiver: &crate::dex_interpreter::DexValue,
    count: usize,
) -> Option<std::result::Result<Vec<u8>, DexExecutionResult>> {
    let key = call.vm().resolve_input_stream_key(receiver)?;
    match socket_io::ensure_buffered(call, &key, count) {
        Ok(Some(exit)) => return Some(Err(exit)),
        Ok(None) => {}
        Err(_) => return None,
    }
    let bytes = {
        let mut io_net = call.io_net_mut();
        let stream = io_net.input_stream_values.get_mut(&key)?;
        let available = stream.bytes.len().saturating_sub(stream.position);
        let step = available.min(count);
        let bytes = stream.bytes[stream.position..stream.position + step].to_vec();
        stream.position += step;
        bytes
    };
    if bytes.len() < count {
        let exception = call.alloc_object("Ljava/io/EOFException;");
        return Some(Err(DexExecutionResult::Throw(exception)));
    }
    Some(Ok(bytes))
}

// cite: libcore DataInputStream.java#readInt
fn data_input_stream_read_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    Ok(match data_input_stream_read_fully(call, &receiver, 4) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Int(i32::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3],
        ]))),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

// cite: libcore DataInputStream.java#readLong
fn data_input_stream_read_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    Ok(match data_input_stream_read_fully(call, &receiver, 8) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Value(
            crate::dex_interpreter::DexValue::Long(i64::from_be_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ])),
        )),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

fn data_input_stream_read_bytes(
    call: &mut FrameworkCall<'_>,
    count: usize,
) -> Option<std::result::Result<Vec<u8>, DexExecutionResult>> {
    let receiver = call.arg(0)?.clone();
    data_input_stream_read_fully(call, &receiver, count)
}

// cite: libcore DataInputStream.java#readShort
fn data_input_stream_read_short(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match data_input_stream_read_bytes(call, 2) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Int(i32::from(i16::from_be_bytes([
            bytes[0], bytes[1],
        ])))),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

// cite: libcore DataInputStream.java#readByte
fn data_input_stream_read_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(match data_input_stream_read_bytes(call, 1) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Int(i32::from(bytes[0] as i8))),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

// cite: libcore DataInputStream.java#readBoolean
fn data_input_stream_read_boolean(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match data_input_stream_read_bytes(call, 1) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Int(i32::from(bytes[0] != 0))),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

// cite: libcore DataInputStream.java#readFloat
fn data_input_stream_read_float(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match data_input_stream_read_bytes(call, 4) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Value(DexValue::Float(f32::from_bits(
            u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        )))),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

// cite: libcore DataInputStream.java#readDouble
fn data_input_stream_read_double(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match data_input_stream_read_bytes(call, 8) {
        Some(Ok(bytes)) => Some(DexExecutionResult::Value(DexValue::Long(
            i64::from_be_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]),
        ))),
        Some(Err(throw)) => Some(throw),
        None => None,
    })
}

// cite: libcore DataInputStream.java#readUTF
fn data_input_stream_read_utf(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let length = match data_input_stream_read_bytes(call, 2) {
        Some(Ok(bytes)) => usize::from(u16::from_be_bytes([bytes[0], bytes[1]])),
        Some(Err(throw)) => return Ok(Some(throw)),
        None => return Ok(None),
    };
    let encoded = match data_input_stream_read_bytes(call, length) {
        Some(Ok(bytes)) => bytes,
        Some(Err(throw)) => return Ok(Some(throw)),
        None => return Ok(None),
    };
    let mut units: Vec<u16> = Vec::with_capacity(length);
    let mut index = 0;
    while index < encoded.len() {
        let first = encoded[index];
        let (unit, consumed) = match first >> 4 {
            0..=7 => (u16::from(first), 1),
            12 | 13 if index + 1 < encoded.len() => (
                (u16::from(first & 0x1F) << 6) | u16::from(encoded[index + 1] & 0x3F),
                2,
            ),
            14 if index + 2 < encoded.len() => (
                (u16::from(first & 0x0F) << 12)
                    | (u16::from(encoded[index + 1] & 0x3F) << 6)
                    | u16::from(encoded[index + 2] & 0x3F),
                3,
            ),
            _ => {
                let exception = call.alloc_object("Ljava/io/UTFDataFormatException;");
                return Ok(Some(DexExecutionResult::Throw(exception)));
            }
        };
        units.push(unit);
        index += consumed;
    }
    let text = String::from_utf16_lossy(&units);
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(text.as_str()),
    ))))
}

fn input_stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if let Some(key) = call.vm().resolve_input_stream_key(receiver) {
        let mut io_net = call.io_net_mut();
        if let Some(socket_key) = io_net.socket_input_streams.remove(&key) {
            io_net.close_socket(&socket_key);
        }
        io_net.input_stream_values.remove(&key);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore InputStream.java#available
// cite: libcore ByteArrayInputStream.java#available
fn input_stream_available(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(key) = call.vm().resolve_input_stream_key(receiver) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    socket_io::fill_available_now(call.vm(), &key);
    let remaining = call
        .io_net()
        .input_stream_values
        .get(&key)
        .map(|s| s.bytes.len().saturating_sub(s.position))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(
        i32::try_from(remaining).unwrap_or(i32::MAX),
    )))
}

// cite: libcore InputStream.java#skip
// cite: libcore ByteArrayInputStream.java#skip
fn input_stream_skip(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let n = match args {
        [_, crate::dex_interpreter::DexValue::Long(n)] => *n,
        [_, crate::dex_interpreter::DexValue::Long(lo), crate::dex_interpreter::DexValue::Long(hi)]
            if lo == hi =>
        {
            *lo
        }
        _ => return Ok(None),
    };
    if n <= 0 {
        return Ok(Some(DexExecutionResult::Value(
            crate::dex_interpreter::DexValue::Long(0),
        )));
    }
    let Some(key) = call.vm().resolve_input_stream_key(&args[0]) else {
        return Ok(Some(DexExecutionResult::Value(
            crate::dex_interpreter::DexValue::Long(0),
        )));
    };
    let skipped = {
        let mut io_net = call.io_net_mut();
        if let Some(stream) = io_net.input_stream_values.get_mut(&key) {
            let remaining = stream.bytes.len().saturating_sub(stream.position);
            let step = usize::try_from(n).unwrap_or(remaining).min(remaining);
            stream.position += step;
            step as i64
        } else {
            0
        }
    };
    Ok(Some(DexExecutionResult::Value(
        crate::dex_interpreter::DexValue::Long(skipped),
    )))
}

// cite: libcore InputStream.java#mark
// cite: libcore ByteArrayInputStream.java#mark
fn input_stream_mark(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, crate::dex_interpreter::DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    if let Some(key) = call.vm().resolve_input_stream_key(receiver) {
        if let Some(stream) = call.io_net_mut().input_stream_values.get_mut(&key) {
            stream.mark = stream.position;
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore InputStream.java#reset
// cite: libcore ByteArrayInputStream.java#reset
fn input_stream_reset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if let Some(key) = call.vm().resolve_input_stream_key(receiver) {
        if let Some(stream) = call.io_net_mut().input_stream_values.get_mut(&key) {
            stream.position = stream.mark.min(stream.bytes.len());
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn input_stream_mark_supported_false(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn input_stream_mark_supported_true(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: libcore ByteArrayInputStream.java#ByteArrayInputStream
fn byte_array_input_stream_init(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, buffer]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(buffer, crate::dex_interpreter::DexValue::Null) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some(bytes) = read_guest_byte_array(call.vm(), buffer, 0, None) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.io_net_mut().input_stream_values.insert(
        key,
        crate::framework::state::InputStreamState::from_bytes(bytes),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore ByteArrayInputStream.java#ByteArrayInputStream
fn byte_array_input_stream_init_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(
        [receiver, buffer, crate::dex_interpreter::DexValue::Int(offset), crate::dex_interpreter::DexValue::Int(length)],
    ) = call.args()
    else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    if matches!(buffer, crate::dex_interpreter::DexValue::Null) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some(total) = call.vm().array_len(buffer) else {
        return Ok(None);
    };
    let start = usize::try_from(*offset).unwrap_or(total).min(total);
    let count = usize::try_from(*length)
        .unwrap_or(0)
        .min(total.saturating_sub(start));
    let Some(bytes) = read_guest_byte_array(call.vm(), buffer, start, Some(count)) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.io_net_mut().input_stream_values.insert(
        key,
        crate::framework::state::InputStreamState::from_bytes(bytes),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn output_stream_write_byte(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let crate::dex_interpreter::DexValue::Int(byte) = args[1] else {
        return Ok(None);
    };
    write_stream(call, &args[0], &[byte as u8])
}

fn write_stream(
    call: &mut FrameworkCall<'_>,
    receiver: &crate::dex_interpreter::DexValue,
    bytes: &[u8],
) -> Result<Option<DexExecutionResult>> {
    if let Some(socket_stream_key) = call.vm().output_stream_socket_key(receiver) {
        return socket_io::write_all(call, &socket_stream_key, bytes);
    }
    Ok(call.vm().output_stream_write_slice(receiver, bytes))
}

fn output_stream_write_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(bytes) = read_guest_byte_array(call.vm(), &args[1], 0, None) else {
        return Ok(None);
    };
    write_stream(call, &args[0], &bytes)
}

fn output_stream_write_bytes_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 {
        return Ok(None);
    }
    let crate::dex_interpreter::DexValue::Int(offset) = args[2] else {
        return Ok(None);
    };
    let crate::dex_interpreter::DexValue::Int(length) = args[3] else {
        return Ok(None);
    };
    let (Ok(offset), Ok(length)) = (usize::try_from(offset), usize::try_from(length)) else {
        return Ok(None);
    };
    let Some(bytes) = read_guest_byte_array(call.vm(), &args[1], offset, Some(length)) else {
        return Ok(None);
    };
    write_stream(call, &args[0], &bytes)
}

fn read_guest_byte_array(
    vm: &dyn crate::framework::vm::FrameworkVm,
    array: &crate::dex_interpreter::DexValue,
    offset: usize,
    length: Option<usize>,
) -> Option<Vec<u8>> {
    let total = vm.array_len(array)?;
    let count = length.unwrap_or_else(|| total.saturating_sub(offset));
    if offset.checked_add(count)? > total {
        return None;
    }
    let mut bytes = Vec::with_capacity(count);
    for idx in offset..offset + count {
        match vm.array_get(array, idx) {
            Some(crate::dex_interpreter::DexValue::Int(v)) => bytes.push(v as u8),
            _ => return None,
        }
    }
    Some(bytes)
}

fn output_stream_flush(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call.vm().output_stream_flush(receiver))
}

fn output_stream_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut io_net = call.io_net_mut();
    if let Some(socket_key) = io_net.socket_output_streams.remove(&key) {
        io_net.close_socket(&socket_key);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn file_input_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().initialize_file_input_stream_from_file(invocation))
}

fn file_output_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_file_output_stream_from_file(invocation))
}

// cite: libcore FileOutputStream.java#FileOutputStream
fn file_output_stream_init_name(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([stream, name, append @ ..]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let append = matches!(append, [DexValue::Int(flag)] if *flag != 0);
    let path = crate::guest_filesystem::normalize_guest_file_path(&name);
    Ok(call.vm().open_file_output_stream_at(stream, path, append))
}

fn file_output_stream_get_channel(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_output_stream_channel(invocation)
        .map(DexExecutionResult::Value))
}

// cite: libcore FileOutputStream.java#getFD
fn file_output_stream_get_fd(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let path_field = DexFieldId {
        class_descriptor: "Ljava/io/FileOutputStream;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    };
    let Some(path) = call
        .read_field(receiver, &path_field)
        .and_then(|val| call.vm().string_text(&val))
    else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/io/IOException;"),
        )));
    };
    let fd = call.alloc_object("Ljava/io/FileDescriptor;");
    let fd_key = call.value_identity_key(&fd);
    call.resources_mut().writable_fd_paths.insert(fd_key, path);
    Ok(Some(DexExecutionResult::Value(fd)))
}

// cite: libcore FileDescriptor.java#sync
fn file_descriptor_sync(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let fd_key = call.value_identity_key(receiver);
    let Some(path) = call.resources().writable_fd_paths.get(&fd_key).cloned() else {
        return Ok(None);
    };
    Ok(Some(call.vm().sync_guest_file(&path)))
}

fn byte_array_output_stream_init(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.io_net_mut()
        .byte_array_output_streams
        .insert(key, Vec::new());
    Ok(Some(DexExecutionResult::Void))
}

fn byte_array_output_stream_reset(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(buf) = call.io_net_mut().byte_array_output_streams.get_mut(&key) {
        buf.clear();
    }
    Ok(Some(DexExecutionResult::Void))
}

fn byte_array_output_stream_size(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let len = call
        .io_net()
        .byte_array_output_streams
        .get(&key)
        .map_or(0, Vec::len) as i32;
    Ok(Some(DexExecutionResult::Int(len)))
}

fn byte_array_output_stream_to_byte_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let values: Vec<DexValue> = call
        .io_net()
        .byte_array_output_streams
        .get(&key)
        .map(|bytes| {
            bytes
                .iter()
                .map(|&b| DexValue::Int((b as i8) as i32))
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[B", values),
    )))
}

fn byte_array_output_stream_to_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let text = call
        .io_net()
        .byte_array_output_streams
        .get(&key)
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .unwrap_or_default();
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(text),
    ))))
}

fn data_output_stream_written_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/DataOutputStream;".to_owned(),
        name: "written".to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn filter_output_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, out]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &filter_output_stream_out_field(), out.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn data_output_stream_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, out]) = call.args() else {
        return Ok(None);
    };
    call.write_field(receiver, &filter_output_stream_out_field(), out.clone());
    call.write_field(
        receiver,
        &data_output_stream_written_field(),
        DexValue::Int(0),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore DataOutputStream.java#incCount
fn data_output_stream_write_and_count(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    bytes: &[u8],
) -> Option<DexExecutionResult> {
    let result = call.vm().output_stream_write_slice(receiver, bytes)?;
    if matches!(result, DexExecutionResult::Void) {
        let prev = match call.read_field(receiver, &data_output_stream_written_field()) {
            Some(DexValue::Int(v)) => v,
            _ => 0,
        };
        let next = prev.saturating_add(i32::try_from(bytes.len()).unwrap_or(i32::MAX));
        call.write_field(
            receiver,
            &data_output_stream_written_field(),
            DexValue::Int(next),
        );
    }
    Some(result)
}

fn data_output_stream_write_boolean(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(v)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let byte = u8::from(*v != 0);
    Ok(data_output_stream_write_and_count(call, &receiver, &[byte]))
}

fn data_output_stream_write_byte(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(v)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let byte = (*v & 0xFF) as u8;
    Ok(data_output_stream_write_and_count(call, &receiver, &[byte]))
}

fn data_output_stream_write_bytes_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let Some(bytes) = read_guest_byte_array(call.vm(), array, 0, None) else {
        return Ok(None);
    };
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_bytes_range(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let (Ok(start), Ok(len)) = (usize::try_from(*offset), usize::try_from(*length)) else {
        return Ok(None);
    };
    let Some(bytes) = read_guest_byte_array(call.vm(), array, start, Some(len)) else {
        return Ok(None);
    };
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_short(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(v)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let bytes = (*v as u16).to_be_bytes();
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_int(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(v)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let bytes = v.to_be_bytes();
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_long(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, v) = match args {
        [receiver, DexValue::Long(v)] => (receiver.clone(), *v),
        [receiver, DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => (receiver.clone(), *lo),
        _ => return Ok(None),
    };
    let bytes = v.to_be_bytes();
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_float(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let bits = match val {
        DexValue::Float(f) => f.to_bits(),
        DexValue::Int(i) => *i as u32,
        _ => return Ok(None),
    };
    let bytes = bits.to_be_bytes();
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_double(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, bits) = match args {
        [receiver, DexValue::Long(v)] => (receiver.clone(), *v as u64),
        [receiver, DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => {
            (receiver.clone(), *lo as u64)
        }
        _ => return Ok(None),
    };
    let bytes = bits.to_be_bytes();
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_bytes_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, text_arg]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let Some(text) = call.vm().string_text(text_arg) else {
        return Ok(None);
    };
    let bytes: Vec<u8> = text.encode_utf16().map(|cu| (cu & 0xFF) as u8).collect();
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_write_chars_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, text_arg]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let Some(text) = call.vm().string_text(text_arg) else {
        return Ok(None);
    };
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for cu in text.encode_utf16() {
        bytes.extend_from_slice(&cu.to_be_bytes());
    }
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

// cite: libcore DataOutputStream.java#writeUTF
pub(crate) fn encode_data_output_utf(text: &str) -> Option<Vec<u8>> {
    let mut utf_len = 0usize;
    for cu in text.encode_utf16() {
        if (0x0001..=0x007F).contains(&cu) {
            utf_len += 1;
        } else if cu > 0x07FF {
            utf_len += 3;
        } else {
            utf_len += 2;
        }
    }
    if utf_len > 65535 {
        return None;
    }
    let mut out = Vec::with_capacity(2 + utf_len);
    out.extend_from_slice(&(utf_len as u16).to_be_bytes());
    for cu in text.encode_utf16() {
        if (0x0001..=0x007F).contains(&cu) {
            out.push(cu as u8);
        } else if cu > 0x07FF {
            out.push(0xE0 | ((cu >> 12) & 0x0F) as u8);
            out.push(0x80 | ((cu >> 6) & 0x3F) as u8);
            out.push(0x80 | (cu & 0x3F) as u8);
        } else {
            out.push(0xC0 | ((cu >> 6) & 0x1F) as u8);
            out.push(0x80 | (cu & 0x3F) as u8);
        }
    }
    Some(out)
}

fn data_output_stream_write_utf(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, text_arg]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let Some(text) = call.vm().string_text(text_arg) else {
        return Ok(None);
    };
    let Some(bytes) = encode_data_output_utf(&text) else {
        let ex = call.alloc_object("Ljava/io/UTFDataFormatException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    Ok(data_output_stream_write_and_count(call, &receiver, &bytes))
}

fn data_output_stream_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let written = match call.read_field(receiver, &data_output_stream_written_field()) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(written)))
}

#[cfg(test)]
mod tests {
    use super::encode_data_output_utf;

    #[test]
    fn data_output_utf_encodes_ascii_nul_and_bmp_per_libcore() {
        // cite: libcore DataOutputStream.java#writeUTF
        assert_eq!(encode_data_output_utf("hi"), Some(vec![0, 2, b'h', b'i']));
        assert_eq!(encode_data_output_utf("\0"), Some(vec![0, 2, 0xC0, 0x80]));
        assert_eq!(
            encode_data_output_utf("\u{20AC}"),
            Some(vec![0, 3, 0xE2, 0x82, 0xAC])
        );
    }
}
