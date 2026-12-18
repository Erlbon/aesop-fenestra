use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::graphics::bitmap::scaled_bitmap_copy;
use crate::framework::android::graphics::bitmap::{bitmap_bool_field, bitmap_int_field};
use crate::framework::android::graphics::bitmap_factory::{
    decode_bytes_into_bitmap, detect_mime_type,
};
use crate::framework::android::util::size::new_size;
use crate::framework::java::net::errors;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
    ACC_STATIC,
};

const DECODER: &str = "Landroid/graphics/ImageDecoder;";
const SOURCE: &str = "Landroid/graphics/ImageDecoder$Source;";
const IMAGE_INFO: &str = "Landroid/graphics/ImageDecoder$ImageInfo;";
const LISTENER: &str = "Landroid/graphics/ImageDecoder$OnHeaderDecodedListener;";

// cite: frameworks-base ImageDecoder.java#ImageDecoder, Source, ImageInfo, OnHeaderDecodedListener, createSource, decodeBitmap, setTargetSize, setAllocator, setMemorySizePolicy, setMutableRequired, ALLOCATOR_DEFAULT, ALLOCATOR_SOFTWARE, ALLOCATOR_SHARED_MEMORY, ALLOCATOR_HARDWARE, MEMORY_POLICY_DEFAULT, MEMORY_POLICY_LOW_RAM
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: DECODER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/AutoCloseable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "ALLOCATOR_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "ALLOCATOR_SOFTWARE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "ALLOCATOR_SHARED_MEMORY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "ALLOCATOR_HARDWARE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
            StaticFieldSpec {
                name: "MEMORY_POLICY_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "MEMORY_POLICY_LOW_RAM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
        ],
        instance_fields: &[
            InstanceFieldSpec {
                name: "targetWidth",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "targetHeight",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "mutableRequired",
                type_descriptor: "Z",
                default: default_zero,
                writable: true,
            },
        ],
        methods: &[
            MethodSpec {
                name: "createSource",
                proto: "(Ljava/io/File;)Landroid/graphics/ImageDecoder$Source;",
                handler: create_source_from_file,
            },
            MethodSpec {
                name: "createSource",
                proto: "(Ljava/nio/ByteBuffer;)Landroid/graphics/ImageDecoder$Source;",
                handler: create_source_from_byte_buffer,
            },
            MethodSpec {
                name: "decodeBitmap",
                proto: "(Landroid/graphics/ImageDecoder$Source;)Landroid/graphics/Bitmap;",
                handler: decode_bitmap,
            },
            MethodSpec {
                name: "decodeBitmap",
                proto: "(Landroid/graphics/ImageDecoder$Source;Landroid/graphics/ImageDecoder$OnHeaderDecodedListener;)Landroid/graphics/Bitmap;",
                handler: decode_bitmap,
            },
            MethodSpec {
                name: "setTargetSize",
                proto: "(II)V",
                handler: set_target_size,
            },
            MethodSpec {
                name: "setMutableRequired",
                proto: "(Z)V",
                handler: set_mutable_required,
            },
            MethodSpec {
                name: "setAllocator",
                proto: "(I)V",
                handler: accept_setting,
            },
            MethodSpec {
                name: "setMemorySizePolicy",
                proto: "(I)V",
                handler: accept_setting,
            },
            // cite: frameworks-base ImageDecoder.java#setOnPartialImageListener, setUnpremultipliedRequired
            MethodSpec {
                name: "setOnPartialImageListener",
                proto: "(Landroid/graphics/ImageDecoder$OnPartialImageListener;)V",
                handler: accept_setting,
            },
            MethodSpec {
                name: "setUnpremultipliedRequired",
                proto: "(Z)V",
                handler: accept_setting,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: SOURCE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: IMAGE_INFO,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getSize",
                proto: "()Landroid/util/Size;",
                handler: info_get_size,
            },
            MethodSpec {
                name: "getMimeType",
                proto: "()Ljava/lang/String;",
                handler: info_get_mime_type,
            },
            MethodSpec {
                name: "isAnimated",
                proto: "()Z",
                handler: info_is_animated,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: LISTENER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn default_zero(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn decoder_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: DECODER.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn info_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: IMAGE_INFO.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn new_source(call: &FrameworkCall<'_>, bytes: Vec<u8>) -> DexValue {
    let source = call.alloc_object(SOURCE);
    let key = call.value_identity_key(&source);
    call.graphics_mut().bitmap_encoded_images.insert(key, bytes);
    source
}

// cite: frameworks-base ImageDecoder.java#createSource
fn create_source_from_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([file]) = call.args() else {
        return Ok(None);
    };
    let Some(path) = crate::framework::java::io::impls::file_path_from_value(call.vm(), file)
    else {
        return Ok(None);
    };
    match call.vm().read_guest_file_bytes(&path) {
        Ok(bytes) => Ok(Some(DexExecutionResult::Value(new_source(call, bytes)))),
        Err(exception) => Ok(Some(DexExecutionResult::Throw(exception))),
    }
}

// cite: frameworks-base ImageDecoder.java#createSource
fn create_source_from_byte_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([buffer]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(buffer);
    let bytes = {
        let nio = call.nio();
        let Some(buffer) = nio.buffers.get(&key) else {
            return Ok(None);
        };
        let storage = buffer.storage.borrow();
        let start = buffer.byte_offset + buffer.position;
        let end = buffer.byte_offset + buffer.limit;
        storage.get(start..end).map(<[u8]>::to_vec)
    };
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(new_source(call, bytes))))
}

