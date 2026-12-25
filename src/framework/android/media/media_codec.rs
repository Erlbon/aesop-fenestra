use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::media::codec_events::{deliver_codec_events, set_callback};
use crate::framework::android::media::codec_list::available_codecs;
use crate::framework::android::media::noop_void;
use crate::framework::android::view::surface_view::{surface_target, SurfaceTarget};
use crate::framework::android::view::video_layer::{present, VideoScaling};
use crate::framework::helpers::map_identity_key;
use crate::framework::state::{
    MediaCodecEntry, MediaCodecQueuedOutput, MediaCodecState, NioBuffer, NioBufferKind,
    VideoCodecSession, ENCODING_PCM_16BIT,
};
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};
use crate::media::{
    AudioDecoder, AudioDecoderConfig, AudioEncoder, AudioEncoderConfig, VideoCodec, VideoInput,
    VideoWorker,
};

const CODEC_BUFFER_SLOTS: usize = 4;
const CODEC_DEFAULT_BUFFER_CAPACITY: usize = 65_536;
const CODEC_MAX_BUFFER_CAPACITY: usize = 16 * 1024 * 1024;
const INFO_TRY_AGAIN_LATER: i32 = -1;
const INFO_OUTPUT_FORMAT_CHANGED: i32 = -2;
const INFO_OUTPUT_BUFFERS_CHANGED: i32 = -3;
const BUFFER_FLAG_KEY_FRAME: i32 = 1;
const BUFFER_FLAG_CODEC_CONFIG: i32 = 2;
const BUFFER_FLAG_END_OF_STREAM: i32 = 4;
const CONFIGURE_FLAG_ENCODE: i32 = 1;
const MIMETYPE_AUDIO_AAC: &str = "audio/mp4a-latm";

// cite: frameworks-base MediaFormat.java#MediaFormat, createAudioFormat, setInteger, getInteger, setLong, getLong, setFloat, getFloat, setString, getString, setByteBuffer, getByteBuffer, containsKey
// cite: frameworks-base MediaCodec.java#createEncoderByType, createDecoderByType, configure, start, stop, release, flush, dequeueInputBuffer, getInputBuffer, getInputBuffers, queueInputBuffer, dequeueOutputBuffer, getOutputBuffer, getOutputBuffers, getOutputFormat, releaseOutputBuffer, CodecException
// cite: frameworks-base NoiseSuppressor.java#isAvailable
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaFormat;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: format_init,
            },
            MethodSpec {
                name: "createAudioFormat",
                proto: "(Ljava/lang/String;II)Landroid/media/MediaFormat;",
                handler: format_create_audio,
            },
            MethodSpec {
                name: "setInteger",
                proto: "(Ljava/lang/String;I)V",
                handler: format_set_value,
            },
            MethodSpec {
                name: "getInteger",
                proto: "(Ljava/lang/String;)I",
                handler: format_get_integer,
            },
            MethodSpec {
                name: "getInteger",
                proto: "(Ljava/lang/String;I)I",
                handler: format_get_integer_default,
            },
            MethodSpec {
                name: "setLong",
                proto: "(Ljava/lang/String;J)V",
                handler: format_set_value,
            },
            MethodSpec {
                name: "getLong",
                proto: "(Ljava/lang/String;)J",
                handler: format_get_long,
            },
            MethodSpec {
                name: "setFloat",
                proto: "(Ljava/lang/String;F)V",
                handler: format_set_float,
            },
            MethodSpec {
                name: "getFloat",
                proto: "(Ljava/lang/String;)F",
                handler: format_get_float,
            },
            MethodSpec {
                name: "setString",
                proto: "(Ljava/lang/String;Ljava/lang/String;)V",
                handler: format_set_value,
            },
            MethodSpec {
                name: "getString",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: format_get_string,
            },
            MethodSpec {
                name: "setByteBuffer",
                proto: "(Ljava/lang/String;Ljava/nio/ByteBuffer;)V",
                handler: format_set_value,
            },
            MethodSpec {
                name: "getByteBuffer",
                proto: "(Ljava/lang/String;)Ljava/nio/ByteBuffer;",
                handler: format_get_byte_buffer,
            },
            MethodSpec {
                name: "containsKey",
                proto: "(Ljava/lang/String;)Z",
                handler: format_contains_key,
            },
            MethodSpec {
                name: "getValueTypeForKey",
                proto: "(Ljava/lang/String;)I",
                handler: format_get_value_type_for_key,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaCodec;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "INFO_TRY_AGAIN_LATER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(INFO_TRY_AGAIN_LATER),
            },
            StaticFieldSpec {
                name: "INFO_OUTPUT_FORMAT_CHANGED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(INFO_OUTPUT_FORMAT_CHANGED),
            },
            StaticFieldSpec {
                name: "INFO_OUTPUT_BUFFERS_CHANGED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(INFO_OUTPUT_BUFFERS_CHANGED),
            },
            StaticFieldSpec {
                name: "BUFFER_FLAG_KEY_FRAME",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUFFER_FLAG_KEY_FRAME),
            },
            StaticFieldSpec {
                name: "BUFFER_FLAG_CODEC_CONFIG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUFFER_FLAG_CODEC_CONFIG),
            },
            StaticFieldSpec {
                name: "BUFFER_FLAG_END_OF_STREAM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(BUFFER_FLAG_END_OF_STREAM),
            },
            StaticFieldSpec {
                name: "CONFIGURE_FLAG_ENCODE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(CONFIGURE_FLAG_ENCODE),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "createEncoderByType",
                proto: "(Ljava/lang/String;)Landroid/media/MediaCodec;",
                handler: codec_create_encoder_by_type,
            },
            MethodSpec {
                name: "createDecoderByType",
                proto: "(Ljava/lang/String;)Landroid/media/MediaCodec;",
                handler: codec_create_decoder_by_type,
            },
            MethodSpec {
                name: "createByCodecName",
                proto: "(Ljava/lang/String;)Landroid/media/MediaCodec;",
                handler: codec_create_by_codec_name,
            },
            MethodSpec {
                name: "setCallback",
                proto: "(Landroid/media/MediaCodec$Callback;Landroid/os/Handler;)V",
                handler: set_callback,
            },
            MethodSpec {
                name: "setVideoScalingMode",
                proto: "(I)V",
                handler: codec_set_video_scaling_mode,
            },
            MethodSpec {
                name: "configure",
                proto: "(Landroid/media/MediaFormat;Landroid/view/Surface;Landroid/media/MediaCrypto;I)V",
                handler: codec_configure,
            },
            MethodSpec {
                name: "setParameters",
                proto: "(Landroid/os/Bundle;)V",
                handler: codec_set_parameters,
            },
            MethodSpec {
                name: "setOutputSurface",
                proto: "(Landroid/view/Surface;)V",
                handler: codec_set_output_surface,
            },
            MethodSpec {
                name: "start",
                proto: "()V",
                handler: codec_start,
            },
            MethodSpec {
                name: "stop",
                proto: "()V",
                handler: codec_stop,
            },
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: codec_release,
            },
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: codec_flush,
            },
            MethodSpec {
                name: "dequeueInputBuffer",
                proto: "(J)I",
                handler: codec_dequeue_input_buffer,
            },
            MethodSpec {
                name: "getInputBuffer",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: codec_get_input_buffer,
            },
            MethodSpec {
                name: "getInputBuffers",
                proto: "()[Ljava/nio/ByteBuffer;",
                handler: codec_get_input_buffers,
            },
            MethodSpec {
                name: "queueInputBuffer",
                proto: "(IIIJI)V",
                handler: codec_queue_input_buffer,
            },
            MethodSpec {
                name: "dequeueOutputBuffer",
                proto: "(Landroid/media/MediaCodec$BufferInfo;J)I",
                handler: codec_dequeue_output_buffer,
            },
            MethodSpec {
                name: "getOutputBuffer",
                proto: "(I)Ljava/nio/ByteBuffer;",
                handler: codec_get_output_buffer,
            },
            MethodSpec {
                name: "getOutputBuffers",
                proto: "()[Ljava/nio/ByteBuffer;",
                handler: codec_get_output_buffers,
            },
            MethodSpec {
                name: "getOutputFormat",
                proto: "()Landroid/media/MediaFormat;",
                handler: codec_get_output_format,
            },
            MethodSpec {
                name: "getOutputFormat",
                proto: "(I)Landroid/media/MediaFormat;",
                handler: codec_get_output_format,
            },
            MethodSpec {
                name: "releaseOutputBuffer",
                proto: "(IZ)V",
                handler: codec_release_output_buffer,
            },
            MethodSpec {
                name: "releaseOutputBuffer",
                proto: "(IJ)V",
                handler: codec_release_output_buffer,
            },
        ],
    },
    // cite: frameworks-base MediaCodec.java#Callback
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaCodec$Callback;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_void,
        }],
    },
    // cite: frameworks-base LogSessionId.java#LogSessionId, LOG_SESSION_ID_NONE
    FrameworkClassSpec {
        descriptor: "Landroid/media/metrics/LogSessionId;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "LOG_SESSION_ID_NONE",
            type_descriptor: "Landroid/media/metrics/LogSessionId;",
            value: StaticFieldValue::Dynamic(no_log_session),
        }],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base MediaCodec.java#CodecException, isTransient, isRecoverable, getErrorCode
    // cite: frameworks-base LoudnessCodecController.java#create, close
    FrameworkClassSpec {
        descriptor: "Landroid/media/LoudnessCodecController;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "create",
            proto: "(ILjava/util/concurrent/Executor;Landroid/media/LoudnessCodecController$OnLoudnessCodecUpdateListener;)Landroid/media/LoudnessCodecController;",
            handler: create_loudness_controller,
        },
        MethodSpec {
            name: "close",
            proto: "()V",
            handler: noop_void,
        }],
    },
    // cite: frameworks-base MediaCodec.java#Pattern
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaCodec$CryptoInfo$Pattern;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "(II)V",
            handler: noop_void,
        }],
    },
    // cite: frameworks-base MediaCodec.java#CryptoInfo
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaCodec$CryptoInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_void,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaCodec$CodecException;",
        superclass: Some("Ljava/lang/IllegalStateException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "isTransient",
                proto: "()Z",
                handler: return_false,
            },
            MethodSpec {
                name: "isRecoverable",
                proto: "()Z",
                handler: return_false,
            },
            MethodSpec {
                name: "getErrorCode",
                proto: "()I",
                handler: return_false,
            },
        ],
    },
    // cite: frameworks-base AudioEffect.java#AudioEffect
    // cite: frameworks-base NoiseSuppressor.java#NoiseSuppressor, isAvailable
    FrameworkClassSpec {
        descriptor: "Landroid/media/audiofx/AudioEffect;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/audiofx/NoiseSuppressor;",
        superclass: Some("Landroid/media/audiofx/AudioEffect;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "isAvailable",
            proto: "()Z",
            handler: return_false,
        }],
    },
];

