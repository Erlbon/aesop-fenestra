pub(crate) mod buffer;
pub(crate) mod char_buffer;
pub(crate) mod charset_coding;
mod decode;
mod encode;

use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore FileChannel.java#FileChannel
// cite: libcore FileLock.java#FileLock
// cite: libcore Charset.java#Charset, forName, defaultCharset, name, isSupported
// cite: libcore StandardCharsets.java#StandardCharsets, US_ASCII, ISO_8859_1, UTF_8, UTF_16BE, UTF_16LE, UTF_16
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/nio/channels/Channel;",
        superclass: None,
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/channels/InterruptibleChannel;",
        superclass: None,
        interfaces: &["Ljava/nio/channels/Channel;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/channels/spi/AbstractInterruptibleChannel;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[
            "Ljava/nio/channels/Channel;",
            "Ljava/nio/channels/InterruptibleChannel;",
        ],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: noop_void,
            },
            // cite: libcore AbstractInterruptibleChannel.java#isOpen
            MethodSpec {
                name: "isOpen",
                proto: "()Z",
                handler: |_| Ok(Some(DexExecutionResult::Int(1))),
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/channels/FileChannel;",
        superclass: Some("Ljava/nio/channels/spi/AbstractInterruptibleChannel;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileChannel.java#lock
            MethodSpec {
                name: "lock",
                proto: "()Ljava/nio/channels/FileLock;",
                handler: file_channel_lock,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/channels/FileLock;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/AutoCloseable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore FileLock.java#release, close
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/Charset;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Comparable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Charset.java#forName, defaultCharset, name, displayName, isSupported
            MethodSpec {
                name: "forName",
                proto: "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
                handler: charset_for_name,
            },
            MethodSpec {
                name: "defaultCharset",
                proto: "()Ljava/nio/charset/Charset;",
                handler: charset_default,
            },
            MethodSpec {
                name: "isSupported",
                proto: "(Ljava/lang/String;)Z",
                handler: charset_is_supported,
            },
            MethodSpec {
                name: "name",
                proto: "()Ljava/lang/String;",
                handler: charset_name,
            },
            MethodSpec {
                name: "newDecoder",
                proto: "()Ljava/nio/charset/CharsetDecoder;",
                handler: charset_coding::charset_new_decoder,
            },
            MethodSpec {
                name: "newEncoder",
                proto: "()Ljava/nio/charset/CharsetEncoder;",
                handler: charset_coding::charset_new_encoder,
            },
            MethodSpec {
                name: "displayName",
                proto: "()Ljava/lang/String;",
                handler: charset_name,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: charset_name,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/charset/StandardCharsets;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "US_ASCII",
                type_descriptor: "Ljava/nio/charset/Charset;",
                value: StaticFieldValue::Dynamic(charset_us_ascii),
            },
            StaticFieldSpec {
                name: "ISO_8859_1",
                type_descriptor: "Ljava/nio/charset/Charset;",
                value: StaticFieldValue::Dynamic(charset_iso_8859_1),
            },
            StaticFieldSpec {
                name: "UTF_8",
                type_descriptor: "Ljava/nio/charset/Charset;",
                value: StaticFieldValue::Dynamic(charset_utf_8),
            },
            StaticFieldSpec {
                name: "UTF_16BE",
                type_descriptor: "Ljava/nio/charset/Charset;",
                value: StaticFieldValue::Dynamic(charset_utf_16be),
            },
            StaticFieldSpec {
                name: "UTF_16LE",
                type_descriptor: "Ljava/nio/charset/Charset;",
                value: StaticFieldValue::Dynamic(charset_utf_16le),
            },
            StaticFieldSpec {
                name: "UTF_16",
                type_descriptor: "Ljava/nio/charset/Charset;",
                value: StaticFieldValue::Dynamic(charset_utf_16),
            },
        ],
        instance_fields: &[],
        methods: &[],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn file_channel_lock(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    let DexValue::Reference(reference) = &args[0] else {
        return Ok(None);
    };
    let Some(path) = reference.strip_prefix("Ljava/nio/channels/FileChannel;:") else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Ljava/nio/channels/FileLock;:{path}")),
    ))))
}

fn charset_ref(name: &str) -> DexValue {
    DexValue::Reference(Rc::from(format!("Ljava/nio/charset/Charset;:{name}")))
}

fn charset_us_ascii(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(charset_ref("US-ASCII"))
}

fn charset_iso_8859_1(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(charset_ref("ISO-8859-1"))
}

fn charset_utf_8(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(charset_ref("UTF-8"))
}

fn charset_utf_16be(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(charset_ref("UTF-16BE"))
}

fn charset_utf_16le(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(charset_ref("UTF-16LE"))
}

fn charset_utf_16(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(charset_ref("UTF-16"))
}

fn charset_for_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(arg) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(charset_ref(&name))))
}

fn charset_default(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(charset_ref("UTF-8"))))
}

fn charset_is_supported(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(arg) else {
        return Ok(None);
    };
    let upper = name.to_ascii_uppercase();
    let supported = matches!(
        upper.as_str(),
        "UTF-8" | "UTF8" | "US-ASCII" | "ASCII" | "ISO-8859-1" | "UTF-16" | "UTF-16BE" | "UTF-16LE"
    );
    Ok(Some(DexExecutionResult::Int(i32::from(supported))))
}

fn charset_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let DexValue::Reference(reference) = receiver else {
        return Ok(None);
    };
    let name = reference
        .strip_prefix("Ljava/nio/charset/Charset;:")
        .unwrap_or("UTF-8");
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        name,
    )))))
}
