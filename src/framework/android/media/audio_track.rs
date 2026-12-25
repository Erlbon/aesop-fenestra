use std::time::{Duration, Instant};

use crate::audio::shared_audio_engine;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{
    AudioFormatConfig, AudioTrackBuilderConfig, AudioTrackEntry, ENCODING_PCM_16BIT,
    ENCODING_PCM_8BIT, MODE_STREAM, STREAM_ALARM, STREAM_MUSIC, STREAM_NOTIFICATION, STREAM_RING,
    STREAM_SYSTEM, STREAM_VOICE_CALL,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_PUBLIC, ACC_STATIC,
};

use super::{dex_value_as_f32, return_self};

const CHANNEL_OUT_MONO: i32 = 4;
const CHANNEL_OUT_STEREO: i32 = 12;
const CHANNEL_CONFIGURATION_MONO: i32 = 2;
const PLAYSTATE_STOPPED: i32 = 1;
const PLAYSTATE_PAUSED: i32 = 2;
const PLAYSTATE_PLAYING: i32 = 3;
const SUCCESS: i32 = 0;
const ERROR_BAD_VALUE: i32 = -2;
const USAGE_VOICE_COMMUNICATION: i32 = 2;
const USAGE_ALARM: i32 = 4;
const USAGE_NOTIFICATION: i32 = 5;
const USAGE_NOTIFICATION_RINGTONE: i32 = 6;
const USAGE_ASSISTANCE_SONIFICATION: i32 = 13;
const WRITE_BACKPRESSURE_LIMIT: Duration = Duration::from_millis(500);