fn return_false(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

pub(crate) fn throw_exception(
    call: &FrameworkCall<'_>,
    descriptor: &str,
    message: &str,
) -> DexExecutionResult {
    let exc = call.alloc_object(descriptor);
    call.write_field(
        &exc,
        &DexFieldId {
            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
            name: "detailMessage".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
        },
        DexValue::String(Rc::from(message)),
    );
    DexExecutionResult::Throw(exc)
}

fn format_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_formats
        .entry(key)
        .or_default();
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaFormat.java#createAudioFormat
fn format_create_audio(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([mime_arg, DexValue::Int(sample_rate), DexValue::Int(channel_count)]) = call.args()
    else {
        return Ok(None);
    };
    let Some(mime) = call.vm().string_text(mime_arg) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/NullPointerException;",
            "mime must not be null",
        )));
    };
    let sample_rate = *sample_rate;
    let channel_count = *channel_count;
    let obj = call
        .vm()
        .allocate_object("Landroid/media/MediaFormat;".to_owned());
    let key = call.value_identity_key(&obj);
    let mut map = HashMap::new();
    map.insert("mime".to_owned(), DexValue::String(Rc::from(mime)));
    map.insert("sample-rate".to_owned(), DexValue::Int(sample_rate));
    map.insert("channel-count".to_owned(), DexValue::Int(channel_count));
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_formats
        .insert(key, map);
    Ok(Some(DexExecutionResult::Value(obj)))
}

fn format_set_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(name_arg), Some(val)) = (args.first(), args.get(1), args.get(2))
    else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/NullPointerException;",
            "name must not be null",
        )));
    };
    let key = call.value_identity_key(receiver);
    let val = val.clone();
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_formats
        .entry(key)
        .or_default()
        .insert(name, val);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaFormat.java#setFloat
fn format_set_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg, val]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/NullPointerException;",
            "name must not be null",
        )));
    };
    let float_val = match val {
        DexValue::Float(f) => *f,
        DexValue::Int(bits) => f32::from_bits(*bits as u32),
        _ => return Ok(None),
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_formats
        .entry(key)
        .or_default()
        .insert(name, DexValue::Float(float_val));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaFormat.java#getInteger
fn format_get_integer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let key = call.value_identity_key(receiver);
    let stored = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .and_then(|map| map.get(&name))
        .cloned();
    match stored {
        Some(DexValue::Int(i)) => Ok(Some(DexExecutionResult::Int(i))),
        None | Some(DexValue::Null) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        ))),
        Some(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        ))),
    }
}

// cite: frameworks-base MediaFormat.java#getInteger
fn format_get_integer_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg, DexValue::Int(default_val)]) = call.args() else {
        return Ok(None);
    };
    let default_val = *default_val;
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Int(default_val)));
    };
    let key = call.value_identity_key(receiver);
    let stored = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .and_then(|map| map.get(&name))
        .cloned();
    match stored {
        Some(DexValue::Int(i)) => Ok(Some(DexExecutionResult::Int(i))),
        None | Some(DexValue::Null) => Ok(Some(DexExecutionResult::Int(default_val))),
        Some(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        ))),
    }
}

// cite: frameworks-base MediaFormat.java#getLong
fn format_get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let key = call.value_identity_key(receiver);
    let stored = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .and_then(|map| map.get(&name))
        .cloned();
    match stored {
        Some(DexValue::Long(l)) => Ok(Some(DexExecutionResult::Value(DexValue::Long(l)))),
        None | Some(DexValue::Null) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        ))),
        Some(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        ))),
    }
}

