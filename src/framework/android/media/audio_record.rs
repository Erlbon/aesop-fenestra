use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::audio::AudioCaptureStream;
use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::external_storage::ExternalStorageAccess;
use crate::framework::state::{
    AudioFormatConfig, AudioRecordBuilderConfig, AudioRecordEntry, MediaMuxerEntry,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, InstanceFieldSpec, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};
use crate::media::{MediaMuxerWriter, MuxerTrackConfig};

const MAIN_GUEST_THREAD_REF: &str = "Ljava/lang/Thread;:main";
const BUFFER_FLAG_KEY_FRAME: i32 = 1;
const BUFFER_FLAG_CODEC_CONFIG: i32 = 2;
const MUXER_OUTPUT_MPEG_4: i32 = 0;
const MUXER_OUTPUT_FIRST: i32 = 0;
const MUXER_OUTPUT_LAST: i32 = 4;
const MIMETYPE_AUDIO_AAC: &str = "audio/mp4a-latm";

const STATE_UNINITIALIZED: i32 = 0;
const STATE_INITIALIZED: i32 = 1;
const RECORDSTATE_STOPPED: i32 = 1;
const RECORDSTATE_RECORDING: i32 = 3;
const ERROR_BAD_VALUE: i32 = -2;
const ERROR_INVALID_OPERATION: i32 = -3;
const ERROR_DEAD_OBJECT: i32 = -6;
const READ_BLOCKING: i32 = 0;
const READ_NON_BLOCKING: i32 = 1;
const CHANNEL_IN_MONO: i32 = 16;
const CHANNEL_IN_STEREO: i32 = 12;
const CHANNEL_IN_FRONT_BACK: i32 = 48;
const ENCODING_DEFAULT: i32 = 1;
const ENCODING_PCM_16BIT: i32 = 2;
const ENCODING_PCM_8BIT: i32 = 3;
const ENCODING_PCM_FLOAT: i32 = 4;
const SAMPLE_RATE_UNSPECIFIED: i32 = 0;
const SAMPLE_RATE_DEFAULT: i32 = 44_100;
const SAMPLE_RATE_HZ_MIN: i32 = 4_000;
const SAMPLE_RATE_HZ_MAX: i32 = 192_000;
const AUDIO_SOURCE_DEFAULT: i32 = 0;

// cite: frameworks-base AudioRecord.java#AudioRecord, Builder, getMinBufferSize, startRecording, stop, release, read, getState, getRecordingState, getSampleRate, getChannelCount, getAudioFormat, getChannelConfiguration, getAudioSessionId, getFormat, getBufferSizeInFrames, getAudioSource, registerAudioRecordingCallback, unregisterAudioRecordingCallback, getActiveRecordingConfiguration
// cite: frameworks-base MediaCodec.java#BufferInfo, set
// cite: frameworks-base MediaMuxer.java#MediaMuxer, addTrack, start, writeSampleData, stop, release, setOrientationHint
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioRecord;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "STATE_UNINITIALIZED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_UNINITIALIZED),
            },
            StaticFieldSpec {
                name: "STATE_INITIALIZED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_INITIALIZED),
            },
            StaticFieldSpec {
                name: "RECORDSTATE_STOPPED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(RECORDSTATE_STOPPED),
            },
            StaticFieldSpec {
                name: "RECORDSTATE_RECORDING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(RECORDSTATE_RECORDING),
            },
            StaticFieldSpec {
                name: "SUCCESS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "ERROR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1),
            },
            StaticFieldSpec {
                name: "ERROR_BAD_VALUE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ERROR_BAD_VALUE),
            },
            StaticFieldSpec {
                name: "ERROR_INVALID_OPERATION",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ERROR_INVALID_OPERATION),
            },
            StaticFieldSpec {
                name: "ERROR_DEAD_OBJECT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(ERROR_DEAD_OBJECT),
            },
            StaticFieldSpec {
                name: "READ_BLOCKING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(READ_BLOCKING),
            },
            StaticFieldSpec {
                name: "READ_NON_BLOCKING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(READ_NON_BLOCKING),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getMinBufferSize",
                proto: "(III)I",
                handler: get_min_buffer_size,
            },
            MethodSpec {
                name: "<init>",
                proto: "(IIIII)V",
                handler: init_legacy,
            },
            MethodSpec {
                name: "getState",
                proto: "()I",
                handler: get_state,
            },
            MethodSpec {
                name: "getRecordingState",
                proto: "()I",
                handler: get_recording_state,
            },
            MethodSpec {
                name: "getSampleRate",
                proto: "()I",
                handler: get_sample_rate,
            },
            MethodSpec {
                name: "getChannelCount",
                proto: "()I",
                handler: get_channel_count,
            },
            MethodSpec {
                name: "getAudioFormat",
                proto: "()I",
                handler: get_audio_format,
            },
            MethodSpec {
                name: "getChannelConfiguration",
                proto: "()I",
                handler: get_channel_configuration,
            },
            MethodSpec {
                name: "getAudioSessionId",
                proto: "()I",
                handler: get_audio_session_id,
            },
            MethodSpec {
                name: "getFormat",
                proto: "()Landroid/media/AudioFormat;",
                handler: get_format,
            },
            MethodSpec {
                name: "getBufferSizeInFrames",
                proto: "()I",
                handler: get_buffer_size_in_frames,
            },
            MethodSpec {
                name: "getAudioSource",
                proto: "()I",
                handler: get_audio_source,
            },
            MethodSpec {
                name: "startRecording",
                proto: "()V",
                handler: start_recording,
            },
            MethodSpec {
                name: "stop",
                proto: "()V",
                handler: stop_recording,
            },
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: release_record,
            },
            MethodSpec {
                name: "read",
                proto: "([BII)I",
                handler: read_bytes,
            },
            MethodSpec {
                name: "read",
                proto: "([BIII)I",
                handler: read_bytes,
            },
            MethodSpec {
                name: "read",
                proto: "([SII)I",
                handler: read_shorts,
            },
            MethodSpec {
                name: "read",
                proto: "([SIII)I",
                handler: read_shorts,
            },
            MethodSpec {
                name: "read",
                proto: "([FIII)I",
                handler: read_floats,
            },
            MethodSpec {
                name: "read",
                proto: "(Ljava/nio/ByteBuffer;I)I",
                handler: read_byte_buffer,
            },
            MethodSpec {
                name: "read",
                proto: "(Ljava/nio/ByteBuffer;II)I",
                handler: read_byte_buffer,
            },
            // cite: frameworks-base AudioRecord.java#registerAudioRecordingCallback, unregisterAudioRecordingCallback, getActiveRecordingConfiguration
            MethodSpec {
                name: "registerAudioRecordingCallback",
                proto: "(Ljava/util/concurrent/Executor;Landroid/media/AudioManager$AudioRecordingCallback;)V",
                handler: register_recording_callback,
            },
            MethodSpec {
                name: "unregisterAudioRecordingCallback",
                proto: "(Landroid/media/AudioManager$AudioRecordingCallback;)V",
                handler: unregister_recording_callback,
            },
            MethodSpec {
                name: "getActiveRecordingConfiguration",
                proto: "()Landroid/media/AudioRecordingConfiguration;",
                handler: get_active_recording_configuration,
            },
        ],
    },
    // cite: frameworks-base AudioRecord.java#Builder, setAudioSource, setAudioFormat, setBufferSizeInBytes, build
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioRecord$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: record_builder_init,
            },
            MethodSpec {
                name: "setAudioSource",
                proto: "(I)Landroid/media/AudioRecord$Builder;",
                handler: record_builder_set_source,
            },
            MethodSpec {
                name: "setAudioFormat",
                proto: "(Landroid/media/AudioFormat;)Landroid/media/AudioRecord$Builder;",
                handler: record_builder_set_format,
            },
            MethodSpec {
                name: "setBufferSizeInBytes",
                proto: "(I)Landroid/media/AudioRecord$Builder;",
                handler: record_builder_set_buffer_size,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/media/AudioRecord;",
                handler: record_builder_build,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioRecordingConfiguration;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaCodec$BufferInfo;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            InstanceFieldSpec {
                name: "offset",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "size",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "presentationTimeUs",
                type_descriptor: "J",
                default: default_long_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "flags",
                type_descriptor: "I",
                default: default_int_zero,
                writable: true,
            },
        ],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: buffer_info_init,
            },
            MethodSpec {
                name: "set",
                proto: "(IIJI)V",
                handler: buffer_info_set,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaMuxer;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base MediaMuxer.java#MediaMuxer, addTrack, start, writeSampleData, stop, release, setOrientationHint
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;I)V",
                handler: muxer_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/FileDescriptor;I)V",
                handler: muxer_init_fd,
            },
            MethodSpec {
                name: "setOrientationHint",
                proto: "(I)V",
                handler: muxer_set_orientation_hint,
            },
            MethodSpec {
                name: "addTrack",
                proto: "(Landroid/media/MediaFormat;)I",
                handler: muxer_add_track,
            },
            MethodSpec {
                name: "start",
                proto: "()V",
                handler: muxer_start,
            },
            MethodSpec {
                name: "writeSampleData",
                proto: "(ILjava/nio/ByteBuffer;Landroid/media/MediaCodec$BufferInfo;)V",
                handler: muxer_write_sample_data,
            },
            MethodSpec {
                name: "stop",
                proto: "()V",
                handler: muxer_stop,
            },
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: muxer_release,
            },
        ],
    },
    // cite: frameworks-base MediaMuxer.java#OutputFormat, MUXER_OUTPUT_MPEG_4, MUXER_OUTPUT_WEBM, MUXER_OUTPUT_3GPP, MUXER_OUTPUT_HEIF, MUXER_OUTPUT_OGG
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaMuxer$OutputFormat;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "MUXER_OUTPUT_MPEG_4",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "MUXER_OUTPUT_WEBM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "MUXER_OUTPUT_3GPP",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "MUXER_OUTPUT_HEIF",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
            StaticFieldSpec {
                name: "MUXER_OUTPUT_OGG",
                type_descriptor: "I",
                value: StaticFieldValue::Int(4),
            },
        ],
        instance_fields: &[],
        methods: &[],
    },
];

