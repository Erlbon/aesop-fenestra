use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::graphics::bitmap::{
    bitmap_bool_field, bitmap_int_field, bitmap_object_field, decode_encoded_bitmap_argb,
};
use crate::framework::state::DecodedBitmapPixels;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_PUBLIC, ACC_STATIC,
};

// cite: frameworks-base BitmapFactory.java#BitmapFactory, Options, decodeStream, decodeByteArray, decodeResource
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/BitmapFactory;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base BitmapFactory.java#decodeStream
            MethodSpec {
                name: "decodeStream",
                proto: "(Ljava/io/InputStream;)Landroid/graphics/Bitmap;",
                handler: decode_stream_simple,
            },
            MethodSpec {
                name: "decodeStream",
                proto: "(Ljava/io/InputStream;Landroid/graphics/Rect;Landroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
                handler: decode_stream_with_options,
            },
            // cite: frameworks-base BitmapFactory.java#decodeByteArray
            MethodSpec {
                name: "decodeByteArray",
                proto: "([BII)Landroid/graphics/Bitmap;",
                handler: decode_byte_array_simple,
            },
            MethodSpec {
                name: "decodeByteArray",
                proto: "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
                handler: decode_byte_array_with_options,
            },
            // cite: frameworks-base BitmapFactory.java#decodeResource
            MethodSpec {
                name: "decodeResource",
                proto: "(Landroid/content/res/Resources;I)Landroid/graphics/Bitmap;",
                handler: decode_resource_simple,
            },
            MethodSpec {
                name: "decodeResource",
                proto: "(Landroid/content/res/Resources;ILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
                handler: decode_resource_with_options,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/BitmapFactory$Options;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "inJustDecodeBounds",
                type_descriptor: "Z",
                default: default_zero_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inSampleSize",
                type_descriptor: "I",
                default: default_one_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inScaled",
                type_descriptor: "Z",
                default: default_one_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inMutable",
                type_descriptor: "Z",
                default: default_zero_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inPremultiplied",
                type_descriptor: "Z",
                default: default_one_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inDensity",
                type_descriptor: "I",
                default: default_zero_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inTargetDensity",
                type_descriptor: "I",
                default: default_zero_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inScreenDensity",
                type_descriptor: "I",
                default: default_zero_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "inPreferredConfig",
                type_descriptor: "Landroid/graphics/Bitmap$Config;",
                default: default_argb_8888,
                writable: true,
            },
            InstanceFieldSpec {
                name: "outWidth",
                type_descriptor: "I",
                default: default_neg_one_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "outHeight",
                type_descriptor: "I",
                default: default_neg_one_int,
                writable: true,
            },
            InstanceFieldSpec {
                name: "outMimeType",
                type_descriptor: "Ljava/lang/String;",
                default: default_null,
                writable: true,
            },
        ],
        methods: &[
            // cite: frameworks-base BitmapFactory.java#Options
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: options_init,
            },
        ],
    },
];

fn default_zero_int(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_one_int(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(1))
}

fn default_neg_one_int(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(-1))
}

fn default_null(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn default_argb_8888(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Landroid/graphics/Bitmap$Config;.ARGB_8888",
    )))
}

fn options_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/BitmapFactory$Options;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn options_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    call.write_field(receiver, &options_field("inScaled", "Z"), DexValue::Int(1));
    call.write_field(
        receiver,
        &options_field("inPremultiplied", "Z"),
        DexValue::Int(1),
    );
    call.write_field(
        receiver,
        &options_field("inSampleSize", "I"),
        DexValue::Int(1),
    );
    call.write_field(
        receiver,
        &options_field("inPreferredConfig", "Landroid/graphics/Bitmap$Config;"),
        DexValue::Reference(Rc::from("Landroid/graphics/Bitmap$Config;.ARGB_8888")),
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn detect_mime_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else {
        "image/png"
    }
}