// cite: frameworks-base MediaFormat.java#getFloat
fn format_get_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    let key = call.value_identity_key(receiver);
    let stored = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .and_then(|map| map.get(&name))
        .cloned();
    match stored {
        Some(DexValue::Float(f)) => Ok(Some(DexExecutionResult::Value(DexValue::Float(f)))),
        None | Some(DexValue::Null) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        ))),
        Some(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        ))),
    }
}

// cite: frameworks-base MediaFormat.java#getString
fn format_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let key = call.value_identity_key(receiver);
    let stored = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .and_then(|map| map.get(&name))
        .cloned();
    match stored {
        None | Some(DexValue::Null) => Ok(Some(DexExecutionResult::Value(DexValue::Null))),
        Some(val) if call.vm().string_text(&val).is_some() => {
            Ok(Some(DexExecutionResult::Value(val)))
        }
        Some(_) => Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/ClassCastException;"),
        ))),
    }
}

// cite: frameworks-base MediaFormat.java#getByteBuffer
fn format_get_byte_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let key = call.value_identity_key(receiver);
    let stored = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .and_then(|map| map.get(&name))
        .cloned();
    match stored {
        None | Some(DexValue::Null) => Ok(Some(DexExecutionResult::Value(DexValue::Null))),
        Some(val) => {
            let is_byte_buffer = matches!(
                &val,
                DexValue::Object(obj)
                    if obj.class_descriptor.as_ref() == "Ljava/nio/ByteBuffer;"
                        || call
                            .vm()
                            .descriptor_matches_type(obj.class_descriptor.as_ref(), "Ljava/nio/ByteBuffer;")
            );
            if is_byte_buffer {
                Ok(Some(DexExecutionResult::Value(val)))
            } else {
                Ok(Some(DexExecutionResult::Throw(
                    call.alloc_object("Ljava/lang/ClassCastException;"),
                )))
            }
        }
    }
}

// cite: frameworks-base MediaFormat.java#containsKey
fn format_contains_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name_arg) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let key = call.value_identity_key(receiver);
    let found = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&key)
        .is_some_and(|map| map.contains_key(&name));
    Ok(Some(DexExecutionResult::Int(i32::from(found))))
}

// cite: frameworks-base MediaFormat.java#getValueTypeForKey, TYPE_NULL, TYPE_INTEGER, TYPE_LONG, TYPE_FLOAT, TYPE_STRING, TYPE_BYTE_BUFFER
fn format_get_value_type_for_key(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, name]) = call.args() else {
        return Ok(None);
    };
    let Some(name) = call.vm().string_text(name) else {
        return Ok(None);
    };
    let audio = call.audio();
    let value = audio
        .media_formats
        .get(&call.value_identity_key(receiver))
        .and_then(|values| values.get(&name));
    let value_type = match value {
        None | Some(DexValue::Null) => 0,
        Some(DexValue::Int(_)) => 1,
        Some(DexValue::Long(_)) => 2,
        Some(DexValue::Float(_)) => 3,
        Some(DexValue::String(_)) => 4,
        Some(_) => 5,
    };
    Ok(Some(DexExecutionResult::Int(value_type)))
}

fn allocate_codec_byte_buffer(call: &mut FrameworkCall<'_>, capacity: usize) -> DexValue {
    let obj = call
        .vm()
        .allocate_object("Ljava/nio/ByteBuffer;".to_owned());
    let key = call.value_identity_key(&obj);
    call.vm().framework().nio.borrow_mut().buffers.insert(
        key,
        NioBuffer::allocate(NioBufferKind::Byte, capacity, true),
    );
    obj
}

fn resize_codec_byte_buffer(call: &mut FrameworkCall<'_>, buf: &DexValue, capacity: usize) {
    let key = call.value_identity_key(buf);
    if let Some(nio_buf) = call.vm().framework().nio.borrow_mut().buffers.get_mut(&key) {
        let mut storage = nio_buf.storage.borrow_mut();
        storage.resize(nio_buf.byte_offset.saturating_add(capacity), 0);
        nio_buf.capacity = capacity;
        nio_buf.position = 0;
        nio_buf.limit = capacity;
        nio_buf.mark = None;
    }
}

fn allocate_byte_buffer_with_bytes(call: &mut FrameworkCall<'_>, bytes: &[u8]) -> DexValue {
    let obj = call
        .vm()
        .allocate_object("Ljava/nio/ByteBuffer;".to_owned());
    let key = call.value_identity_key(&obj);
    let mut nio_buf = NioBuffer::allocate(NioBufferKind::Byte, bytes.len(), true);
    nio_buf.storage.borrow_mut().copy_from_slice(bytes);
    nio_buf.position = 0;
    nio_buf.limit = bytes.len();
    call.vm()
        .framework()
        .nio
        .borrow_mut()
        .buffers
        .insert(key, nio_buf);
    obj
}

fn is_supported_decoder_mime(mime: &str) -> bool {
    matches!(
        mime.to_ascii_lowercase().as_str(),
        "audio/mp4a-latm"
            | "audio/mpeg"
            | "audio/vorbis"
            | "audio/opus"
            | "audio/flac"
            | "audio/raw"
    )
}

fn video_codec_for_mime(mime: &str) -> Option<VideoCodec> {
    available_codecs()
        .filter(|codec| codec.mime.eq_ignore_ascii_case(mime))
        .find_map(|codec| codec.video)
}

fn read_byte_buffer_bytes(call: &FrameworkCall<'_>, value: &DexValue) -> Vec<u8> {
    let key = call.value_identity_key(value);
    let nio = call.vm().framework().nio.borrow();
    let Some(buf) = nio.buffers.get(&key) else {
        return Vec::new();
    };
    let start = buf.byte_offset.saturating_add(buf.position);
    let end = buf.byte_offset.saturating_add(buf.limit);
    let storage = buf.storage.borrow();
    if start <= end && end <= storage.len() {
        storage[start..end].to_vec()
    } else {
        Vec::new()
    }
}

fn allocate_codec_entry(
    call: &mut FrameworkCall<'_>,
    mime_type: String,
    is_encoder: bool,
) -> DexValue {
    let obj = call
        .vm()
        .allocate_object("Landroid/media/MediaCodec;".to_owned());
    let mut input_buffers = Vec::with_capacity(CODEC_BUFFER_SLOTS);
    let mut output_buffers = Vec::with_capacity(CODEC_BUFFER_SLOTS);
    for _ in 0..CODEC_BUFFER_SLOTS {
        input_buffers.push(allocate_codec_byte_buffer(
            call,
            CODEC_DEFAULT_BUFFER_CAPACITY,
        ));
        output_buffers.push(allocate_codec_byte_buffer(
            call,
            CODEC_DEFAULT_BUFFER_CAPACITY,
        ));
    }
    let key = call.value_identity_key(&obj);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_codecs
        .insert(
            key,
            MediaCodecEntry {
                mime_type,
                is_encoder,
                state: MediaCodecState::Uninitialized,
                format: None,
                output_format: None,
                encoder_config: None,
                encoder: None,
                decoder_config: None,
                decoder: None,
                output_format_emitted: false,
                input_eos: false,
                pcm_encoding: ENCODING_PCM_16BIT,
                buffer_capacity: CODEC_DEFAULT_BUFFER_CAPACITY,
                last_pts_us: 0,
                input_buffers,
                output_buffers,
                free_input_slots: (0..CODEC_BUFFER_SLOTS).collect(),
                dequeued_input_slots: HashSet::new(),
                free_output_slots: (0..CODEC_BUFFER_SLOTS).collect(),
                dequeued_output_slots: HashSet::new(),
                queued_outputs: VecDeque::new(),
                callback: None,
                video: None,
                video_scaling: VideoScaling::default(),
            },
        );
    obj
}