fn default_int_zero(
    _ctx: &crate::framework::FrameworkFieldContext<'_>,
    _object: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_long_zero(
    _ctx: &crate::framework::FrameworkFieldContext<'_>,
    _object: &DexValue,
) -> Option<DexValue> {
    Some(DexValue::Long(0))
}

fn throw_exception(
    call: &mut FrameworkCall<'_>,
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

fn record_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: name.to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

fn buffer_info_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

// cite: frameworks-base AudioRecord.java#audioParamCheck, getMinBufferSize
fn normalize_channel_config(channel_config: i32) -> Option<(i32, i32)> {
    match channel_config {
        CHANNEL_IN_MONO | 1 | 2 => Some((CHANNEL_IN_MONO, 1)),
        CHANNEL_IN_STEREO | 3 => Some((CHANNEL_IN_STEREO, 2)),
        CHANNEL_IN_FRONT_BACK => Some((CHANNEL_IN_FRONT_BACK, 2)),
        _ => None,
    }
}

// cite: frameworks-base AudioRecord.java#audioParamCheck
fn normalize_audio_format(audio_format: i32) -> Option<(i32, i32)> {
    match audio_format {
        ENCODING_DEFAULT | ENCODING_PCM_16BIT => Some((ENCODING_PCM_16BIT, 2)),
        ENCODING_PCM_8BIT => Some((ENCODING_PCM_8BIT, 1)),
        ENCODING_PCM_FLOAT => Some((ENCODING_PCM_FLOAT, 4)),
        _ => None,
    }
}

fn compute_min_buffer_size(
    sample_rate: i32,
    channel_config: i32,
    audio_format: i32,
) -> Option<i32> {
    if !(SAMPLE_RATE_HZ_MIN..=SAMPLE_RATE_HZ_MAX).contains(&sample_rate) {
        return None;
    }
    let (_, channels) = normalize_channel_config(channel_config)?;
    let (_, bytes_per_sample) = normalize_audio_format(audio_format)?;
    let frame_size = channels.checked_mul(bytes_per_sample)?;
    let frames = (sample_rate / 10).max(256);
    frames.checked_mul(frame_size)
}

// cite: frameworks-base AudioRecord.java#getMinBufferSize
fn get_min_buffer_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(sample_rate), DexValue::Int(channel_config), DexValue::Int(audio_format)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let size = compute_min_buffer_size(*sample_rate, *channel_config, *audio_format)
        .unwrap_or(ERROR_BAD_VALUE);
    Ok(Some(DexExecutionResult::Int(size)))
}

// cite: frameworks-base AudioRecord.java#AudioRecord, audioParamCheck, audioBuffSizeCheck
fn initialize_audio_record_instance(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    audio_source: i32,
    raw_sample_rate: i32,
    raw_channel_config: i32,
    raw_audio_format: i32,
    buffer_size: i32,
) -> Option<DexExecutionResult> {
    if audio_source < 0 {
        return Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Invalid audio source",
        ));
    }
    let sample_rate = if raw_sample_rate == SAMPLE_RATE_UNSPECIFIED {
        SAMPLE_RATE_DEFAULT
    } else {
        raw_sample_rate
    };
    if !(SAMPLE_RATE_HZ_MIN..=SAMPLE_RATE_HZ_MAX).contains(&sample_rate) {
        return Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Invalid sample rate",
        ));
    }
    let Some((channel_config, channels)) = normalize_channel_config(raw_channel_config) else {
        return Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Unsupported channel configuration",
        ));
    };
    let Some((audio_format, bytes_per_sample)) = normalize_audio_format(raw_audio_format) else {
        return Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Unsupported audio format",
        ));
    };
    let frame_size = channels * bytes_per_sample;
    if buffer_size <= 0 || buffer_size % frame_size != 0 {
        return Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Invalid audio buffer size",
        ));
    }
    let session_id = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .take_audio_session_id();
    call.write_field(
        receiver,
        &record_field("mState"),
        DexValue::Int(STATE_INITIALIZED),
    );
    call.write_field(
        receiver,
        &record_field("mRecordingState"),
        DexValue::Int(RECORDSTATE_STOPPED),
    );
    call.write_field(
        receiver,
        &record_field("mSampleRate"),
        DexValue::Int(sample_rate),
    );
    call.write_field(
        receiver,
        &record_field("mChannelCount"),
        DexValue::Int(channels),
    );
    call.write_field(
        receiver,
        &record_field("mChannelConfiguration"),
        DexValue::Int(channel_config),
    );
    call.write_field(
        receiver,
        &record_field("mAudioFormat"),
        DexValue::Int(audio_format),
    );
    call.write_field(
        receiver,
        &record_field("mSessionId"),
        DexValue::Int(session_id),
    );
    call.write_field(
        receiver,
        &record_field("mRecordSource"),
        DexValue::Int(audio_source),
    );
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .audio_records
        .insert(
            key,
            AudioRecordEntry {
                sample_rate: sample_rate as u32,
                channels: channels as u16,
                encoding: audio_format,
                buffer_size_bytes: buffer_size as usize,
                capture: None,
                waiters: Vec::new(),
                recording_callbacks: Vec::new(),
            },
        );
    None
}