// cite: frameworks-base AudioAttributes.java#AudioAttributes, Builder
// cite: frameworks-base AudioFormat.java#AudioFormat, Builder
// cite: frameworks-base AudioTrack.java#AudioTrack, Builder
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioAttributes;",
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
        descriptor: "Landroid/media/AudioAttributes$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioAttributes.java#Builder
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: audio_attributes_builder_init,
            },
            // cite: frameworks-base AudioAttributes.java#setUsage
            MethodSpec {
                name: "setUsage",
                proto: "(I)Landroid/media/AudioAttributes$Builder;",
                handler: audio_attributes_set_usage,
            },
            // cite: frameworks-base AudioAttributes.java#setContentType
            MethodSpec {
                name: "setContentType",
                proto: "(I)Landroid/media/AudioAttributes$Builder;",
                handler: return_self,
            },
            // cite: frameworks-base AudioAttributes.java#setAllowedCapturePolicy, setHapticChannelsMuted, setIsContentSpatialized, setSpatializationBehavior, setFlags
            MethodSpec {
                name: "setAllowedCapturePolicy",
                proto: "(I)Landroid/media/AudioAttributes$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "setHapticChannelsMuted",
                proto: "(Z)Landroid/media/AudioAttributes$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "setIsContentSpatialized",
                proto: "(Z)Landroid/media/AudioAttributes$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "setSpatializationBehavior",
                proto: "(I)Landroid/media/AudioAttributes$Builder;",
                handler: return_self,
            },
            MethodSpec {
                name: "setFlags",
                proto: "(I)Landroid/media/AudioAttributes$Builder;",
                handler: audio_attributes_set_flags,
            },
            // cite: frameworks-base AudioAttributes.java#setLegacyStreamType
            MethodSpec {
                name: "setLegacyStreamType",
                proto: "(I)Landroid/media/AudioAttributes$Builder;",
                handler: audio_attributes_set_legacy_stream_type,
            },
            // cite: frameworks-base AudioAttributes.java#build
            MethodSpec {
                name: "build",
                proto: "()Landroid/media/AudioAttributes;",
                handler: build_audio_attributes,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioFormat;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        // cite: frameworks-base AudioFormat.java#ENCODING_PCM_16BIT, ENCODING_PCM_8BIT, CHANNEL_OUT_MONO, CHANNEL_OUT_STEREO, CHANNEL_IN_MONO, CHANNEL_IN_STEREO
        static_fields: &[
            StaticFieldSpec::int("ENCODING_PCM_16BIT", ENCODING_PCM_16BIT),
            StaticFieldSpec::int("ENCODING_PCM_8BIT", ENCODING_PCM_8BIT),
            StaticFieldSpec::int("CHANNEL_OUT_MONO", CHANNEL_OUT_MONO),
            StaticFieldSpec::int("CHANNEL_OUT_STEREO", CHANNEL_OUT_STEREO),
            StaticFieldSpec::int("CHANNEL_IN_MONO", CHANNEL_IN_MONO),
            StaticFieldSpec::int("CHANNEL_IN_STEREO", 12),
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioFormat.java#getSampleRate, getEncoding, getChannelCount
            MethodSpec {
                name: "getSampleRate",
                proto: "()I",
                handler: audio_format_get_sample_rate,
            },
            MethodSpec {
                name: "getEncoding",
                proto: "()I",
                handler: audio_format_get_encoding,
            },
            MethodSpec {
                name: "getChannelCount",
                proto: "()I",
                handler: audio_format_get_channel_count,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioFormat$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioFormat.java#Builder
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: audio_format_builder_init,
            },
            // cite: frameworks-base AudioFormat.java#setEncoding
            MethodSpec {
                name: "setEncoding",
                proto: "(I)Landroid/media/AudioFormat$Builder;",
                handler: audio_format_set_encoding,
            },
            // cite: frameworks-base AudioFormat.java#setSampleRate
            MethodSpec {
                name: "setSampleRate",
                proto: "(I)Landroid/media/AudioFormat$Builder;",
                handler: audio_format_set_sample_rate,
            },
            // cite: frameworks-base AudioFormat.java#setChannelMask
            MethodSpec {
                name: "setChannelMask",
                proto: "(I)Landroid/media/AudioFormat$Builder;",
                handler: audio_format_set_channel_mask,
            },
            // cite: frameworks-base AudioFormat.java#build
            MethodSpec {
                name: "build",
                proto: "()Landroid/media/AudioFormat;",
                handler: build_audio_format,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioTrack$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioTrack.java#Builder
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: audio_track_builder_init,
            },
            // cite: frameworks-base AudioTrack.java#setAudioAttributes
            MethodSpec {
                name: "setAudioAttributes",
                proto: "(Landroid/media/AudioAttributes;)Landroid/media/AudioTrack$Builder;",
                handler: audio_track_builder_set_attributes,
            },
            // cite: frameworks-base AudioTrack.java#setAudioFormat
            MethodSpec {
                name: "setAudioFormat",
                proto: "(Landroid/media/AudioFormat;)Landroid/media/AudioTrack$Builder;",
                handler: audio_track_builder_set_format,
            },
            // cite: frameworks-base AudioTrack.java#setBufferSizeInBytes
            MethodSpec {
                name: "setBufferSizeInBytes",
                proto: "(I)Landroid/media/AudioTrack$Builder;",
                handler: audio_track_builder_set_buffer_size,
            },
            // cite: frameworks-base AudioTrack.java#setTransferMode
            MethodSpec {
                name: "setTransferMode",
                proto: "(I)Landroid/media/AudioTrack$Builder;",
                handler: audio_track_builder_set_transfer_mode,
            },
            // cite: frameworks-base AudioTrack.java#build
            MethodSpec {
                name: "build",
                proto: "()Landroid/media/AudioTrack;",
                handler: build_audio_track,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioTrack;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        // cite: frameworks-base AudioTrack.java#MODE_STATIC, MODE_STREAM, PLAYSTATE_STOPPED, PLAYSTATE_PAUSED, PLAYSTATE_PLAYING
        static_fields: &[
            StaticFieldSpec::int("MODE_STATIC", 0),
            StaticFieldSpec::int("MODE_STREAM", MODE_STREAM),
            StaticFieldSpec::int("PLAYSTATE_STOPPED", PLAYSTATE_STOPPED),
            StaticFieldSpec::int("PLAYSTATE_PAUSED", PLAYSTATE_PAUSED),
            StaticFieldSpec::int("PLAYSTATE_PLAYING", PLAYSTATE_PLAYING),
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioTrack.java#AudioTrack
            MethodSpec {
                name: "<init>",
                proto: "(IIIIII)V",
                handler: audio_track_init_legacy,
            },
            // cite: frameworks-base AudioTrack.java#AudioTrack
            MethodSpec {
                name: "<init>",
                proto: "(IIIIIII)V",
                handler: audio_track_init_legacy,
            },
            // cite: frameworks-base AudioTrack.java#getMinBufferSize
            MethodSpec {
                name: "getMinBufferSize",
                proto: "(III)I",
                handler: audio_track_get_min_buffer_size,
            },
            // cite: frameworks-base AudioTrack.java#write
            MethodSpec {
                name: "write",
                proto: "([SII)I",
                handler: audio_track_write_shorts,
            },
            // cite: frameworks-base AudioTrack.java#write
            MethodSpec {
                name: "write",
                proto: "([BII)I",
                handler: audio_track_write_bytes,
            },
            // cite: frameworks-base AudioTrack.java#play
            MethodSpec {
                name: "play",
                proto: "()V",
                handler: audio_track_play,
            },
            // cite: frameworks-base AudioTrack.java#pause
            MethodSpec {
                name: "pause",
                proto: "()V",
                handler: audio_track_pause,
            },
            // cite: frameworks-base AudioTrack.java#stop
            MethodSpec {
                name: "stop",
                proto: "()V",
                handler: audio_track_stop,
            },
            // cite: frameworks-base AudioTrack.java#flush
            MethodSpec {
                name: "flush",
                proto: "()V",
                handler: audio_track_flush,
            },
            // cite: frameworks-base AudioTrack.java#release
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: audio_track_release,
            },
            // cite: frameworks-base AudioTrack.java#setVolume
            MethodSpec {
                name: "setVolume",
                proto: "(F)I",
                handler: audio_track_set_volume,
            },
            // cite: frameworks-base AudioTrack.java#setStereoVolume
            MethodSpec {
                name: "setStereoVolume",
                proto: "(FF)I",
                handler: audio_track_set_stereo_volume,
            },
            // cite: frameworks-base AudioTrack.java#getPlayState
            MethodSpec {
                name: "getPlayState",
                proto: "()I",
                handler: audio_track_get_play_state,
            },
        ],
    },
];