// cite: frameworks-base ImageDecoder.java#decodeBitmap, onHeaderDecoded
fn decode_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let source = args[0].clone();
    let listener = args
        .get(1)
        .cloned()
        .filter(|value| call.value_is_object_like(value));
    let source_key = call.value_identity_key(&source);
    let Some(bytes) = call
        .graphics()
        .bitmap_encoded_images
        .get(&source_key)
        .cloned()
    else {
        return Ok(None);
    };
    let mime = detect_mime_type(&bytes);
    let mut bitmap = decode_bytes_into_bitmap(call, bytes, None);
    if !call.value_is_object_like(&bitmap) {
        return Ok(Some(errors::throw(
            call,
            "Ljava/io/IOException;",
            "Failed to decode image",
        )));
    }
    let width = int_field(call, &bitmap, "width");
    let height = int_field(call, &bitmap, "height");

    let decoder = call.alloc_object(DECODER);
    if let Some(listener) = listener {
        let info = call.alloc_object(IMAGE_INFO);
        call.write_field(&info, &info_field("width", "I"), DexValue::Int(width));
        call.write_field(&info, &info_field("height", "I"), DexValue::Int(height));
        call.write_field(
            &info,
            &info_field("mimeType", "Ljava/lang/String;"),
            DexValue::String(Rc::from(mime)),
        );
        call.vm().dispatch_object_value_method(
            &listener,
            "onHeaderDecoded",
            crate::dex::DexProto {
                shorty: "VLLL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![DECODER.to_owned(), IMAGE_INFO.to_owned(), SOURCE.to_owned()],
            },
            vec![decoder.clone(), info, source],
            "ImageDecoder.onHeaderDecoded",
            call.depth() + 1,
        )?;
    }

    let target_width = decoder_int(call, &decoder, "targetWidth");
    let target_height = decoder_int(call, &decoder, "targetHeight");
    if target_width > 0 && target_height > 0 && (target_width, target_height) != (width, height) {
        bitmap = scaled_bitmap_copy(call, &bitmap, target_width as u32, target_height as u32);
    }
    let mutable = decoder_int(call, &decoder, "mutableRequired");
    call.write_field(
        &bitmap,
        &bitmap_bool_field("mutable"),
        DexValue::Int(mutable),
    );
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

fn int_field(call: &FrameworkCall<'_>, bitmap: &DexValue, name: &str) -> i32 {
    match call.read_field(bitmap, &bitmap_int_field(name)) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    }
}

fn decoder_int(call: &FrameworkCall<'_>, decoder: &DexValue, name: &str) -> i32 {
    let type_descriptor = if name == "mutableRequired" { "Z" } else { "I" };
    match call.read_field(decoder, &decoder_field(name, type_descriptor)) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    }
}

// cite: frameworks-base ImageDecoder.java#setTargetSize
fn set_target_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([decoder, DexValue::Int(width), DexValue::Int(height)]) = call.args() else {
        return Ok(None);
    };
    if *width < 1 || *height < 1 {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Dimensions must be positive",
        )));
    }
    call.write_field(
        decoder,
        &decoder_field("targetWidth", "I"),
        DexValue::Int(*width),
    );
    call.write_field(
        decoder,
        &decoder_field("targetHeight", "I"),
        DexValue::Int(*height),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ImageDecoder.java#setMutableRequired
fn set_mutable_required(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([decoder, DexValue::Int(required)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        decoder,
        &decoder_field("mutableRequired", "Z"),
        DexValue::Int(*required),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ImageDecoder.java#setAllocator, setMemorySizePolicy
fn accept_setting(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base ImageDecoder.java#ImageInfo, getSize
fn info_get_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([info]) = call.args() else {
        return Ok(None);
    };
    let read = |name: &str| match call.read_field(info, &info_field(name, "I")) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    };
    let size = new_size(call, read("width"), read("height"));
    Ok(Some(DexExecutionResult::Value(size)))
}

// cite: frameworks-base ImageDecoder.java#ImageInfo, getMimeType
fn info_get_mime_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([info]) = call.args() else {
        return Ok(None);
    };
    let mime = call
        .read_field(info, &info_field("mimeType", "Ljava/lang/String;"))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(mime)))
}

// cite: frameworks-base ImageDecoder.java#ImageInfo, isAnimated
fn info_is_animated(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}