// cite: frameworks-base AudioRecord.java#AudioRecord
fn init_legacy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [receiver, DexValue::Int(source), DexValue::Int(sample_rate), DexValue::Int(channel_config), DexValue::Int(audio_format), DexValue::Int(buffer_size)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let source = *source;
    let sample_rate = *sample_rate;
    let channel_config = *channel_config;
    let audio_format = *audio_format;
    let buffer_size = *buffer_size;
    if let Some(exc) = initialize_audio_record_instance(
        call,
        &receiver,
        source,
        sample_rate,
        channel_config,
        audio_format,
        buffer_size,
    ) {
        return Ok(Some(exc));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#Builder
fn record_builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.audio_mut()
        .audio_record_builders
        .insert(key, AudioRecordBuilderConfig::default());
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#setAudioSource
fn record_builder_set_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(source)]) = call.args() else {
        return Ok(None);
    };
    if *source < 0 {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Invalid audio source",
        )));
    }
    let receiver = receiver.clone();
    let source = *source;
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .audio_record_builders
        .entry(key)
        .or_default()
        .audio_source = source;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base AudioRecord.java#setAudioFormat
fn record_builder_set_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, format]) = call.args() else {
        return Ok(None);
    };
    if matches!(format, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Illegal null AudioFormat argument",
        )));
    }
    let receiver = receiver.clone();
    let fmt_key = call.value_identity_key(format);
    let cfg = call
        .audio()
        .formats
        .get(&fmt_key)
        .copied()
        .unwrap_or_default();
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .audio_record_builders
        .entry(key)
        .or_default()
        .format = Some(cfg);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base AudioRecord.java#setBufferSizeInBytes
fn record_builder_set_buffer_size(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(size)]) = call.args() else {
        return Ok(None);
    };
    if *size <= 0 {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Invalid buffer size",
        )));
    }
    let receiver = receiver.clone();
    let size = *size as usize;
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .audio_record_builders
        .entry(key)
        .or_default()
        .buffer_size_bytes = size;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base AudioRecord.java#build
fn record_builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(builder);
    let cfg = call
        .audio()
        .audio_record_builders
        .get(&key)
        .copied()
        .unwrap_or_default();
    let format = cfg.format.unwrap_or(AudioFormatConfig {
        sample_rate: SAMPLE_RATE_DEFAULT as u32,
        channels: 1,
        encoding: ENCODING_PCM_16BIT,
    });
    let channel_config = if format.channels <= 1 {
        CHANNEL_IN_MONO
    } else {
        CHANNEL_IN_STEREO
    };
    let sample_rate = format.sample_rate as i32;
    let min_size = compute_min_buffer_size(sample_rate, channel_config, format.encoding)
        .unwrap_or(ERROR_BAD_VALUE);
    if min_size <= 0 {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/UnsupportedOperationException;",
            "Cannot create AudioRecord with invalid format",
        )));
    }
    let buffer_size = if cfg.buffer_size_bytes == 0 {
        min_size
    } else {
        cfg.buffer_size_bytes as i32
    };
    let record = call.alloc_object("Landroid/media/AudioRecord;");
    if let Some(exc) = initialize_audio_record_instance(
        call,
        &record,
        cfg.audio_source,
        sample_rate,
        channel_config,
        format.encoding,
        buffer_size,
    ) {
        return Ok(Some(exc));
    }
    Ok(Some(DexExecutionResult::Value(record)))
}

fn read_int_field(call: &FrameworkCall<'_>, name: &str, default: i32) -> Option<i32> {
    let receiver = call.arg(0)?;
    Some(match call.read_field(receiver, &record_field(name)) {
        Some(DexValue::Int(v)) => v,
        _ => default,
    })
}

fn get_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mState", STATE_UNINITIALIZED).map(DexExecutionResult::Int))
}

fn get_recording_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mRecordingState", RECORDSTATE_STOPPED).map(DexExecutionResult::Int))
}

fn get_sample_rate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mSampleRate", SAMPLE_RATE_DEFAULT).map(DexExecutionResult::Int))
}

fn get_channel_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mChannelCount", 1).map(DexExecutionResult::Int))
}

fn get_audio_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mAudioFormat", ENCODING_PCM_16BIT).map(DexExecutionResult::Int))
}

fn get_channel_configuration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mChannelConfiguration", CHANNEL_IN_MONO).map(DexExecutionResult::Int))
}

fn get_audio_session_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mSessionId", 0).map(DexExecutionResult::Int))
}

// cite: frameworks-base AudioRecord.java#getAudioSource
fn get_audio_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_int_field(call, "mRecordSource", AUDIO_SOURCE_DEFAULT).map(DexExecutionResult::Int))
}