// cite: frameworks-base AudioAttributes.java#toLegacyStreamType
fn usage_to_legacy_stream_type(usage: i32) -> i32 {
    match usage {
        USAGE_VOICE_COMMUNICATION => STREAM_VOICE_CALL,
        USAGE_ALARM => STREAM_ALARM,
        USAGE_NOTIFICATION => STREAM_NOTIFICATION,
        USAGE_NOTIFICATION_RINGTONE => STREAM_RING,
        USAGE_ASSISTANCE_SONIFICATION => STREAM_SYSTEM,
        _ => STREAM_MUSIC,
    }
}

const CHANNEL_IN_MONO: i32 = 16;

fn channels_from_mask(mask: i32) -> u16 {
    if mask == CHANNEL_OUT_MONO
        || mask == CHANNEL_CONFIGURATION_MONO
        || mask == CHANNEL_IN_MONO
        || mask == 1
    {
        1
    } else {
        2
    }
}

fn bytes_per_sample(encoding: i32) -> usize {
    if encoding == ENCODING_PCM_8BIT {
        1
    } else {
        2
    }
}

fn frames_from_buffer_bytes(format: AudioFormatConfig, buffer_size_bytes: usize) -> usize {
    let frame_bytes = bytes_per_sample(format.encoding) * usize::from(format.channels.max(1));
    if buffer_size_bytes == 0 || frame_bytes == 0 {
        (format.sample_rate as usize / 4).max(1024)
    } else {
        (buffer_size_bytes / frame_bytes).max(256)
    }
}