pub(super) fn decode_bytes_into_bitmap(
    call: &FrameworkCall<'_>,
    bytes: Vec<u8>,
    options: Option<&DexValue>,
) -> DexValue {
    let Some((width, height, argb)) = decode_encoded_bitmap_argb(&bytes) else {
        if let Some(opts) = options.filter(|o| call.value_is_object_like(o)) {
            call.write_field(opts, &options_field("outWidth", "I"), DexValue::Int(-1));
            call.write_field(opts, &options_field("outHeight", "I"), DexValue::Int(-1));
            call.write_field(
                opts,
                &options_field("outMimeType", "Ljava/lang/String;"),
                DexValue::Null,
            );
        }
        return DexValue::Null;
    };

    let mime = detect_mime_type(&bytes);
    let mut just_bounds = false;
    let mut preferred_config =
        DexValue::Reference(Rc::from("Landroid/graphics/Bitmap$Config;.ARGB_8888"));
    if let Some(opts) = options.filter(|o| call.value_is_object_like(o)) {
        call.write_field(
            opts,
            &options_field("outWidth", "I"),
            DexValue::Int(width as i32),
        );
        call.write_field(
            opts,
            &options_field("outHeight", "I"),
            DexValue::Int(height as i32),
        );
        call.write_field(
            opts,
            &options_field("outMimeType", "Ljava/lang/String;"),
            DexValue::String(Rc::from(mime)),
        );
        just_bounds = matches!(
            call.read_field(opts, &options_field("inJustDecodeBounds", "Z")),
            Some(DexValue::Int(v)) if v != 0
        );
        if let Some(cfg) = call.read_field(
            opts,
            &options_field("inPreferredConfig", "Landroid/graphics/Bitmap$Config;"),
        ) {
            if call.value_is_object_like(&cfg) {
                preferred_config = cfg;
            }
        }
    }

    if just_bounds {
        return DexValue::Null;
    }

    let bitmap = call.alloc_object("Landroid/graphics/Bitmap;");
    call.write_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(width as i32),
    );
    call.write_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(height as i32),
    );
    call.write_field(
        &bitmap,
        &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
        preferred_config,
    );
    call.write_field(&bitmap, &bitmap_bool_field("mutable"), DexValue::Int(0));

    let key = call.value_identity_key(&bitmap);
    {
        let mut graphics = call.graphics_mut();
        graphics.bitmap_encoded_images.insert(key.clone(), bytes);
        graphics.bitmap_pixels.insert(
            key,
            DecodedBitmapPixels {
                width,
                height,
                argb,
            },
        );
    }

    bitmap
}

const GUEST_STREAM_CHUNK: i32 = 8192;

enum StreamBytes {
    Ready(Vec<u8>),
    Suspended(DexExecutionResult),
    Unsupported,
}

// cite: frameworks-base BitmapFactory.java#decodeStream
fn read_input_stream_remaining(call: &FrameworkCall<'_>, stream: &DexValue) -> Result<StreamBytes> {
    let Some(key) = call.vm().resolve_input_stream_key(stream) else {
        return read_guest_stream_remaining(call, stream);
    };
    crate::framework::java::net::socket_io::fill_to_end(call.vm(), &key);
    let mut io_net = call.io_net_mut();
    let Some(state) = io_net.input_stream_values.get_mut(&key) else {
        return Ok(StreamBytes::Unsupported);
    };
    if state.position >= state.bytes.len() {
        return Ok(StreamBytes::Ready(Vec::new()));
    }
    let slice = state.bytes[state.position..].to_vec();
    state.position = state.bytes.len();
    Ok(StreamBytes::Ready(slice))
}

fn read_guest_stream_remaining(call: &FrameworkCall<'_>, stream: &DexValue) -> Result<StreamBytes> {
    let (Some(invocation), true) = (call.invocation(), call.value_is_object_like(stream)) else {
        return Ok(StreamBytes::Unsupported);
    };
    let Some(buffer) = call
        .vm()
        .allocate_array("[B".to_owned(), GUEST_STREAM_CHUNK)
    else {
        return Ok(StreamBytes::Unsupported);
    };
    let read_proto = crate::dex::DexProto {
        shorty: "ILII".to_owned(),
        return_type: "I".to_owned(),
        parameters: vec!["[B".to_owned(), "I".to_owned(), "I".to_owned()],
    };
    let key = call.value_identity_key(stream);
    loop {
        if let Some(bytes) = call.vm().take_finished_guest_stream(&key) {
            return Ok(StreamBytes::Ready(bytes));
        }
        let result = call.vm().dispatch_object_method(
            stream,
            "read",
            read_proto.clone(),
            vec![
                buffer.clone(),
                DexValue::Int(0),
                DexValue::Int(GUEST_STREAM_CHUNK),
            ],
            "BitmapFactory.decodeStream",
            call.depth(),
        )?;
        match result {
            DexExecutionResult::Int(count) => {
                call.vm().record_guest_stream_read(&key, &buffer, count);
            }
            DexExecutionResult::Parked(mut execution) => {
                call.vm().append_parked_guest_stream_read(
                    &mut execution,
                    call.method().clone(),
                    invocation.clone(),
                    key,
                    buffer,
                );
                return Ok(StreamBytes::Suspended(DexExecutionResult::Parked(
                    execution,
                )));
            }
            DexExecutionResult::Throw(exception) => {
                call.vm().discard_guest_stream(&key);
                return Ok(StreamBytes::Suspended(DexExecutionResult::Throw(exception)));
            }
            DexExecutionResult::Void | DexExecutionResult::Value(_) => {
                call.vm().discard_guest_stream(&key);
                return Ok(StreamBytes::Unsupported);
            }
        }
    }
}

