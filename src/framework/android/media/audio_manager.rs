use crate::audio::shared_audio_engine;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{
    AudioState, STREAM_ALARM, STREAM_MUSIC, STREAM_NOTIFICATION, STREAM_RING, STREAM_SYSTEM,
    STREAM_VOICE_CALL,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_ABSTRACT, ACC_INTERFACE,
    ACC_PUBLIC, ACC_STATIC,
};

use super::codec_events::is_null;
use super::{audio_device, noop_void};

const AUDIOFOCUS_GAIN: i32 = 1;
const AUDIOFOCUS_GAIN_TRANSIENT: i32 = 2;
const AUDIOFOCUS_REQUEST_GRANTED: i32 = 1;
const RINGER_MODE_NORMAL: i32 = 2;
const MODE_NORMAL: i32 = 0;
const DIRECT_PLAYBACK_NOT_SUPPORTED: i32 = 0;

// cite: frameworks-base AudioManager.java#AudioManager, OnAudioFocusChangeListener
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioManager$OnAudioFocusChangeListener;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioManager$AudioRecordingCallback;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioManager.java#AudioRecordingCallback, onRecordingConfigChanged
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onRecordingConfigChanged",
                proto: "(Ljava/util/List;)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/AudioManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        // cite: frameworks-base AudioManager.java#STREAM_VOICE_CALL, STREAM_SYSTEM, STREAM_RING, STREAM_MUSIC, STREAM_ALARM, STREAM_NOTIFICATION, AUDIOFOCUS_GAIN, AUDIOFOCUS_GAIN_TRANSIENT, AUDIOFOCUS_REQUEST_GRANTED, RINGER_MODE_NORMAL, MODE_NORMAL
        static_fields: &[
            StaticFieldSpec::int("STREAM_VOICE_CALL", STREAM_VOICE_CALL),
            StaticFieldSpec::int("STREAM_SYSTEM", STREAM_SYSTEM),
            StaticFieldSpec::int("STREAM_RING", STREAM_RING),
            StaticFieldSpec::int("STREAM_MUSIC", STREAM_MUSIC),
            StaticFieldSpec::int("STREAM_ALARM", STREAM_ALARM),
            StaticFieldSpec::int("STREAM_NOTIFICATION", STREAM_NOTIFICATION),
            StaticFieldSpec::int("AUDIOFOCUS_GAIN", AUDIOFOCUS_GAIN),
            StaticFieldSpec::int("AUDIOFOCUS_GAIN_TRANSIENT", AUDIOFOCUS_GAIN_TRANSIENT),
            StaticFieldSpec::int("AUDIOFOCUS_REQUEST_GRANTED", AUDIOFOCUS_REQUEST_GRANTED),
            StaticFieldSpec::int("RINGER_MODE_NORMAL", RINGER_MODE_NORMAL),
            StaticFieldSpec::int("MODE_NORMAL", MODE_NORMAL),
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AudioManager.java#getSpatializer
            MethodSpec {
                name: "getSpatializer",
                proto: "()Landroid/media/Spatializer;",
                handler: get_spatializer,
            },
            // cite: frameworks-base AudioManager.java#getStreamVolume
            MethodSpec {
                name: "getStreamVolume",
                proto: "(I)I",
                handler: get_stream_volume,
            },
            // cite: frameworks-base AudioManager.java#getStreamMaxVolume
            MethodSpec {
                name: "getStreamMaxVolume",
                proto: "(I)I",
                handler: get_stream_max_volume,
            },
            // cite: frameworks-base AudioManager.java#getStreamMinVolume
            MethodSpec {
                name: "getStreamMinVolume",
                proto: "(I)I",
                handler: get_stream_min_volume,
            },
            // cite: frameworks-base AudioManager.java#setStreamVolume
            MethodSpec {
                name: "setStreamVolume",
                proto: "(III)V",
                handler: set_stream_volume,
            },
            // cite: frameworks-base AudioManager.java#isStreamMute
            MethodSpec {
                name: "isStreamMute",
                proto: "(I)Z",
                handler: is_stream_mute,
            },
            // cite: frameworks-base AudioManager.java#getRingerMode
            MethodSpec {
                name: "getRingerMode",
                proto: "()I",
                handler: get_ringer_mode,
            },
            // cite: frameworks-base AudioManager.java#registerAudioRecordingCallback, unregisterAudioRecordingCallback
            MethodSpec {
                name: "registerAudioRecordingCallback",
                proto: "(Landroid/media/AudioManager$AudioRecordingCallback;Landroid/os/Handler;)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "unregisterAudioRecordingCallback",
                proto: "(Landroid/media/AudioManager$AudioRecordingCallback;)V",
                handler: noop_void,
            },
            // cite: frameworks-base AudioManager.java#registerAudioDeviceCallback, unregisterAudioDeviceCallback
            MethodSpec {
                name: "registerAudioDeviceCallback",
                proto: "(Landroid/media/AudioDeviceCallback;Landroid/os/Handler;)V",
                handler: audio_device::register_callback,
            },
            MethodSpec {
                name: "unregisterAudioDeviceCallback",
                proto: "(Landroid/media/AudioDeviceCallback;)V",
                handler: audio_device::unregister_callback,
            },
            // cite: frameworks-base AudioManager.java#getAudioDevicesForAttributes
            MethodSpec {
                name: "getAudioDevicesForAttributes",
                proto: "(Landroid/media/AudioAttributes;)Ljava/util/List;",
                handler: audio_device::devices_for_attributes,
            },
            // cite: frameworks-base AudioManager.java#getParameters
            MethodSpec {
                name: "getParameters",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: get_parameters,
            },
            // cite: frameworks-base AudioManager.java#getDirectPlaybackSupport
            MethodSpec {
                name: "getDirectPlaybackSupport",
                proto: "(Landroid/media/AudioFormat;Landroid/media/AudioAttributes;)I",
                handler: get_direct_playback_support,
            },
            // cite: frameworks-base AudioManager.java#getMode
            MethodSpec {
                name: "getMode",
                proto: "()I",
                handler: get_mode,
            },
            // cite: frameworks-base AudioManager.java#generateAudioSessionId
            MethodSpec {
                name: "generateAudioSessionId",
                proto: "()I",
                handler: generate_audio_session_id,
            },
            // cite: frameworks-base AudioManager.java#isMusicActive
            MethodSpec {
                name: "isMusicActive",
                proto: "()Z",
                handler: is_music_active,
            },
            // cite: frameworks-base AudioManager.java#requestAudioFocus
            MethodSpec {
                name: "requestAudioFocus",
                proto: "(Landroid/media/AudioManager$OnAudioFocusChangeListener;II)I",
                handler: request_audio_focus,
            },
            // cite: frameworks-base AudioManager.java#abandonAudioFocus
            MethodSpec {
                name: "abandonAudioFocus",
                proto: "(Landroid/media/AudioManager$OnAudioFocusChangeListener;)I",
                handler: abandon_audio_focus,
            },
            // cite: frameworks-base AudioManager.java#playSoundEffect
            MethodSpec {
                name: "playSoundEffect",
                proto: "(I)V",
                handler: noop_void,
            },
            // cite: frameworks-base AudioManager.java#playSoundEffect
            MethodSpec {
                name: "playSoundEffect",
                proto: "(IF)V",
                handler: noop_void,
            },
            // cite: frameworks-base AudioManager.java#loadSoundEffects
            MethodSpec {
                name: "loadSoundEffects",
                proto: "()V",
                handler: noop_void,
            },
            // cite: frameworks-base AudioManager.java#unloadSoundEffects
            MethodSpec {
                name: "unloadSoundEffects",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
];

// cite: frameworks-base AudioManager.java#getSpatializer
fn get_spatializer(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        "Landroid/media/Spatializer;:device".into(),
    ))))
}