// cite: frameworks-base AudioRecord.java#getFormat
fn get_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let cfg = call
        .audio()
        .audio_records
        .get(&key)
        .map(|entry| AudioFormatConfig {
            sample_rate: entry.sample_rate,
            channels: entry.channels,
            encoding: entry.encoding,
        })
        .unwrap_or_default();
    let format = call.alloc_object("Landroid/media/AudioFormat;");
    let fmt_key = call.value_identity_key(&format);
    call.audio_mut().formats.insert(fmt_key, cfg);
    Ok(Some(DexExecutionResult::Value(format)))
}

// cite: frameworks-base AudioRecord.java#getBufferSizeInFrames
fn get_buffer_size_in_frames(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let frames = call
        .audio()
        .audio_records
        .get(&key)
        .map(|entry| {
            let bps = normalize_audio_format(entry.encoding).map_or(2, |(_, b)| b as usize);
            let frame_bytes = (usize::from(entry.channels.max(1)) * bps).max(1);
            (entry.buffer_size_bytes / frame_bytes) as i32
        })
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(frames)))
}

// cite: frameworks-base AudioRecord.java#startRecording
fn start_recording(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let state = match call.read_field(&receiver, &record_field("mState")) {
        Some(DexValue::Int(v)) => v,
        _ => STATE_UNINITIALIZED,
    };
    if state != STATE_INITIALIZED {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let rec_state = match call.read_field(&receiver, &record_field("mRecordingState")) {
        Some(DexValue::Int(v)) => v,
        _ => RECORDSTATE_STOPPED,
    };
    let key = call.value_identity_key(&receiver);
    if rec_state == RECORDSTATE_RECORDING {
        let still_alive = call
            .audio()
            .audio_records
            .get(&key)
            .and_then(|e| e.capture.as_ref())
            .is_some_and(|c| !c.is_dead());
        if still_alive {
            return Ok(Some(DexExecutionResult::Void));
        }
    }
    let sample_rate = match call.read_field(&receiver, &record_field("mSampleRate")) {
        Some(DexValue::Int(v)) if v > 0 => v as u32,
        _ => SAMPLE_RATE_DEFAULT as u32,
    };
    let channels = match call.read_field(&receiver, &record_field("mChannelCount")) {
        Some(DexValue::Int(v)) if v > 0 => v as u16,
        _ => 1,
    };
    let encoding = match call.read_field(&receiver, &record_field("mAudioFormat")) {
        Some(DexValue::Int(v)) => v,
        _ => ENCODING_PCM_16BIT,
    };
    let previous = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        audio
            .audio_records
            .get_mut(&key)
            .and_then(|entry| entry.capture.take())
    };
    if let Some(prev) = previous {
        prev.stop();
    }
    let capture = Arc::new(AudioCaptureStream::start(sample_rate, channels));
    {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let entry = audio
            .audio_records
            .entry(key)
            .or_insert_with(|| AudioRecordEntry {
                sample_rate,
                channels,
                encoding,
                buffer_size_bytes: 0,
                capture: None,
                waiters: Vec::new(),
                recording_callbacks: Vec::new(),
            });
        entry.sample_rate = sample_rate;
        entry.channels = channels;
        entry.encoding = encoding;
        entry.capture = Some(capture);
    }
    call.write_field(
        &receiver,
        &record_field("mRecordingState"),
        DexValue::Int(RECORDSTATE_RECORDING),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#stop
fn stop_recording(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let state = match call.read_field(&receiver, &record_field("mState")) {
        Some(DexValue::Int(v)) => v,
        _ => STATE_UNINITIALIZED,
    };
    if state != STATE_INITIALIZED {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    call.write_field(
        &receiver,
        &record_field("mRecordingState"),
        DexValue::Int(RECORDSTATE_STOPPED),
    );
    let key = call.value_identity_key(&receiver);
    let (capture, waiters) = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        if let Some(entry) = audio.audio_records.get_mut(&key) {
            (entry.capture.take(), std::mem::take(&mut entry.waiters))
        } else {
            (None, Vec::new())
        }
    };
    if let Some(stream) = capture {
        stream.stop();
    }
    for waiter in waiters {
        let _ = call.vm().wake_io_waiter(&waiter);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#release
fn release_record(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(
        &receiver,
        &record_field("mRecordingState"),
        DexValue::Int(RECORDSTATE_STOPPED),
    );
    call.write_field(
        &receiver,
        &record_field("mState"),
        DexValue::Int(STATE_UNINITIALIZED),
    );
    let key = call.value_identity_key(&receiver);
    let removed = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .audio_records
        .remove(&key);
    if let Some(entry) = removed {
        if let Some(stream) = entry.capture {
            stream.stop();
        }
        for waiter in entry.waiters {
            let _ = call.vm().wake_io_waiter(&waiter);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#registerAudioRecordingCallback
fn register_recording_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, executor, callback]) = call.args() else {
        return Ok(None);
    };
    if matches!(executor, DexValue::Null) || matches!(callback, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Illegal null executor or callback",
        )));
    }
    let key = call.value_identity_key(receiver);
    let executor = executor.clone();
    let callback = callback.clone();
    let mut audio = call.audio_mut();
    if let Some(entry) = audio.audio_records.get_mut(&key) {
        let already = entry
            .recording_callbacks
            .iter()
            .any(|(_, cb)| cb == &callback);
        if !already {
            entry.recording_callbacks.push((executor, callback));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#unregisterAudioRecordingCallback
fn unregister_recording_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, callback]) = call.args() else {
        return Ok(None);
    };
    if matches!(callback, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Illegal null callback",
        )));
    }
    let key = call.value_identity_key(receiver);
    let callback = callback.clone();
    let mut audio = call.audio_mut();
    if let Some(entry) = audio.audio_records.get_mut(&key) {
        entry.recording_callbacks.retain(|(_, cb)| cb != &callback);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioRecord.java#getActiveRecordingConfiguration
fn get_active_recording_configuration(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let rec_state = match call.read_field(receiver, &record_field("mRecordingState")) {
        Some(DexValue::Int(v)) => v,
        _ => RECORDSTATE_STOPPED,
    };
    if rec_state != RECORDSTATE_RECORDING {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn read_mode_from_arg(arg: Option<&DexValue>) -> Option<i32> {
    match arg {
        None => Some(READ_BLOCKING),
        Some(DexValue::Int(mode)) if *mode == READ_BLOCKING || *mode == READ_NON_BLOCKING => {
            Some(*mode)
        }
        _ => None,
    }
}

fn current_thread_is_main(thread: &DexValue) -> bool {
    matches!(thread, DexValue::Reference(reference) if reference.as_ref() == MAIN_GUEST_THREAD_REF)
}

enum CaptureReadOutcome {
    Samples(Vec<f32>),
    Park(DexParkedExecution),
    Error(i32),
}

fn take_inflight_read(call: &FrameworkCall<'_>, receiver: &DexValue) -> bool {
    let record_key = call.value_identity_key(receiver);
    let current = call.vm().current_guest_thread();
    let thread_key = call.value_identity_key(&current);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .audio_record_inflight_reads
        .remove(&(record_key, thread_key))
}

// cite: frameworks-base AudioRecord.java#read, READ_BLOCKING, READ_NON_BLOCKING, ERROR_DEAD_OBJECT
fn pull_capture_frames(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    requested_frames: usize,
    read_mode: i32,
) -> CaptureReadOutcome {
    if requested_frames == 0 {
        return CaptureReadOutcome::Samples(Vec::new());
    }
    let key = call.value_identity_key(receiver);
    let capture = call
        .vm()
        .framework()
        .audio
        .borrow()
        .audio_records
        .get(&key)
        .and_then(|entry| entry.capture.clone());
    let Some(capture) = capture else {
        return CaptureReadOutcome::Samples(Vec::new());
    };
    if capture.is_dead() {
        return CaptureReadOutcome::Error(ERROR_DEAD_OBJECT);
    }

    let channels = usize::from(capture.channels());
    let ring_capacity_frames = (capture.sample_rate() as usize * 2).max(4096);
    let min_ready_frames = requested_frames.min(ring_capacity_frames);
    let avail_frames = capture.available_frames();

    let current = call.vm().current_guest_thread();
    if read_mode == READ_BLOCKING && avail_frames < min_ready_frames {
        let wait_nanos = capture.wait_nanos_for_frames(min_ready_frames);
        if !current_thread_is_main(&current) {
            let thread_key = call.value_identity_key(&current);
            {
                let mut audio = call.vm().framework().audio.borrow_mut();
                if let Some(entry) = audio.audio_records.get_mut(&key) {
                    if !entry.waiters.contains(&current) {
                        entry.waiters.push(current);
                    }
                }
                audio
                    .audio_record_inflight_reads
                    .insert((key.clone(), thread_key));
            }
            return CaptureReadOutcome::Park(DexParkedExecution::retry_after_timeout(wait_nanos));
        } else if avail_frames == 0 {
            let sleep_ns = wait_nanos.clamp(1_000_000, 50_000_000);
            std::thread::sleep(Duration::from_nanos(sleep_ns as u64));
        }
    }

    {
        let mut audio = call.vm().framework().audio.borrow_mut();
        if let Some(entry) = audio.audio_records.get_mut(&key) {
            if !entry.waiters.is_empty() {
                entry.waiters.retain(|waiter| waiter != &current);
            }
        }
    }

    let mut samples = vec![0.0f32; requested_frames * channels];
    let read_samples = capture.read_f32(&mut samples);
    samples.truncate(read_samples);
    CaptureReadOutcome::Samples(samples)
}

#[inline]
fn f32_to_pcm16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

#[inline]
fn f32_to_pcm8(sample: f32) -> u8 {
    ((sample.clamp(-1.0, 1.0) * 127.0) + 128.0).round() as u8
}

fn encode_samples_to_bytes(samples: &[f32], audio_format: i32) -> Vec<u8> {
    match audio_format {
        ENCODING_PCM_8BIT => samples.iter().map(|&s| f32_to_pcm8(s)).collect(),
        ENCODING_PCM_FLOAT => {
            let mut out = Vec::with_capacity(samples.len() * 4);
            for &s in samples {
                out.extend_from_slice(&s.to_le_bytes());
            }
            out
        }
        _ => {
            let mut out = Vec::with_capacity(samples.len() * 2);
            for &s in samples {
                out.extend_from_slice(&f32_to_pcm16(s).to_le_bytes());
            }
            out
        }
    }
}

// cite: frameworks-base AudioRecord.java#read
fn read_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(buffer), Some(DexValue::Int(offset)), Some(DexValue::Int(size))) =
        (args.first(), args.get(1), args.get(2), args.get(3))
    else {
        return Ok(None);
    };
    let resuming_inflight = take_inflight_read(call, receiver);
    let init_state = match call.read_field(receiver, &record_field("mState")) {
        Some(DexValue::Int(v)) => v,
        _ => STATE_UNINITIALIZED,
    };
    let audio_format = match call.read_field(receiver, &record_field("mAudioFormat")) {
        Some(DexValue::Int(v)) => v,
        _ => ENCODING_PCM_16BIT,
    };
    if init_state != STATE_INITIALIZED {
        return Ok(Some(DexExecutionResult::Int(if resuming_inflight {
            0
        } else {
            ERROR_INVALID_OPERATION
        })));
    }
    if audio_format == ENCODING_PCM_FLOAT {
        return Ok(Some(DexExecutionResult::Int(ERROR_INVALID_OPERATION)));
    }
    let Some(read_mode) = read_mode_from_arg(args.get(4)) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    if matches!(buffer, DexValue::Null) || *offset < 0 || *size < 0 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let Some(len) = call.vm().array_len(buffer) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    let offset = *offset as usize;
    let count = *size as usize;
    if offset.checked_add(count).is_none_or(|end| end > len) {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let rec_state = match call.read_field(receiver, &record_field("mRecordingState")) {
        Some(DexValue::Int(v)) => v,
        _ => RECORDSTATE_STOPPED,
    };
    if rec_state != RECORDSTATE_RECORDING || count == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let channels = match call.read_field(receiver, &record_field("mChannelCount")) {
        Some(DexValue::Int(v)) if v > 0 => v as usize,
        _ => 1,
    };
    let bps = normalize_audio_format(audio_format).map_or(2, |(_, b)| b as usize);
    let frame_bytes = (channels * bps).max(1);
    let requested_frames = count / frame_bytes;
    let receiver = receiver.clone();
    let buffer = buffer.clone();

    let samples = match pull_capture_frames(call, &receiver, requested_frames, read_mode) {
        CaptureReadOutcome::Park(parked) => return Ok(Some(DexExecutionResult::Parked(parked))),
        CaptureReadOutcome::Error(err) => return Ok(Some(DexExecutionResult::Int(err))),
        CaptureReadOutcome::Samples(samples) => samples,
    };
    let encoded = encode_samples_to_bytes(&samples, audio_format);
    let written = encoded.len().min(count);
    for (i, &byte) in encoded[..written].iter().enumerate() {
        let _ = call.vm().write_array_value(
            &buffer,
            (offset + i) as i32,
            DexValue::Int(i32::from(byte as i8)),
        );
    }
    Ok(Some(DexExecutionResult::Int(written as i32)))
}

// cite: frameworks-base AudioRecord.java#read
fn read_shorts(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(buffer), Some(DexValue::Int(offset)), Some(DexValue::Int(size))) =
        (args.first(), args.get(1), args.get(2), args.get(3))
    else {
        return Ok(None);
    };
    let resuming_inflight = take_inflight_read(call, receiver);
    let init_state = match call.read_field(receiver, &record_field("mState")) {
        Some(DexValue::Int(v)) => v,
        _ => STATE_UNINITIALIZED,
    };
    let audio_format = match call.read_field(receiver, &record_field("mAudioFormat")) {
        Some(DexValue::Int(v)) => v,
        _ => ENCODING_PCM_16BIT,
    };
    if init_state != STATE_INITIALIZED {
        return Ok(Some(DexExecutionResult::Int(if resuming_inflight {
            0
        } else {
            ERROR_INVALID_OPERATION
        })));
    }
    if audio_format == ENCODING_PCM_FLOAT {
        return Ok(Some(DexExecutionResult::Int(ERROR_INVALID_OPERATION)));
    }
    let Some(read_mode) = read_mode_from_arg(args.get(4)) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    if matches!(buffer, DexValue::Null) || *offset < 0 || *size < 0 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let Some(len) = call.vm().array_len(buffer) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    let offset = *offset as usize;
    let count = *size as usize;
    if offset.checked_add(count).is_none_or(|end| end > len) {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let rec_state = match call.read_field(receiver, &record_field("mRecordingState")) {
        Some(DexValue::Int(v)) => v,
        _ => RECORDSTATE_STOPPED,
    };
    if rec_state != RECORDSTATE_RECORDING || count == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let channels = match call.read_field(receiver, &record_field("mChannelCount")) {
        Some(DexValue::Int(v)) if v > 0 => v as usize,
        _ => 1,
    };
    let requested_frames = count / channels;
    let receiver = receiver.clone();
    let buffer = buffer.clone();

    let samples = match pull_capture_frames(call, &receiver, requested_frames, read_mode) {
        CaptureReadOutcome::Park(parked) => return Ok(Some(DexExecutionResult::Parked(parked))),
        CaptureReadOutcome::Error(err) => return Ok(Some(DexExecutionResult::Int(err))),
        CaptureReadOutcome::Samples(samples) => samples,
    };
    let written = samples.len().min(count);
    for (i, &sample) in samples[..written].iter().enumerate() {
        let _ = call.vm().write_array_value(
            &buffer,
            (offset + i) as i32,
            DexValue::Int(i32::from(f32_to_pcm16(sample))),
        );
    }
    Ok(Some(DexExecutionResult::Int(written as i32)))
}

// cite: frameworks-base AudioRecord.java#read
fn read_floats(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(buffer), Some(DexValue::Int(offset)), Some(DexValue::Int(size))) =
        (args.first(), args.get(1), args.get(2), args.get(3))
    else {
        return Ok(None);
    };
    let resuming_inflight = take_inflight_read(call, receiver);
    let init_state = match call.read_field(receiver, &record_field("mState")) {
        Some(DexValue::Int(v)) => v,
        _ => STATE_UNINITIALIZED,
    };
    let audio_format = match call.read_field(receiver, &record_field("mAudioFormat")) {
        Some(DexValue::Int(v)) => v,
        _ => ENCODING_PCM_16BIT,
    };
    if init_state != STATE_INITIALIZED {
        return Ok(Some(DexExecutionResult::Int(if resuming_inflight {
            0
        } else {
            ERROR_INVALID_OPERATION
        })));
    }
    if audio_format != ENCODING_PCM_FLOAT {
        return Ok(Some(DexExecutionResult::Int(ERROR_INVALID_OPERATION)));
    }
    let Some(read_mode) = read_mode_from_arg(args.get(4)) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    if matches!(buffer, DexValue::Null) || *offset < 0 || *size < 0 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let Some(len) = call.vm().array_len(buffer) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    let offset = *offset as usize;
    let count = *size as usize;
    if offset.checked_add(count).is_none_or(|end| end > len) {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let rec_state = match call.read_field(receiver, &record_field("mRecordingState")) {
        Some(DexValue::Int(v)) => v,
        _ => RECORDSTATE_STOPPED,
    };
    if rec_state != RECORDSTATE_RECORDING || count == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    let channels = match call.read_field(receiver, &record_field("mChannelCount")) {
        Some(DexValue::Int(v)) if v > 0 => v as usize,
        _ => 1,
    };
    let requested_frames = count / channels;
    let receiver = receiver.clone();
    let buffer = buffer.clone();

    let samples = match pull_capture_frames(call, &receiver, requested_frames, read_mode) {
        CaptureReadOutcome::Park(parked) => return Ok(Some(DexExecutionResult::Parked(parked))),
        CaptureReadOutcome::Error(err) => return Ok(Some(DexExecutionResult::Int(err))),
        CaptureReadOutcome::Samples(samples) => samples,
    };
    let written = samples.len().min(count);
    for (i, &sample) in samples[..written].iter().enumerate() {
        let _ = call
            .vm()
            .write_array_value(&buffer, (offset + i) as i32, DexValue::Float(sample));
    }
    Ok(Some(DexExecutionResult::Int(written as i32)))
}

// cite: frameworks-base AudioRecord.java#read
fn read_byte_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(buffer), Some(DexValue::Int(size))) =
        (args.first(), args.get(1), args.get(2))
    else {
        return Ok(None);
    };
    let resuming_inflight = take_inflight_read(call, receiver);
    let init_state = match call.read_field(receiver, &record_field("mState")) {
        Some(DexValue::Int(v)) => v,
        _ => STATE_UNINITIALIZED,
    };
    if init_state != STATE_INITIALIZED {
        return Ok(Some(DexExecutionResult::Int(if resuming_inflight {
            0
        } else {
            ERROR_INVALID_OPERATION
        })));
    }
    let Some(read_mode) = read_mode_from_arg(args.get(3)) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    if matches!(buffer, DexValue::Null) || *size < 0 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let rec_state = match call.read_field(receiver, &record_field("mRecordingState")) {
        Some(DexValue::Int(v)) => v,
        _ => RECORDSTATE_STOPPED,
    };
    let count = *size as usize;
    if rec_state != RECORDSTATE_RECORDING || count == 0 {
        return Ok(Some(DexExecutionResult::Int(0)));
    }

    let buf_key = call.value_identity_key(buffer);
    let writable = {
        let nio = call.vm().framework().nio.borrow();
        let Some(nio_buf) = nio.buffers.get(&buf_key) else {
            return Ok(Some(DexExecutionResult::Int(0)));
        };
        if !nio_buf.direct {
            return Ok(Some(DexExecutionResult::Int(0)));
        }
        count.min(nio_buf.remaining())
    };
    let audio_format = match call.read_field(receiver, &record_field("mAudioFormat")) {
        Some(DexValue::Int(v)) => v,
        _ => ENCODING_PCM_16BIT,
    };
    let channels = match call.read_field(receiver, &record_field("mChannelCount")) {
        Some(DexValue::Int(v)) if v > 0 => v as usize,
        _ => 1,
    };
    let bps = normalize_audio_format(audio_format).map_or(2, |(_, b)| b as usize);
    let frame_bytes = (channels * bps).max(1);
    let requested_frames = writable / frame_bytes;
    let receiver = receiver.clone();

    let samples = match pull_capture_frames(call, &receiver, requested_frames, read_mode) {
        CaptureReadOutcome::Park(parked) => return Ok(Some(DexExecutionResult::Parked(parked))),
        CaptureReadOutcome::Error(err) => return Ok(Some(DexExecutionResult::Int(err))),
        CaptureReadOutcome::Samples(samples) => samples,
    };
    let encoded = encode_samples_to_bytes(&samples, audio_format);
    let mut nio = call.vm().framework().nio.borrow_mut();
    let Some(nio_buf) = nio.buffers.get_mut(&buf_key) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let start = nio_buf.byte_offset + nio_buf.position;
    let mut data = nio_buf.storage.borrow_mut();
    let end = start.saturating_add(encoded.len()).min(data.len());
    let written = end.saturating_sub(start);
    data[start..end].copy_from_slice(&encoded[..written]);
    Ok(Some(DexExecutionResult::Int(written as i32)))
}