// cite: frameworks-base MediaCodec.java#createEncoderByType
fn codec_create_encoder_by_type(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(mime_arg) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(mime_arg, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/NullPointerException;",
            "type must not be null",
        )));
    }
    let Some(mime_type) = call.vm().string_text(mime_arg) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "invalid MIME type",
        )));
    };
    if !mime_type.eq_ignore_ascii_case(MIMETYPE_AUDIO_AAC) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/io/IOException;",
            &format!("unsupported encoder MIME type: {mime_type}"),
        )));
    }
    let obj = allocate_codec_entry(call, mime_type, true);
    Ok(Some(DexExecutionResult::Value(obj)))
}

// cite: frameworks-base MediaCodec.java#createDecoderByType
fn codec_create_decoder_by_type(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(mime_arg) = call.arg(0) else {
        return Ok(None);
    };
    if matches!(mime_arg, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/NullPointerException;",
            "type must not be null",
        )));
    }
    let Some(mime_type) = call.vm().string_text(mime_arg) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "invalid MIME type",
        )));
    };
    if !is_supported_decoder_mime(&mime_type) && video_codec_for_mime(&mime_type).is_none() {
        return Ok(Some(throw_exception(
            call,
            "Ljava/io/IOException;",
            &format!("unsupported decoder MIME type: {mime_type}"),
        )));
    }
    let obj = allocate_codec_entry(call, mime_type, false);
    Ok(Some(DexExecutionResult::Value(obj)))
}

// cite: frameworks-base MediaCodec.java#configure, CONFIGURE_FLAG_ENCODE
// cite: frameworks-base MediaFormat.java#MIMETYPE_AUDIO_AAC, KEY_SAMPLE_RATE, KEY_CHANNEL_COUNT, KEY_BIT_RATE, KEY_MAX_INPUT_SIZE, KEY_PCM_ENCODING
fn codec_configure(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(format)) = (args.first(), args.get(1)) else {
        return Ok(None);
    };
    let flags = match args.get(4) {
        Some(DexValue::Int(f)) => *f,
        _ => 0,
    };
    let key = call.value_identity_key(receiver);
    let format = format.clone();
    if matches!(format, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format must not be null",
        )));
    }
    let format_key = call.value_identity_key(&format);
    let format_map = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&format_key)
        .cloned();
    let Some(format_map) = format_map else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "invalid MediaFormat",
        )));
    };
    let Some(mime) = format_map
        .get("mime")
        .and_then(|v| call.vm().string_text(v))
    else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing KEY_MIME",
        )));
    };
    if let Some(codec) = video_codec_for_mime(&mime) {
        let Some(surface) = args.get(2) else {
            return Ok(None);
        };
        return configure_video(call, &key, codec, format, &format_map, surface);
    }
    let csd0 = format_map
        .get("csd-0")
        .map(|buf| read_byte_buffer_bytes(call, buf))
        .unwrap_or_default();
    let Some(sample_rate) = format_map.get("sample-rate").and_then(|v| match v {
        DexValue::Int(i) if *i > 0 => Some(*i as u32),
        _ => None,
    }) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing valid KEY_SAMPLE_RATE",
        )));
    };
    let Some(channels) = format_map.get("channel-count").and_then(|v| match v {
        DexValue::Int(i) if (1..=8).contains(i) => Some(*i as u16),
        _ => None,
    }) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing valid KEY_CHANNEL_COUNT",
        )));
    };
    let bit_rate = match format_map.get("bitrate") {
        Some(DexValue::Int(i)) if *i > 0 => *i as u32,
        Some(_) => {
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "invalid KEY_BIT_RATE",
            )));
        }
        None => 128_000,
    };
    let pcm_encoding = match format_map.get("pcm-encoding") {
        None => ENCODING_PCM_16BIT,
        Some(DexValue::Int(enc)) if *enc == ENCODING_PCM_16BIT => *enc,
        Some(_) => {
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "unsupported KEY_PCM_ENCODING",
            )));
        }
    };
    let max_input_size = match format_map.get("max-input-size") {
        Some(DexValue::Int(sz)) if *sz > 0 => (*sz as usize).min(CODEC_MAX_BUFFER_CAPACITY),
        Some(DexValue::Int(_)) => {
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "invalid KEY_MAX_INPUT_SIZE",
            )));
        }
        _ => 0,
    };
    let buffer_capacity = max_input_size.max(CODEC_DEFAULT_BUFFER_CAPACITY);

    let (buffers_to_resize, resize_needed) = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_codecs.get_mut(&key) else {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                "codec already released",
            )));
        };
        if entry.state != MediaCodecState::Uninitialized {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                "configure requires Uninitialized state",
            )));
        }
        if entry.is_encoder {
            if !mime.eq_ignore_ascii_case(MIMETYPE_AUDIO_AAC) || channels > 2 {
                drop(audio);
                return Ok(Some(throw_exception(
                    call,
                    "Ljava/lang/IllegalArgumentException;",
                    &format!("unsupported encoder MIME type or channels: {mime}"),
                )));
            }
            if (flags & CONFIGURE_FLAG_ENCODE) == 0 {
                drop(audio);
                return Ok(Some(throw_exception(
                    call,
                    "Ljava/lang/IllegalArgumentException;",
                    "encoder requires CONFIGURE_FLAG_ENCODE",
                )));
            }
            entry.encoder_config = Some(AudioEncoderConfig {
                sample_rate,
                channels,
                bit_rate,
            });
            entry.decoder_config = None;
        } else {
            if !is_supported_decoder_mime(&mime) {
                drop(audio);
                return Ok(Some(throw_exception(
                    call,
                    "Ljava/lang/IllegalArgumentException;",
                    &format!("unsupported decoder MIME type: {mime}"),
                )));
            }
            if (flags & CONFIGURE_FLAG_ENCODE) != 0 {
                drop(audio);
                return Ok(Some(throw_exception(
                    call,
                    "Ljava/lang/IllegalArgumentException;",
                    "decoder rejects CONFIGURE_FLAG_ENCODE",
                )));
            }
            entry.decoder_config = Some(AudioDecoderConfig {
                mime: mime.clone(),
                sample_rate,
                channels,
                csd0,
            });
            entry.encoder_config = None;
        }
        entry.mime_type = mime;
        entry.format = Some(format);
        entry.output_format = None;
        entry.encoder = None;
        entry.decoder = None;
        entry.pcm_encoding = pcm_encoding;
        entry.state = MediaCodecState::Configured;
        let need_resize = buffer_capacity != entry.buffer_capacity;
        entry.buffer_capacity = buffer_capacity;
        let bufs = if need_resize {
            entry
                .input_buffers
                .iter()
                .chain(entry.output_buffers.iter())
                .cloned()
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        (bufs, need_resize)
    };
    if resize_needed {
        for buf in &buffers_to_resize {
            resize_codec_byte_buffer(call, buf, buffer_capacity);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#start, getOutputFormat, BUFFER_FLAG_CODEC_CONFIG
fn codec_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let key = call.value_identity_key(&receiver);
    if resume_after_flush(call, &key) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if let Some(started) = start_video(call, &key) {
        return Ok(Some(started));
    }
    let (is_encoder, encoder_cfg, decoder_cfg, input_fmt_map) = {
        let audio = call.vm().framework().audio.borrow();
        let Some(entry) = audio.media_codecs.get(&key) else {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                "codec already released",
            )));
        };
        if entry.state != MediaCodecState::Configured {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                "start requires Configured state",
            )));
        }
        let fmt_map = entry.format.as_ref().and_then(|f| {
            audio
                .media_formats
                .get(&call.value_identity_key(f))
                .cloned()
        });
        (
            entry.is_encoder,
            entry.encoder_config,
            entry.decoder_config.clone(),
            fmt_map,
        )
    };

    if !is_encoder {
        let Some(cfg) = decoder_cfg else {
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                "decoder not configured",
            )));
        };
        let dec = match AudioDecoder::new(&cfg) {
            Ok(dec) => dec,
            Err(err) => {
                if let Some(entry) = call
                    .vm()
                    .framework()
                    .audio
                    .borrow_mut()
                    .media_codecs
                    .get_mut(&key)
                {
                    entry.state = MediaCodecState::Error;
                }
                return Ok(Some(throw_exception(
                    call,
                    "Landroid/media/MediaCodec$CodecException;",
                    &format!("audio decoder initialization failed: {err}"),
                )));
            }
        };
        let out_fmt_obj = call
            .vm()
            .allocate_object("Landroid/media/MediaFormat;".to_owned());
        let out_fmt_key = call.value_identity_key(&out_fmt_obj);
        let mut map = input_fmt_map.unwrap_or_default();
        map.insert("mime".to_owned(), DexValue::String(Rc::from("audio/raw")));
        map.insert(
            "sample-rate".to_owned(),
            DexValue::Int(cfg.sample_rate as i32),
        );
        map.insert(
            "channel-count".to_owned(),
            DexValue::Int(i32::from(cfg.channels)),
        );
        map.insert("pcm-encoding".to_owned(), DexValue::Int(ENCODING_PCM_16BIT));

        let mut audio = call.vm().framework().audio.borrow_mut();
        audio.media_formats.insert(out_fmt_key, map);
        if let Some(entry) = audio.media_codecs.get_mut(&key) {
            entry.decoder = Some(dec);
            entry.output_format = Some(out_fmt_obj);
            entry.state = MediaCodecState::Executing;
            entry.output_format_emitted = false;
            entry.last_pts_us = 0;
            entry.reset_buffers();
        }
        drop(audio);
        deliver_codec_events(call.vm(), &key);
        return Ok(Some(DexExecutionResult::Void));
    }

    let Some(cfg) = encoder_cfg else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "encoder not configured",
        )));
    };
    let enc = match AudioEncoder::new_aac(cfg) {
        Ok(enc) => enc,
        Err(err) => {
            if let Some(entry) = call
                .vm()
                .framework()
                .audio
                .borrow_mut()
                .media_codecs
                .get_mut(&key)
            {
                entry.state = MediaCodecState::Error;
            }
            return Ok(Some(throw_exception(
                call,
                "Landroid/media/MediaCodec$CodecException;",
                &format!("AAC encoder initialization failed: {err}"),
            )));
        }
    };
    let csd0 = enc.codec_specific_data().to_vec();
    let csd_buf = allocate_byte_buffer_with_bytes(call, &csd0);
    let out_fmt_obj = call
        .vm()
        .allocate_object("Landroid/media/MediaFormat;".to_owned());
    let out_fmt_key = call.value_identity_key(&out_fmt_obj);
    let mut map = input_fmt_map.unwrap_or_default();
    map.insert(
        "mime".to_owned(),
        DexValue::String(Rc::from(MIMETYPE_AUDIO_AAC)),
    );
    map.insert(
        "sample-rate".to_owned(),
        DexValue::Int(cfg.sample_rate as i32),
    );
    map.insert(
        "channel-count".to_owned(),
        DexValue::Int(i32::from(cfg.channels)),
    );
    map.insert("bitrate".to_owned(), DexValue::Int(cfg.bit_rate as i32));
    map.insert("csd-0".to_owned(), csd_buf);

    let mut audio = call.vm().framework().audio.borrow_mut();
    audio.media_formats.insert(out_fmt_key, map);
    if let Some(entry) = audio.media_codecs.get_mut(&key) {
        entry.encoder = Some(enc);
        entry.output_format = Some(out_fmt_obj);
        entry.state = MediaCodecState::Executing;
        entry.output_format_emitted = false;
        entry.last_pts_us = 0;
        entry.reset_buffers();
        if !csd0.is_empty() {
            entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                bytes: csd0,
                presentation_time_us: 0,
                flags: BUFFER_FLAG_CODEC_CONFIG,
                frame: None,
            });
        }
    }
    drop(audio);
    deliver_codec_events(call.vm(), &key);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#stop