fn audio_attributes_builder_init(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.audio_mut()
        .attributes_streams
        .insert(key, STREAM_MUSIC);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioAttributes.java#setUsage
fn audio_attributes_set_usage(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(usage)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .attributes_streams
        .insert(key, usage_to_legacy_stream_type(*usage));
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base AudioAttributes.java#setFlags, FLAG_ALL_API_SET, toVolumeStreamType
fn audio_attributes_set_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(0)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base AudioAttributes.java#setLegacyStreamType
fn audio_attributes_set_legacy_stream_type(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(stream_type)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .attributes_streams
        .insert(key, *stream_type);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base AudioAttributes.java#build
fn build_audio_attributes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let stream_type = call
        .arg(0)
        .map(|builder| call.value_identity_key(builder))
        .and_then(|key| call.audio().attributes_streams.get(&key).copied())
        .unwrap_or(STREAM_MUSIC);
    let attrs = call.alloc_object("Landroid/media/AudioAttributes;");
    let attrs_key = call.value_identity_key(&attrs);
    call.audio_mut()
        .attributes_streams
        .insert(attrs_key, stream_type);
    Ok(Some(DexExecutionResult::Value(attrs)))
}

fn audio_format_builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.audio_mut()
        .formats
        .insert(key, AudioFormatConfig::default());
    Ok(Some(DexExecutionResult::Void))
}

fn audio_format_set_encoding(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(encoding)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut().formats.entry(key).or_default().encoding = *encoding;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn audio_format_set_sample_rate(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(rate)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut().formats.entry(key).or_default().sample_rate = (*rate).max(4_000) as u32;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn audio_format_set_channel_mask(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(mask)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut().formats.entry(key).or_default().channels = channels_from_mask(*mask);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base AudioFormat.java#getSampleRate
fn audio_format_get_sample_rate(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let rate = call
        .audio()
        .formats
        .get(&key)
        .map_or(0, |cfg| cfg.sample_rate as i32);
    Ok(Some(DexExecutionResult::Int(rate)))
}

// cite: frameworks-base AudioFormat.java#getEncoding
fn audio_format_get_encoding(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let enc = call.audio().formats.get(&key).map_or(0, |cfg| cfg.encoding);
    Ok(Some(DexExecutionResult::Int(enc)))
}

// cite: frameworks-base AudioFormat.java#getChannelCount
fn audio_format_get_channel_count(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let ch = call
        .audio()
        .formats
        .get(&key)
        .map_or(0, |cfg| i32::from(cfg.channels));
    Ok(Some(DexExecutionResult::Int(ch)))
}

fn build_audio_format(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let cfg = call
        .arg(0)
        .map(|builder| call.value_identity_key(builder))
        .and_then(|key| call.audio().formats.get(&key).copied())
        .unwrap_or_default();
    let format = call.alloc_object("Landroid/media/AudioFormat;");
    let fmt_key = call.value_identity_key(&format);
    call.audio_mut().formats.insert(fmt_key, cfg);
    Ok(Some(DexExecutionResult::Value(format)))
}

fn audio_track_builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.audio_mut()
        .audio_track_builders
        .insert(key, AudioTrackBuilderConfig::default());
    Ok(Some(DexExecutionResult::Void))
}

fn audio_track_builder_set_attributes(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, attrs]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let attrs_key = call.value_identity_key(attrs);
    let stream_type = call
        .audio()
        .attributes_streams
        .get(&attrs_key)
        .copied()
        .unwrap_or(STREAM_MUSIC);
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .audio_track_builders
        .entry(key)
        .or_default()
        .stream_type = stream_type;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn audio_track_builder_set_format(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, format]) = call.args() else {
        return Ok(None);
    };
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
        .audio_track_builders
        .entry(key)
        .or_default()
        .format = cfg;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn audio_track_builder_set_buffer_size(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(bytes)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .audio_track_builders
        .entry(key)
        .or_default()
        .buffer_size_bytes = (*bytes).max(0) as usize;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn audio_track_builder_set_transfer_mode(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let key = call.value_identity_key(&receiver);
    call.audio_mut()
        .audio_track_builders
        .entry(key)
        .or_default()
        .mode = *mode;
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn register_audio_track(
    call: &mut FrameworkCall<'_>,
    track: &DexValue,
    format: AudioFormatConfig,
    stream_type: i32,
    buffer_size_bytes: usize,
    mode: i32,
) {
    let min_frames = frames_from_buffer_bytes(format, buffer_size_bytes);
    let voice_id = shared_audio_engine().spawn_pcm_stream(
        format.sample_rate,
        format.channels,
        stream_type,
        min_frames,
    );
    let key = call.value_identity_key(track);
    call.audio_mut().audio_tracks.insert(
        key,
        AudioTrackEntry {
            format,
            voice_id,
            mode,
            playing: false,
            paused: false,
        },
    );
}

fn build_audio_track(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let cfg = call
        .arg(0)
        .map(|builder| call.value_identity_key(builder))
        .and_then(|key| call.audio().audio_track_builders.get(&key).copied())
        .unwrap_or_default();
    let track = call.alloc_object("Landroid/media/AudioTrack;");
    register_audio_track(
        call,
        &track,
        cfg.format,
        cfg.stream_type,
        cfg.buffer_size_bytes,
        cfg.mode,
    );
    Ok(Some(DexExecutionResult::Value(track)))
}

// cite: frameworks-base AudioTrack.java#AudioTrack
fn audio_track_init_legacy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() < 7 {
        return Ok(None);
    }
    let receiver = args[0].clone();
    let stream_type = match args[1] {
        DexValue::Int(v) => v,
        _ => STREAM_MUSIC,
    };
    let sample_rate = match args[2] {
        DexValue::Int(v) => v.max(8_000) as u32,
        _ => 44_100,
    };
    let channels = match args[3] {
        DexValue::Int(mask) => channels_from_mask(mask),
        _ => 2,
    };
    let encoding = match args[4] {
        DexValue::Int(enc) => enc,
        _ => ENCODING_PCM_16BIT,
    };
    let buffer_size_bytes = match args[5] {
        DexValue::Int(v) => v.max(0) as usize,
        _ => 0,
    };
    let mode = match args[6] {
        DexValue::Int(v) => v,
        _ => MODE_STREAM,
    };
    register_audio_track(
        call,
        &receiver,
        AudioFormatConfig {
            sample_rate,
            channels,
            encoding,
        },
        stream_type,
        buffer_size_bytes,
        mode,
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioTrack.java#getMinBufferSize
fn audio_track_get_min_buffer_size(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(sample_rate), DexValue::Int(channel_config), DexValue::Int(encoding)]) =
        call.args()
    else {
        return Ok(None);
    };
    if *sample_rate < 4_000 || *sample_rate > 192_000 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let ch = usize::from(channels_from_mask(*channel_config));
    let frame_size = ch * bytes_per_sample(*encoding);
    let min_frames = ((*sample_rate as usize) / 25).max(256);
    Ok(Some(DexExecutionResult::Int(
        (min_frames * frame_size) as i32,
    )))
}

fn write_pcm_i16_with_backpressure(
    voice_id: u64,
    playing: bool,
    mode: i32,
    samples: &[i16],
) -> usize {
    let engine = shared_audio_engine();
    if samples.is_empty() {
        return 0;
    }
    let mut written = engine.push_pcm_i16(voice_id, samples);
    if written >= samples.len() || !playing || mode != MODE_STREAM || engine.is_null_backend() {
        return written;
    }
    let start = Instant::now();
    while written < samples.len()
        && engine.is_playing(voice_id)
        && start.elapsed() < WRITE_BACKPRESSURE_LIMIT
    {
        std::thread::sleep(Duration::from_millis(2));
        let n = engine.push_pcm_i16(voice_id, &samples[written..]);
        written += n;
    }
    written
}

fn write_pcm_u8_with_backpressure(
    voice_id: u64,
    playing: bool,
    mode: i32,
    samples: &[u8],
) -> usize {
    let engine = shared_audio_engine();
    if samples.is_empty() {
        return 0;
    }
    let mut written = engine.push_pcm_u8(voice_id, samples);
    if written >= samples.len() || !playing || mode != MODE_STREAM || engine.is_null_backend() {
        return written;
    }
    let start = Instant::now();
    while written < samples.len()
        && engine.is_playing(voice_id)
        && start.elapsed() < WRITE_BACKPRESSURE_LIMIT
    {
        std::thread::sleep(Duration::from_millis(2));
        let n = engine.push_pcm_u8(voice_id, &samples[written..]);
        written += n;
    }
    written
}

// cite: frameworks-base AudioTrack.java#write
fn audio_track_write_shorts(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array, DexValue::Int(offset), DexValue::Int(size)]) = call.args() else {
        return Ok(None);
    };
    if *offset < 0 || *size < 0 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let Some(arr_len) = call.vm().array_len(array) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    let start = *offset as usize;
    let count = (*size as usize).min(arr_len.saturating_sub(start));
    let mut samples = Vec::with_capacity(count);
    for i in start..(start + count) {
        let s = match call.vm().array_get(array, i) {
            Some(DexValue::Int(v)) => v as i16,
            _ => 0,
        };
        samples.push(s);
    }
    let key = call.value_identity_key(receiver);
    let track_info = call
        .audio()
        .audio_tracks
        .get(&key)
        .map(|e| (e.voice_id, e.playing, e.mode));
    let written = match track_info {
        Some((voice_id, playing, mode)) => {
            write_pcm_i16_with_backpressure(voice_id, playing, mode, &samples)
        }
        None => 0,
    };
    Ok(Some(DexExecutionResult::Int(written as i32)))
}

// cite: frameworks-base AudioTrack.java#write
fn audio_track_write_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, array, DexValue::Int(offset), DexValue::Int(size)]) = call.args() else {
        return Ok(None);
    };
    if *offset < 0 || *size < 0 {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    }
    let Some(arr_len) = call.vm().array_len(array) else {
        return Ok(Some(DexExecutionResult::Int(ERROR_BAD_VALUE)));
    };
    let start = *offset as usize;
    let count = (*size as usize).min(arr_len.saturating_sub(start));
    let mut bytes = Vec::with_capacity(count);
    for i in start..(start + count) {
        let b = match call.vm().array_get(array, i) {
            Some(DexValue::Int(v)) => v as u8,
            _ => 0,
        };
        bytes.push(b);
    }
    let key = call.value_identity_key(receiver);
    let track_info = call
        .audio()
        .audio_tracks
        .get(&key)
        .map(|e| (e.voice_id, e.format.encoding, e.playing, e.mode));
    let written_bytes = match track_info {
        Some((voice_id, encoding, playing, mode)) => {
            if encoding == ENCODING_PCM_8BIT {
                write_pcm_u8_with_backpressure(voice_id, playing, mode, &bytes)
            } else {
                let mut shorts = Vec::with_capacity(bytes.len() / 2);
                for pair in bytes.chunks_exact(2) {
                    shorts.push(i16::from_le_bytes([pair[0], pair[1]]));
                }
                write_pcm_i16_with_backpressure(voice_id, playing, mode, &shorts) * 2
            }
        }
        None => 0,
    };
    Ok(Some(DexExecutionResult::Int(written_bytes as i32)))
}