// cite: frameworks-base AudioManager.java#getStreamVolume
fn get_stream_volume(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(stream_type)) = call.arg(1) else {
        return Ok(None);
    };
    let vol = call.audio().stream_volume(*stream_type);
    Ok(Some(DexExecutionResult::Int(vol)))
}

// cite: frameworks-base AudioManager.java#getStreamMaxVolume
fn get_stream_max_volume(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(stream_type)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        AudioState::max_stream_volume(*stream_type),
    )))
}

// cite: frameworks-base AudioManager.java#getStreamMinVolume
fn get_stream_min_volume(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

// cite: frameworks-base AudioManager.java#setStreamVolume
fn set_stream_volume(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(stream_type), DexValue::Int(index), _]) = call.args() else {
        return Ok(None);
    };
    let gain = call.audio_mut().set_stream_volume(*stream_type, *index);
    shared_audio_engine().set_stream_gain(*stream_type, gain);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base AudioManager.java#isStreamMute
fn is_stream_mute(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(stream_type)) = call.arg(1) else {
        return Ok(None);
    };
    let muted = call.audio().stream_volume(*stream_type) == 0;
    Ok(Some(DexExecutionResult::Int(i32::from(muted))))
}

// cite: frameworks-base AudioManager.java#getRingerMode
fn get_ringer_mode(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(RINGER_MODE_NORMAL)))
}

// cite: frameworks-base android_media_AudioSystem.cpp#android_media_AudioSystem_getParameters
fn get_parameters(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::String(_)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String("".into()))))
}

// cite: frameworks-base AudioManager.java#getDirectPlaybackSupport, DIRECT_PLAYBACK_NOT_SUPPORTED
fn get_direct_playback_support(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([format, attributes]) = call.args() else {
        return Ok(None);
    };
    if is_null(format) || is_null(attributes) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    Ok(Some(DexExecutionResult::Int(DIRECT_PLAYBACK_NOT_SUPPORTED)))
}

// cite: frameworks-base AudioManager.java#getMode
fn get_mode(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(MODE_NORMAL)))
}

// cite: frameworks-base AudioManager.java#isMusicActive
fn is_music_active(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let active = call.audio().media_players.values().any(|p| p.playing);
    Ok(Some(DexExecutionResult::Int(i32::from(active))))
}

// cite: frameworks-base AudioManager.java#requestAudioFocus
fn request_audio_focus(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(AUDIOFOCUS_REQUEST_GRANTED)))
}

// cite: frameworks-base AudioManager.java#abandonAudioFocus
fn abandon_audio_focus(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(AUDIOFOCUS_REQUEST_GRANTED)))
}

fn generate_audio_session_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(
        call.audio_mut().take_audio_session_id(),
    )))
}