fn codec_stop(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_codecs.get_mut(&key) else {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "codec already released",
        )));
    };
    if entry.state == MediaCodecState::Released {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "codec already released",
        )));
    }
    entry.state = MediaCodecState::Uninitialized;
    entry.encoder = None;
    entry.decoder = None;
    entry.video = None;
    entry.output_format_emitted = false;
    entry.reset_buffers();
    let callback = entry.callback.clone();
    drop(audio);
    if let Some(callback) = callback {
        call.vm()
            .remove_handler_runnables(&map_identity_key(&callback.handler), None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#release
fn codec_release(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let removed = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_codecs
        .remove(&key);
    if let Some(entry) = removed {
        let mut nio = call.vm().framework().nio.borrow_mut();
        for buf in entry
            .input_buffers
            .iter()
            .chain(entry.output_buffers.iter())
        {
            nio.buffers.remove(&call.value_identity_key(buf));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#flush
fn codec_flush(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_codecs.get_mut(&key) else {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "codec already released",
        )));
    };
    if entry.state != MediaCodecState::Executing {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "flush requires Executing state",
        )));
    }
    entry.last_pts_us = 0;
    entry.reset_buffers();
    if entry.callback.is_some() {
        entry.state = MediaCodecState::Flushed;
    }
    if let Some(worker) = entry.video.as_ref().and_then(|video| video.worker.as_ref()) {
        worker.flush();
    }
    if entry.is_encoder {
        if let Some(cfg) = entry.encoder_config {
            match AudioEncoder::new_aac(cfg) {
                Ok(enc) => {
                    entry.encoder = Some(enc);
                }
                Err(err) => {
                    entry.encoder = None;
                    entry.state = MediaCodecState::Error;
                    drop(audio);
                    return Ok(Some(throw_exception(
                        call,
                        "Landroid/media/MediaCodec$CodecException;",
                        &format!("AAC encoder re-init on flush failed: {err}"),
                    )));
                }
            }
        }
    } else if let Some(dec) = entry.decoder.as_mut() {
        dec.reset_buffers();
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#dequeueInputBuffer
fn codec_dequeue_input_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let slot = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_codecs.get_mut(&key) else {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        if entry.state != MediaCodecState::Executing {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        if entry.input_eos {
            return Ok(Some(DexExecutionResult::Int(INFO_TRY_AGAIN_LATER)));
        }
        let popped = entry.free_input_slots.pop_front();
        if let Some(idx) = popped {
            entry.dequeued_input_slots.insert(idx);
        }
        popped
    };
    Ok(Some(DexExecutionResult::Int(
        slot.map_or(INFO_TRY_AGAIN_LATER, |idx| idx as i32),
    )))
}

// cite: frameworks-base MediaCodec.java#getInputBuffer
fn codec_get_input_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let buf = {
        let audio = call.vm().framework().audio.borrow();
        let Some(entry) = audio.media_codecs.get(&key) else {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        if entry.state != MediaCodecState::Executing {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        usize::try_from(*index)
            .ok()
            .filter(|idx| entry.dequeued_input_slots.contains(idx))
            .and_then(|i| entry.input_buffers.get(i))
            .cloned()
    };
    if let Some(buf) = buf {
        let buf_key = call.value_identity_key(&buf);
        if let Some(nio_buf) = call
            .vm()
            .framework()
            .nio
            .borrow_mut()
            .buffers
            .get_mut(&buf_key)
        {
            nio_buf.position = 0;
            nio_buf.limit = nio_buf.capacity;
        }
        return Ok(Some(DexExecutionResult::Value(buf)));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base MediaCodec.java#getInputBuffers
fn codec_get_input_buffers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let buffers = {
        let audio = call.vm().framework().audio.borrow();
        let Some(entry) = audio.media_codecs.get(&key) else {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        if entry.state != MediaCodecState::Executing {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        entry.input_buffers.clone()
    };
    let arr = call
        .vm()
        .allocate_filled_array("[Ljava/nio/ByteBuffer;".to_owned(), buffers);
    Ok(Some(DexExecutionResult::Value(arr)))
}

// cite: frameworks-base MediaCodec.java#queueInputBuffer
fn codec_queue_input_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, index, offset, size, pts, flags) = match args {
        [r, DexValue::Int(i), DexValue::Int(o), DexValue::Int(s), DexValue::Long(p), DexValue::Int(f)] => {
            (r, *i, *o, *s, *p, *f)
        }
        [r, DexValue::Int(i), DexValue::Int(o), DexValue::Int(s), DexValue::Long(p), DexValue::Long(_), DexValue::Int(f)] => {
            (r, *i, *o, *s, *p, *f)
        }
        _ => return Ok(None),
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_codecs.get_mut(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if entry.state != MediaCodecState::Executing || entry.input_eos {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let Ok(input_slot) = usize::try_from(index) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    if !entry.dequeued_input_slots.contains(&input_slot) {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let Some(in_val) = entry.input_buffers.get(input_slot).cloned() else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    if offset < 0 || size < 0 {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let copy_offset = offset as usize;
    let copy_size = size as usize;
    let in_key = call.value_identity_key(&in_val);
    let bytes = {
        let nio = call.vm().framework().nio.borrow();
        let Some(src) = nio.buffers.get(&in_key) else {
            drop(nio);
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        let Some(rel_end) = copy_offset.checked_add(copy_size) else {
            drop(nio);
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalArgumentException;"),
            )));
        };
        if rel_end > src.capacity {
            drop(nio);
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalArgumentException;"),
            )));
        }
        let data = src.storage.borrow();
        let start = src.byte_offset + copy_offset;
        let end = src.byte_offset + rel_end;
        data[start..end].to_vec()
    };
    entry.dequeued_input_slots.remove(&input_slot);
    if let Some(worker) = entry.video.as_ref().and_then(|video| video.worker.as_ref()) {
        let end_of_stream = (flags & BUFFER_FLAG_END_OF_STREAM) != 0;
        worker.queue(VideoInput {
            slot: input_slot,
            bytes,
            pts_us: pts,
            end_of_stream,
            codec_config: (flags & BUFFER_FLAG_CODEC_CONFIG) != 0,
        });
        entry.input_eos = end_of_stream;
        return Ok(Some(DexExecutionResult::Void));
    }
    if !entry.free_input_slots.contains(&input_slot) {
        entry.free_input_slots.push_back(input_slot);
    }

    let mut decoded_format_update: Option<(String, u32, u16)> = None;
    if entry.is_encoder {
        let Some(encoder) = entry.encoder.as_mut() else {
            entry.state = MediaCodecState::Error;
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Landroid/media/MediaCodec$CodecException;",
                "encoder instance unavailable",
            )));
        };
        if !bytes.is_empty() {
            match encoder.push_pcm_s16(&bytes, pts) {
                Ok(packets) => {
                    for pkt in packets {
                        entry.last_pts_us = pkt.pts_us;
                        entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                            bytes: pkt.bytes,
                            presentation_time_us: pkt.pts_us,
                            flags: if pkt.is_keyframe {
                                BUFFER_FLAG_KEY_FRAME
                            } else {
                                0
                            },
                            frame: None,
                        });
                    }
                }
                Err(err) => {
                    entry.state = MediaCodecState::Error;
                    drop(audio);
                    return Ok(Some(throw_exception(
                        call,
                        "Landroid/media/MediaCodec$CodecException;",
                        &format!("AAC encode failed: {err}"),
                    )));
                }
            }
        }
        if (flags & BUFFER_FLAG_END_OF_STREAM) != 0 {
            entry.input_eos = true;
            match encoder.flush() {
                Ok(packets) => {
                    for pkt in packets {
                        entry.last_pts_us = pkt.pts_us;
                        entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                            bytes: pkt.bytes,
                            presentation_time_us: pkt.pts_us,
                            flags: if pkt.is_keyframe {
                                BUFFER_FLAG_KEY_FRAME
                            } else {
                                0
                            },
                            frame: None,
                        });
                    }
                }
                Err(err) => {
                    entry.state = MediaCodecState::Error;
                    drop(audio);
                    return Ok(Some(throw_exception(
                        call,
                        "Landroid/media/MediaCodec$CodecException;",
                        &format!("AAC flush failed: {err}"),
                    )));
                }
            }
            entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                bytes: Vec::new(),
                presentation_time_us: entry.last_pts_us,
                flags: BUFFER_FLAG_END_OF_STREAM,
                frame: None,
            });
        }
    } else {
        if (flags & BUFFER_FLAG_CODEC_CONFIG) != 0 && !bytes.is_empty() {
            if let Some(cfg) = entry.decoder_config.as_mut() {
                cfg.csd0 = bytes.clone();
                match AudioDecoder::new(cfg) {
                    Ok(dec) => entry.decoder = Some(dec),
                    Err(err) => {
                        entry.state = MediaCodecState::Error;
                        drop(audio);
                        return Ok(Some(throw_exception(
                            call,
                            "Landroid/media/MediaCodec$CodecException;",
                            &format!("audio decoder csd-0 re-init failed: {err}"),
                        )));
                    }
                }
            }
        } else if !bytes.is_empty() {
            let Some(decoder) = entry.decoder.as_mut() else {
                entry.state = MediaCodecState::Error;
                drop(audio);
                return Ok(Some(throw_exception(
                    call,
                    "Landroid/media/MediaCodec$CodecException;",
                    "decoder instance unavailable",
                )));
            };
            match decoder.decode_packet(&bytes, pts) {
                Ok(frames) => {
                    let mut updated_rate_ch: Option<(u32, u16)> = None;
                    for frame in frames {
                        entry.last_pts_us = frame.pts_us;
                        if frame.sample_rate > 0 && frame.channels > 0 {
                            updated_rate_ch = Some((frame.sample_rate, frame.channels));
                        }
                        entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                            bytes: frame.bytes,
                            presentation_time_us: frame.pts_us,
                            flags: 0,
                            frame: None,
                        });
                    }
                    if let (Some((rate, ch)), Some(out_fmt)) =
                        (updated_rate_ch, entry.output_format.clone())
                    {
                        decoded_format_update = Some((call.value_identity_key(&out_fmt), rate, ch));
                    }
                }
                Err(err) => {
                    entry.state = MediaCodecState::Error;
                    drop(audio);
                    return Ok(Some(throw_exception(
                        call,
                        "Landroid/media/MediaCodec$CodecException;",
                        &format!("audio decode failed: {err}"),
                    )));
                }
            }
        }
        if (flags & BUFFER_FLAG_END_OF_STREAM) != 0 {
            entry.input_eos = true;
            if let Some(decoder) = entry.decoder.as_mut() {
                match decoder.flush_eos() {
                    Ok(frames) => {
                        for frame in frames {
                            entry.last_pts_us = frame.pts_us;
                            entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                                bytes: frame.bytes,
                                presentation_time_us: frame.pts_us,
                                flags: 0,
                                frame: None,
                            });
                        }
                    }
                    Err(err) => {
                        entry.state = MediaCodecState::Error;
                        drop(audio);
                        return Ok(Some(throw_exception(
                            call,
                            "Landroid/media/MediaCodec$CodecException;",
                            &format!("audio decoder flush failed: {err}"),
                        )));
                    }
                }
            }
            entry.queued_outputs.push_back(MediaCodecQueuedOutput {
                bytes: Vec::new(),
                presentation_time_us: entry.last_pts_us,
                flags: BUFFER_FLAG_END_OF_STREAM,
                frame: None,
            });
        }
    }
    if let Some((out_fmt_key, rate, ch)) = decoded_format_update {
        if let Some(map) = audio.media_formats.get_mut(&out_fmt_key) {
            map.insert("sample-rate".to_owned(), DexValue::Int(rate as i32));
            map.insert("channel-count".to_owned(), DexValue::Int(i32::from(ch)));
        }
    }
    drop(audio);
    deliver_codec_events(call.vm(), &key);
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn buffer_info_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