// cite: frameworks-base AudioTrack.java#play
fn audio_track_play(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio_mut().audio_tracks.get_mut(&key) {
        entry.playing = true;
        entry.paused = false;
        crate::trace::event(
            "audio",
            format!(
                "AudioTrack.play rate={}Hz ch={}",
                entry.format.sample_rate, entry.format.channels
            ),
        );
        shared_audio_engine().set_playing(entry.voice_id, true);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioTrack.java#pause
fn audio_track_pause(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio_mut().audio_tracks.get_mut(&key) {
        entry.playing = false;
        entry.paused = true;
        shared_audio_engine().set_playing(entry.voice_id, false);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioTrack.java#stop
fn audio_track_stop(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio_mut().audio_tracks.get_mut(&key) {
        entry.playing = false;
        entry.paused = false;
        shared_audio_engine().set_playing(entry.voice_id, false);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioTrack.java#flush
fn audio_track_flush(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio().audio_tracks.get(&key) {
        shared_audio_engine().flush_pcm(entry.voice_id);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioTrack.java#release
fn audio_track_release(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio_mut().audio_tracks.remove(&key) {
        shared_audio_engine().remove_voice(entry.voice_id);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioTrack.java#setVolume
fn audio_track_set_volume(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, gain_val]) = call.args() else {
        return Ok(None);
    };
    let gain = dex_value_as_f32(gain_val, 1.0);
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio().audio_tracks.get(&key) {
        shared_audio_engine().set_volume(entry.voice_id, gain, gain);
    }
    Ok(Some(DexExecutionResult::Int(SUCCESS)))
}

// cite: frameworks-base AudioTrack.java#setStereoVolume
fn audio_track_set_stereo_volume(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, left_val, right_val]) = call.args() else {
        return Ok(None);
    };
    let left = dex_value_as_f32(left_val, 1.0);
    let right = dex_value_as_f32(right_val, 1.0);
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call.audio().audio_tracks.get(&key) {
        shared_audio_engine().set_volume(entry.voice_id, left, right);
    }
    Ok(Some(DexExecutionResult::Int(SUCCESS)))
}

// cite: frameworks-base AudioTrack.java#getPlayState
fn audio_track_get_play_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let state = match call.audio().audio_tracks.get(&key) {
        Some(entry) if entry.playing => PLAYSTATE_PLAYING,
        Some(entry) if entry.paused => PLAYSTATE_PAUSED,
        _ => PLAYSTATE_STOPPED,
    };
    Ok(Some(DexExecutionResult::Int(state)))
}