// cite: frameworks-base MediaCodec.java#BufferInfo
fn buffer_info_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    call.write_field(
        &receiver,
        &buffer_info_field("offset", "I"),
        DexValue::Int(0),
    );
    call.write_field(&receiver, &buffer_info_field("size", "I"), DexValue::Int(0));
    call.write_field(
        &receiver,
        &buffer_info_field("presentationTimeUs", "J"),
        DexValue::Long(0),
    );
    call.write_field(
        &receiver,
        &buffer_info_field("flags", "I"),
        DexValue::Int(0),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaCodec.java#BufferInfo, set
fn buffer_info_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, offset, size, pts, flags) = match args {
        [r, DexValue::Int(o), DexValue::Int(s), DexValue::Long(p), DexValue::Int(f)] => {
            (r.clone(), *o, *s, *p, *f)
        }
        [r, DexValue::Int(o), DexValue::Int(s), DexValue::Long(p), DexValue::Long(_), DexValue::Int(f)] => {
            (r.clone(), *o, *s, *p, *f)
        }
        _ => return Ok(None),
    };
    call.write_field(
        &receiver,
        &buffer_info_field("offset", "I"),
        DexValue::Int(offset),
    );
    call.write_field(
        &receiver,
        &buffer_info_field("size", "I"),
        DexValue::Int(size),
    );
    call.write_field(
        &receiver,
        &buffer_info_field("presentationTimeUs", "J"),
        DexValue::Long(pts),
    );
    call.write_field(
        &receiver,
        &buffer_info_field("flags", "I"),
        DexValue::Int(flags),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn create_muxer_for_guest_path(
    call: &mut FrameworkCall<'_>,
    receiver: &DexValue,
    guest_path: &str,
    format: i32,
) -> Result<Option<DexExecutionResult>> {
    if !(MUXER_OUTPUT_FIRST..=MUXER_OUTPUT_LAST).contains(&format) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format is invalid",
        )));
    }
    if format != MUXER_OUTPUT_MPEG_4 {
        return Ok(None);
    }
    let Some(fs) = call.vm().guest_filesystem() else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/io/IOException;",
            "guest filesystem unavailable",
        )));
    };
    let resolved = match fs.resolve(
        guest_path,
        ExternalStorageAccess::Write,
        call.vm().external_storage_policy(),
    ) {
        Ok(resolved) => resolved,
        Err(_) => {
            return Ok(Some(throw_exception(
                call,
                "Ljava/io/IOException;",
                "failed to resolve muxer output path",
            )));
        }
    };
    let file = match resolved.open_truncate() {
        Ok(file) => file,
        Err(_) => {
            return Ok(Some(throw_exception(
                call,
                "Ljava/io/IOException;",
                "failed to open muxer output file",
            )));
        }
    };
    let writer = match MediaMuxerWriter::create_mp4(file) {
        Ok(writer) => writer,
        Err(err) => {
            return Ok(Some(throw_exception(
                call,
                "Ljava/io/IOException;",
                &format!("failed to create MP4 muxer: {err}"),
            )));
        }
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_muxers
        .insert(
            key,
            MediaMuxerEntry {
                writer: Some(writer),
                orientation_hint: 0,
                started: false,
                stopped: false,
                track_count: 0,
                sample_count: 0,
            },
        );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaMuxer.java#MediaMuxer, MUXER_OUTPUT_FIRST, MUXER_OUTPUT_LAST
fn muxer_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, path_arg, DexValue::Int(format)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let format = *format;
    let Some(guest_path) = call.vm().string_text(path_arg) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "path must not be null",
        )));
    };
    create_muxer_for_guest_path(call, &receiver, &guest_path, format)
}