pub(crate) fn fill_output_buffer(vm: &dyn FrameworkVm, buffer: &DexValue, bytes: &[u8]) -> i32 {
    let mut nio = vm.framework().nio.borrow_mut();
    let Some(target) = nio.buffers.get_mut(&map_identity_key(buffer)) else {
        return 0;
    };
    let end = target.byte_offset.saturating_add(bytes.len());
    let mut data = target.storage.borrow_mut();
    if data.len() < end {
        data.resize(end, 0);
        target.capacity = bytes.len();
    }
    data[target.byte_offset..end].copy_from_slice(bytes);
    target.position = 0;
    target.limit = bytes.len();
    bytes.len() as i32
}

// cite: frameworks-base MediaCodec.java#dequeueOutputBuffer
fn codec_dequeue_output_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(info)) = (args.first(), args.get(1)) else {
        return Ok(None);
    };
    if matches!(info, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/NullPointerException;",
            "BufferInfo must not be null",
        )));
    }
    let key = call.value_identity_key(receiver);
    let info = info.clone();
    let dequeued = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_codecs.get_mut(&key) else {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        if entry.state != MediaCodecState::Executing {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        if !entry.output_format_emitted {
            entry.output_format_emitted = true;
            return Ok(Some(DexExecutionResult::Int(INFO_OUTPUT_FORMAT_CHANGED)));
        }
        if entry.queued_outputs.is_empty() {
            return Ok(Some(DexExecutionResult::Int(INFO_TRY_AGAIN_LATER)));
        }
        let Some(out_slot) = entry.free_output_slots.pop_front() else {
            return Ok(Some(DexExecutionResult::Int(INFO_TRY_AGAIN_LATER)));
        };
        entry.dequeued_output_slots.insert(out_slot);
        let frame = entry.queued_outputs.pop_front().unwrap();
        let out_buf = entry.output_buffers.get(out_slot).cloned();
        (out_slot, out_buf, frame)
    };
    let (out_slot, out_buf, frame) = dequeued;
    let written = out_buf.map_or(0, |buffer| {
        fill_output_buffer(call.vm(), &buffer, &frame.bytes)
    });
    call.write_field(&info, &buffer_info_field("offset", "I"), DexValue::Int(0));
    call.write_field(
        &info,
        &buffer_info_field("size", "I"),
        DexValue::Int(written),
    );
    call.write_field(
        &info,
        &buffer_info_field("presentationTimeUs", "J"),
        DexValue::Long(frame.presentation_time_us),
    );
    call.write_field(
        &info,
        &buffer_info_field("flags", "I"),
        DexValue::Int(frame.flags),
    );
    Ok(Some(DexExecutionResult::Int(out_slot as i32)))
}