// cite: frameworks-base BitmapFactory.java#decodeStream
fn decode_stream_simple(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([stream]) = call.args() else {
        return Ok(None);
    };
    if matches!(stream, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let bytes = match read_input_stream_remaining(call, stream)? {
        StreamBytes::Ready(bytes) => bytes,
        StreamBytes::Suspended(result) => return Ok(Some(result)),
        StreamBytes::Unsupported => return Ok(Some(DexExecutionResult::Value(DexValue::Null))),
    };
    let bitmap = decode_bytes_into_bitmap(call, bytes, None);
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

// cite: frameworks-base BitmapFactory.java#decodeStream
fn decode_stream_with_options(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([stream, _out_padding, options]) = call.args() else {
        return Ok(None);
    };
    if matches!(stream, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let bytes = match read_input_stream_remaining(call, stream)? {
        StreamBytes::Ready(bytes) => bytes,
        StreamBytes::Suspended(result) => return Ok(Some(result)),
        StreamBytes::Unsupported => return Ok(Some(DexExecutionResult::Value(DexValue::Null))),
    };
    let bitmap = decode_bytes_into_bitmap(call, bytes, Some(options));
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

fn read_guest_bytes(
    call: &FrameworkCall<'_>,
    array: &DexValue,
    offset: i32,
    length: i32,
) -> Option<Vec<u8>> {
    let offset = usize::try_from(offset).ok()?;
    let length = usize::try_from(length).ok()?;
    let total = call.vm().array_len(array)?;
    if offset.checked_add(length)? > total {
        return None;
    }
    let mut out = Vec::with_capacity(length);
    for idx in offset..offset + length {
        match call.vm().array_get(array, idx) {
            Some(DexValue::Int(b)) => out.push(b as u8),
            _ => return None,
        }
    }
    Some(out)
}

// cite: frameworks-base BitmapFactory.java#decodeByteArray
fn decode_byte_array_simple(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([data, DexValue::Int(offset), DexValue::Int(length)]) = call.args() else {
        return Ok(None);
    };
    let Some(bytes) = read_guest_bytes(call, data, *offset, *length) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let bitmap = decode_bytes_into_bitmap(call, bytes, None);
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

// cite: frameworks-base BitmapFactory.java#decodeByteArray
fn decode_byte_array_with_options(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([data, DexValue::Int(offset), DexValue::Int(length), options]) = call.args() else {
        return Ok(None);
    };
    let Some(bytes) = read_guest_bytes(call, data, *offset, *length) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let bitmap = decode_bytes_into_bitmap(call, bytes, Some(options));
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

// cite: frameworks-base BitmapFactory.java#decodeResource
fn decode_resource_simple(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_resources, DexValue::Int(res_id)]) = call.args() else {
        return Ok(None);
    };
    let Some(bytes) = read_resource_image_bytes(call, *res_id)? else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let bitmap = decode_bytes_into_bitmap(call, bytes, None);
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

// cite: frameworks-base BitmapFactory.java#decodeResource
fn decode_resource_with_options(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_resources, DexValue::Int(res_id), options]) = call.args() else {
        return Ok(None);
    };
    let Some(bytes) = read_resource_image_bytes(call, *res_id)? else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let bitmap = decode_bytes_into_bitmap(call, bytes, Some(options));
    Ok(Some(DexExecutionResult::Value(bitmap)))
}

fn read_resource_image_bytes(call: &FrameworkCall<'_>, res_id: i32) -> Result<Option<Vec<u8>>> {
    if res_id <= 0 {
        return Ok(None);
    }
    let Some(apk) = call.vm().cached_apk() else {
        return Ok(None);
    };
    let Some(resource) = call.vm().resolve_resource_file(res_id as u32)? else {
        return Ok(None);
    };
    Ok(apk
        .read_optional_file(&resource.path)?
        .map(|bytes| bytes.to_vec()))
}