// cite: frameworks-base MediaMuxer.java#MediaMuxer
fn muxer_init_fd(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, fd_arg, DexValue::Int(format)]) = call.args() else {
        return Ok(None);
    };
    if matches!(fd_arg, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "fd must not be null",
        )));
    }
    let receiver = receiver.clone();
    let format = *format;
    let fd_key = call.value_identity_key(fd_arg);
    let Some(guest_path) = call.resources().writable_fd_paths.get(&fd_key).cloned() else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/io/IOException;",
            "FileDescriptor is not writable",
        )));
    };
    create_muxer_for_guest_path(call, &receiver, &guest_path, format)
}

// cite: frameworks-base MediaMuxer.java#setOrientationHint
fn muxer_set_orientation_hint(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(degrees)]) = call.args() else {
        return Ok(None);
    };
    let degrees = *degrees;
    if !matches!(degrees, 0 | 90 | 180 | 270) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "Unsupported angle",
        )));
    }
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_muxers.get_mut(&key) else {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "Muxer already released",
        )));
    };
    if entry.started {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "Can't set rotation degrees due to wrong state",
        )));
    }
    entry.orientation_hint = degrees;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaMuxer.java#addTrack
fn muxer_add_track(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, format_arg]) = call.args() else {
        return Ok(None);
    };
    if matches!(format_arg, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format must not be null",
        )));
    }
    let key = call.value_identity_key(receiver);
    let fmt_key = call.value_identity_key(format_arg);
    let Some(fmt_map) = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_formats
        .get(&fmt_key)
        .cloned()
    else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "invalid MediaFormat",
        )));
    };
    let Some(mime) = fmt_map.get("mime").and_then(|v| call.vm().string_text(v)) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing KEY_MIME",
        )));
    };
    if !mime.eq_ignore_ascii_case(MIMETYPE_AUDIO_AAC) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            &format!("unsupported track MIME: {mime}"),
        )));
    }
    let Some(sample_rate) = fmt_map.get("sample-rate").and_then(|v| match v {
        DexValue::Int(i) if *i > 0 => Some(*i as u32),
        _ => None,
    }) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing valid KEY_SAMPLE_RATE",
        )));
    };
    let Some(channels) = fmt_map.get("channel-count").and_then(|v| match v {
        DexValue::Int(i) if (1..=2).contains(i) => Some(*i as u16),
        _ => None,
    }) else {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "format missing valid KEY_CHANNEL_COUNT",
        )));
    };
    let bit_rate = fmt_map
        .get("bitrate")
        .and_then(|v| match v {
            DexValue::Int(i) if *i > 0 => Some(*i as u32),
            _ => None,
        })
        .unwrap_or(128_000);
    let csd0 = fmt_map
        .get("csd-0")
        .and_then(|buf_val| {
            let buf_key = call.value_identity_key(buf_val);
            call.vm()
                .framework()
                .nio
                .borrow()
                .buffers
                .get(&buf_key)
                .map(|nio_buf| {
                    let data = nio_buf.storage.borrow();
                    let start = nio_buf
                        .byte_offset
                        .saturating_add(nio_buf.position)
                        .min(data.len());
                    let end = nio_buf
                        .byte_offset
                        .saturating_add(nio_buf.limit)
                        .min(data.len());
                    if start <= end {
                        data[start..end].to_vec()
                    } else {
                        Vec::new()
                    }
                })
        })
        .unwrap_or_default();

    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_muxers.get_mut(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if entry.started || entry.stopped {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let Some(writer) = entry.writer.as_mut() else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    let cfg = MuxerTrackConfig {
        sample_rate,
        channels,
        bit_rate,
        csd0,
    };
    let track_index = match writer.add_audio_track(&cfg) {
        Ok(idx) => {
            entry.track_count = entry.track_count.max(idx + 1);
            idx
        }
        Err(err) => {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalStateException;",
                &format!("MediaMuxer addTrack failed: {err}"),
            )));
        }
    };
    Ok(Some(DexExecutionResult::Int(track_index)))
}