// cite: frameworks-base MediaCodec.java#getOutputBuffer
fn codec_get_output_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let audio = call.vm().framework().audio.borrow();
    let Some(entry) = audio.media_codecs.get(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if entry.state != MediaCodecState::Executing {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let buf = usize::try_from(*index)
        .ok()
        .filter(|idx| entry.video.is_none() && entry.dequeued_output_slots.contains(idx))
        .and_then(|i| entry.output_buffers.get(i))
        .cloned()
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(buf)))
}

// cite: frameworks-base MediaCodec.java#getOutputBuffers
fn codec_get_output_buffers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let buffers = {
        let audio = call.vm().framework().audio.borrow();
        let Some(entry) = audio.media_codecs.get(&key) else {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        if entry.state != MediaCodecState::Executing {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        entry.output_buffers.clone()
    };
    let arr = call
        .vm()
        .allocate_filled_array("[Ljava/nio/ByteBuffer;".to_owned(), buffers);
    Ok(Some(DexExecutionResult::Value(arr)))
}

// cite: frameworks-base MediaCodec.java#getOutputFormat
fn codec_get_output_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let audio = call.vm().framework().audio.borrow();
    let Some(entry) = audio.media_codecs.get(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if entry.state != MediaCodecState::Executing {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let format = entry
        .output_format
        .clone()
        .or_else(|| entry.format.clone())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(format)))
}