// cite: frameworks-base MediaMuxer.java#start
fn muxer_start(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_muxers.get_mut(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if entry.started || entry.stopped || entry.track_count <= 0 {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    let Some(writer) = entry.writer.as_mut() else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if let Err(err) = writer.start() {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            &format!("MediaMuxer start failed: {err}"),
        )));
    }
    entry.started = true;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaMuxer.java#writeSampleData
fn muxer_write_sample_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(track_index), byte_buf, buffer_info]) = call.args() else {
        return Ok(None);
    };
    if matches!(byte_buf, DexValue::Null) || matches!(buffer_info, DexValue::Null) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "byteBuf and bufferInfo must not be null",
        )));
    }
    let track_index = *track_index;
    let offset = match call.read_field(buffer_info, &buffer_info_field("offset", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    let size = match call.read_field(buffer_info, &buffer_info_field("size", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    let pts_us = match call.read_field(buffer_info, &buffer_info_field("presentationTimeUs", "J")) {
        Some(DexValue::Long(v)) => v,
        _ => 0,
    };
    let flags = match call.read_field(buffer_info, &buffer_info_field("flags", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => 0,
    };
    if offset < 0 || size < 0 {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "bufferInfo offset and size must be non-negative",
        )));
    }
    let key = call.value_identity_key(receiver);
    {
        let audio = call.vm().framework().audio.borrow();
        let Some(entry) = audio.media_muxers.get(&key) else {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        };
        if !entry.started || entry.stopped {
            drop(audio);
            return Ok(Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )));
        }
        if track_index < 0 || track_index >= entry.track_count {
            drop(audio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "trackIndex is invalid",
            )));
        }
    }
    let buf_key = call.value_identity_key(byte_buf);
    let bytes = {
        let nio = call.vm().framework().nio.borrow();
        let Some(nio_buf) = nio.buffers.get(&buf_key) else {
            drop(nio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "invalid ByteBuffer",
            )));
        };
        let copy_offset = offset as usize;
        let copy_size = size as usize;
        let Some(rel_end) = copy_offset.checked_add(copy_size) else {
            drop(nio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "bufferInfo range overflow",
            )));
        };
        if rel_end > nio_buf.capacity {
            drop(nio);
            return Ok(Some(throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "bufferInfo range exceeds ByteBuffer capacity",
            )));
        }
        let data = nio_buf.storage.borrow();
        let start = nio_buf.byte_offset + copy_offset;
        let end = nio_buf.byte_offset + rel_end;
        data[start..end].to_vec()
    };
    if bytes.is_empty() || (flags & BUFFER_FLAG_CODEC_CONFIG) != 0 {
        return Ok(Some(DexExecutionResult::Void));
    }
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_muxers.get_mut(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    let Some(writer) = entry.writer.as_mut() else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    let is_keyframe = (flags & BUFFER_FLAG_KEY_FRAME) != 0;
    if let Err(err) = writer.write_sample(track_index, &bytes, pts_us, is_keyframe) {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            &format!("MediaMuxer writeSampleData failed: {err}"),
        )));
    }
    entry.sample_count = entry.sample_count.saturating_add(1);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaMuxer.java#stop
fn muxer_stop(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let Some(entry) = audio.media_muxers.get_mut(&key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    if !entry.started || entry.stopped {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    entry.stopped = true;
    let sample_count = entry.sample_count;
    let stop_result = entry.writer.as_mut().map(MediaMuxerWriter::stop);
    if sample_count == 0 {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            "Failed to stop the muxer: no samples written",
        )));
    }
    if let Some(Err(err)) = stop_result {
        drop(audio);
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalStateException;",
            &format!("MediaMuxer stop failed: {err}"),
        )));
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaMuxer.java#release
fn muxer_release(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(mut entry) = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_muxers
        .remove(&key)
    {
        if entry.started && !entry.stopped {
            if let Some(writer) = entry.writer.as_mut() {
                let _ = writer.stop();
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}