// cite: frameworks-base MediaCodec.java#releaseOutputBuffer
fn codec_release_output_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(index), how @ ..]) = call.args() else {
        return Ok(None);
    };
    let (render, render_time_nanos) = match how {
        [DexValue::Int(render)] => (*render != 0, None),
        [DexValue::Long(time), ..] => (true, Some(*time)),
        _ => return Ok(None),
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_codecs.get_mut(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if entry.state != MediaCodecState::Executing {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let view_key = match entry.video.as_ref().map(|video| &video.target) {
        Some(SurfaceTarget::Texture) if render => return Ok(None),
        Some(SurfaceTarget::View(view_key)) if render => Some(view_key.clone()),
        _ => None,
    };
    let Ok(slot) = usize::try_from(*index) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    if slot >= entry.output_buffers.len() || !entry.dequeued_output_slots.remove(&slot) {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    if !entry.free_output_slots.contains(&slot) {
        entry.free_output_slots.push_back(slot);
    }
    let scaling = entry.video_scaling;
    let released = entry
        .video
        .as_mut()
        .and_then(|video| video.held_frames.remove(&slot));
    drop(audio);
    if let (Some(view_key), Some(frame)) = (view_key, released) {
        present(call.vm(), &view_key, frame, scaling, render_time_nanos);
    }
    deliver_codec_events(call.vm(), &key);
    Ok(Some(DexExecutionResult::Void))
}

fn no_log_session(_context: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(
        "Landroid/media/metrics/LogSessionId;:none".into(),
    ))
}

// cite: frameworks-base MediaCodec.java#setOutputSurface, mHasSurface
fn codec_set_output_surface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, surface]) = call.args() else {
        return Ok(None);
    };
    let Some(target) = surface_target(call.vm(), surface) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let replaced = call
        .audio_mut()
        .media_codecs
        .get_mut(&key)
        .and_then(|entry| entry.video.as_mut())
        .map(|video| video.target = target);
    Ok(Some(match replaced {
        Some(()) => DexExecutionResult::Void,
        None => throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "codec was not configured for an output surface",
        ),
    }))
}

// cite: frameworks-base MediaCodec.java#createByCodecName
fn codec_create_by_codec_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(name) = call.arg(0).and_then(|name| call.vm().string_text(name)) else {
        return Ok(None);
    };
    let Some(codec) = available_codecs().find(|codec| codec.name == name) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            &format!("unknown codec: {name}"),
        )));
    };
    Ok(Some(DexExecutionResult::Value(allocate_codec_entry(
        call,
        codec.mime.to_owned(),
        codec.is_encoder,
    ))))
}

// cite: frameworks-base MediaCodec.java#PARAMETER_KEY_VIDEO_BITRATE, PARAMETER_KEY_SUSPEND, PARAMETER_KEY_SUSPEND_TIME, PARAMETER_KEY_OFFSET_TIME, PARAMETER_KEY_REQUEST_SYNC_FRAME, PARAMETER_KEY_HDR10_PLUS_INFO, PARAMETER_KEY_LOW_LATENCY, PARAMETER_KEY_TUNNEL_PEEK
// cite: frameworks-base MediaFormat.java#KEY_AUDIO_SESSION_ID, KEY_HDR10_PLUS_INFO, KEY_LOW_LATENCY
const UNSUPPORTED_PARAMETERS: &[&str] = &[
    "video-bitrate",
    "drop-input-frames",
    "drop-start-time-us",
    "time-offset-us",
    "request-sync",
    "hdr10-plus-info",
    "low-latency",
    "tunnel-peek",
    "audio-session-id",
];

// cite: frameworks-base MediaCodec.java#setParameters
fn codec_set_parameters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, parameters]) = call.args() else {
        return Ok(None);
    };
    let bundle = map_identity_key(parameters);
    let collections = call.vm().framework().collections.borrow();
    let unsupported = UNSUPPORTED_PARAMETERS.iter().any(|key| {
        collections
            .bundle_entries
            .contains_key(&(bundle.clone(), (*key).to_owned()))
    });
    Ok((!unsupported).then_some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#setVideoScalingMode, VIDEO_SCALING_MODE_SCALE_TO_FIT, VIDEO_SCALING_MODE_SCALE_TO_FIT_WITH_CROPPING
fn codec_set_video_scaling_mode(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    let scaling = match mode {
        1 => VideoScaling::Fit,
        2 => VideoScaling::Crop,
        _ => {
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalArgumentException;"),
            )))
        }
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio_mut().media_codecs.get_mut(&key) {
        entry.video_scaling = scaling;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaFormat.java#KEY_MIME, KEY_WIDTH, KEY_HEIGHT, KEY_MAX_INPUT_SIZE
fn configure_video(
    call: &mut FrameworkCall<'_>,
    key: &str,
    codec: VideoCodec,
    format: DexValue,
    values: &HashMap<String, DexValue>,
    surface: &DexValue,
) -> Result<Option<DexExecutionResult>> {
    let Some(target) = surface_target(call.vm(), surface) else {
        return Ok(None);
    };
    let positive = |name: &str| match values.get(name) {
        Some(DexValue::Int(value)) if *value > 0 => Some(*value as usize),
        _ => None,
    };
    let (Some(width), Some(height)) = (positive("width"), positive("height")) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing valid KEY_WIDTH or KEY_HEIGHT",
        )));
    };
    let csd = ["csd-0", "csd-1", "csd-2"]
        .iter()
        .filter_map(|name| values.get(*name))
        .flat_map(|buffer| read_byte_buffer_bytes(call, buffer))
        .collect();
    let capacity = positive("max-input-size")
        .unwrap_or(width * height * 3 / 4)
        .clamp(CODEC_DEFAULT_BUFFER_CAPACITY, CODEC_MAX_BUFFER_CAPACITY);
    let input_buffers = {
        let mut audio = call.audio_mut();
        let Some(entry) = audio
            .media_codecs
            .get_mut(key)
            .filter(|entry| entry.state == MediaCodecState::Uninitialized)
        else {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                "configure requires Uninitialized state",
            )));
        };
        if entry.callback.is_none() {
            return Ok(None);
        }
        entry.format = Some(format);
        entry.output_format = None;
        entry.buffer_capacity = capacity;
        entry.video = Some(VideoCodecSession {
            codec,
            csd,
            target,
            worker: None,
            output_size: None,
            held_frames: HashMap::new(),
        });
        entry.state = MediaCodecState::Configured;
        entry.input_buffers.clone()
    };
    for buffer in &input_buffers {
        resize_codec_byte_buffer(call, buffer, capacity);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn start_video(call: &mut FrameworkCall<'_>, key: &str) -> Option<DexExecutionResult> {
    let started = {
        let mut audio = call.audio_mut();
        let entry = audio
            .media_codecs
            .get_mut(key)
            .filter(|entry| entry.state == MediaCodecState::Configured)?;
        let video = entry.video.as_mut()?;
        let started = VideoWorker::start(video.codec, &video.csd);
        entry.state = match &started {
            Ok(_) => MediaCodecState::Executing,
            Err(_) => MediaCodecState::Error,
        };
        started.map(|worker| video.worker = Some(worker))
    };
    Some(match started {
        Ok(()) => {
            deliver_codec_events(call.vm(), key);
            DexExecutionResult::Void
        }
        Err(error) => throw_exception(
            call,
            "Landroid/media/MediaCodec$CodecException;",
            &format!("video decoder initialization failed: {error}"),
        ),
    })
}

// cite: frameworks-base MediaCodec.java#flush, start
fn resume_after_flush(call: &mut FrameworkCall<'_>, key: &str) -> bool {
    let resumed = call
        .audio_mut()
        .media_codecs
        .get_mut(key)
        .filter(|entry| entry.state == MediaCodecState::Flushed)
        .map(|entry| entry.state = MediaCodecState::Executing)
        .is_some();
    if resumed {
        deliver_codec_events(call.vm(), key);
    }
    resumed
}

fn create_loudness_controller(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object("Landroid/media/LoudnessCodecController;"),
    )))
}
