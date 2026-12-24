use std::collections::HashMap;
use std::rc::Rc;

use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::{MediaSessionEntry, PlaybackStateData};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT,
    ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};

use super::dex_value_as_f32;

const STATE_NONE: i32 = 0;
const STATE_STOPPED: i32 = 1;
const STATE_PAUSED: i32 = 2;
const STATE_PLAYING: i32 = 3;
const STATE_FAST_FORWARDING: i32 = 4;
const STATE_REWINDING: i32 = 5;
const STATE_BUFFERING: i32 = 6;
const STATE_ERROR: i32 = 7;
const STATE_CONNECTING: i32 = 8;
const STATE_SKIPPING_TO_PREVIOUS: i32 = 9;
const STATE_SKIPPING_TO_NEXT: i32 = 10;
const STATE_SKIPPING_TO_QUEUE_ITEM: i32 = 11;

const ACTION_STOP: i64 = 1 << 0;
const ACTION_PAUSE: i64 = 1 << 1;
const ACTION_PLAY: i64 = 1 << 2;
const ACTION_REWIND: i64 = 1 << 3;
const ACTION_SKIP_TO_PREVIOUS: i64 = 1 << 4;
const ACTION_SKIP_TO_NEXT: i64 = 1 << 5;
const ACTION_FAST_FORWARD: i64 = 1 << 6;
const ACTION_SET_RATING: i64 = 1 << 7;
const ACTION_SEEK_TO: i64 = 1 << 8;
const ACTION_PLAY_PAUSE: i64 = 1 << 9;
const ACTION_PLAY_FROM_MEDIA_ID: i64 = 1 << 10;
const ACTION_PLAY_FROM_SEARCH: i64 = 1 << 11;
const ACTION_SKIP_TO_QUEUE_ITEM: i64 = 1 << 12;
const ACTION_PLAY_FROM_URI: i64 = 1 << 13;
const ACTION_PREPARE: i64 = 1 << 14;
const ACTION_PREPARE_FROM_MEDIA_ID: i64 = 1 << 15;
const ACTION_PREPARE_FROM_SEARCH: i64 = 1 << 16;
const ACTION_PREPARE_FROM_URI: i64 = 1 << 17;
const ACTION_SET_PLAYBACK_SPEED: i64 = 1 << 22;

const FLAG_HANDLES_MEDIA_BUTTONS: i32 = 1 << 0;
const FLAG_HANDLES_TRANSPORT_CONTROLS: i32 = 1 << 1;

// cite: frameworks-base MediaSession.java#MediaSession, Token, Callback, getSessionToken, getController, setCallback, setPlaybackState, setMetadata, setActive, isActive, setFlags, setMediaButtonReceiver, setSessionActivity, setExtras, release
// cite: frameworks-base MediaController.java#MediaController, TransportControls, Callback, getTransportControls, getPlaybackState, getMetadata, getSessionToken, getExtras, getFlags, registerCallback, unregisterCallback
// cite: frameworks-base PlaybackState.java#PlaybackState, Builder, getState, getPosition, getBufferedPosition, getPlaybackSpeed, getActions, getLastPositionUpdateTime, getErrorMessage, getActiveQueueItemId, getExtras, getCustomActions
// cite: frameworks-base MediaMetadata.java#MediaMetadata, Builder, getString, getLong, getText, containsKey
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/MediaSession;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "FLAG_HANDLES_MEDIA_BUTTONS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_HANDLES_MEDIA_BUTTONS),
            },
            StaticFieldSpec {
                name: "FLAG_HANDLES_TRANSPORT_CONTROLS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(FLAG_HANDLES_TRANSPORT_CONTROLS),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/String;)V",
                handler: session_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/String;Landroid/os/Bundle;)V",
                handler: session_init,
            },
            MethodSpec {
                name: "getSessionToken",
                proto: "()Landroid/media/session/MediaSession$Token;",
                handler: session_get_token,
            },
            MethodSpec {
                name: "getController",
                proto: "()Landroid/media/session/MediaController;",
                handler: session_get_controller,
            },
            MethodSpec {
                name: "setCallback",
                proto: "(Landroid/media/session/MediaSession$Callback;)V",
                handler: session_set_callback,
            },
            MethodSpec {
                name: "setCallback",
                proto: "(Landroid/media/session/MediaSession$Callback;Landroid/os/Handler;)V",
                handler: session_set_callback,
            },
            MethodSpec {
                name: "setPlaybackState",
                proto: "(Landroid/media/session/PlaybackState;)V",
                handler: session_set_playback_state,
            },
            MethodSpec {
                name: "setMetadata",
                proto: "(Landroid/media/MediaMetadata;)V",
                handler: session_set_metadata,
            },
            MethodSpec {
                name: "setActive",
                proto: "(Z)V",
                handler: session_set_active,
            },
            MethodSpec {
                name: "isActive",
                proto: "()Z",
                handler: session_is_active,
            },
            MethodSpec {
                name: "setFlags",
                proto: "(I)V",
                handler: session_set_flags,
            },
            MethodSpec {
                name: "setMediaButtonReceiver",
                proto: "(Landroid/app/PendingIntent;)V",
                handler: session_set_media_button_receiver,
            },
            MethodSpec {
                name: "setSessionActivity",
                proto: "(Landroid/app/PendingIntent;)V",
                handler: session_set_session_activity,
            },
            MethodSpec {
                name: "setExtras",
                proto: "(Landroid/os/Bundle;)V",
                handler: session_set_extras,
            },
            MethodSpec {
                name: "release",
                proto: "()V",
                handler: session_release,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/MediaSession$Token;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "describeContents",
                proto: "()I",
                handler: return_zero,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: token_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: token_hash_code,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/MediaSession$Callback;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onPlay",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onPause",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onStop",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onSeekTo",
                proto: "(J)V",
                handler: return_void,
            },
            MethodSpec {
                name: "onFastForward",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onRewind",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onSkipToNext",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onSkipToPrevious",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onMediaButtonEvent",
                proto: "(Landroid/content/Intent;)Z",
                handler: return_zero,
            },
            MethodSpec {
                name: "onCustomAction",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;)V",
                handler: return_void,
            },
            MethodSpec {
                name: "onCommand",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;Landroid/os/ResultReceiver;)V",
                handler: return_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/MediaController;",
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
                proto: "(Landroid/content/Context;Landroid/media/session/MediaSession$Token;)V",
                handler: controller_init,
            },
            MethodSpec {
                name: "getTransportControls",
                proto: "()Landroid/media/session/MediaController$TransportControls;",
                handler: controller_get_transport_controls,
            },
            MethodSpec {
                name: "getPlaybackState",
                proto: "()Landroid/media/session/PlaybackState;",
                handler: controller_get_playback_state,
            },
            MethodSpec {
                name: "getMetadata",
                proto: "()Landroid/media/MediaMetadata;",
                handler: controller_get_metadata,
            },
            MethodSpec {
                name: "getSessionToken",
                proto: "()Landroid/media/session/MediaSession$Token;",
                handler: controller_get_session_token,
            },
            MethodSpec {
                name: "getExtras",
                proto: "()Landroid/os/Bundle;",
                handler: controller_get_extras,
            },
            MethodSpec {
                name: "getFlags",
                proto: "()J",
                handler: controller_get_flags,
            },
            MethodSpec {
                name: "getTag",
                proto: "()Ljava/lang/String;",
                handler: controller_get_tag,
            },
            MethodSpec {
                name: "registerCallback",
                proto: "(Landroid/media/session/MediaController$Callback;)V",
                handler: controller_register_callback,
            },
            MethodSpec {
                name: "registerCallback",
                proto: "(Landroid/media/session/MediaController$Callback;Landroid/os/Handler;)V",
                handler: controller_register_callback,
            },
            MethodSpec {
                name: "unregisterCallback",
                proto: "(Landroid/media/session/MediaController$Callback;)V",
                handler: controller_unregister_callback,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/MediaController$TransportControls;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "play",
                proto: "()V",
                handler: transport_play,
            },
            MethodSpec {
                name: "pause",
                proto: "()V",
                handler: transport_pause,
            },
            MethodSpec {
                name: "stop",
                proto: "()V",
                handler: transport_stop,
            },
            MethodSpec {
                name: "seekTo",
                proto: "(J)V",
                handler: transport_seek_to,
            },
            MethodSpec {
                name: "fastForward",
                proto: "()V",
                handler: transport_fast_forward,
            },
            MethodSpec {
                name: "rewind",
                proto: "()V",
                handler: transport_rewind,
            },
            MethodSpec {
                name: "skipToNext",
                proto: "()V",
                handler: transport_skip_to_next,
            },
            MethodSpec {
                name: "skipToPrevious",
                proto: "()V",
                handler: transport_skip_to_previous,
            },
            MethodSpec {
                name: "sendCustomAction",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;)V",
                handler: transport_send_custom_action,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/MediaController$Callback;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onPlaybackStateChanged",
                proto: "(Landroid/media/session/PlaybackState;)V",
                handler: return_void,
            },
            MethodSpec {
                name: "onMetadataChanged",
                proto: "(Landroid/media/MediaMetadata;)V",
                handler: return_void,
            },
            MethodSpec {
                name: "onSessionDestroyed",
                proto: "()V",
                handler: return_void,
            },
            MethodSpec {
                name: "onSessionEvent",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;)V",
                handler: return_void,
            },
            MethodSpec {
                name: "onExtrasChanged",
                proto: "(Landroid/os/Bundle;)V",
                handler: return_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/PlaybackState;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "STATE_NONE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_NONE),
            },
            StaticFieldSpec {
                name: "STATE_STOPPED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_STOPPED),
            },
            StaticFieldSpec {
                name: "STATE_PAUSED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_PAUSED),
            },
            StaticFieldSpec {
                name: "STATE_PLAYING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_PLAYING),
            },
            StaticFieldSpec {
                name: "STATE_FAST_FORWARDING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_FAST_FORWARDING),
            },
            StaticFieldSpec {
                name: "STATE_REWINDING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_REWINDING),
            },
            StaticFieldSpec {
                name: "STATE_BUFFERING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_BUFFERING),
            },
            StaticFieldSpec {
                name: "STATE_ERROR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_ERROR),
            },
            StaticFieldSpec {
                name: "STATE_CONNECTING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_CONNECTING),
            },
            StaticFieldSpec {
                name: "STATE_SKIPPING_TO_PREVIOUS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_SKIPPING_TO_PREVIOUS),
            },
            StaticFieldSpec {
                name: "STATE_SKIPPING_TO_NEXT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_SKIPPING_TO_NEXT),
            },
            StaticFieldSpec {
                name: "STATE_SKIPPING_TO_QUEUE_ITEM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(STATE_SKIPPING_TO_QUEUE_ITEM),
            },
            StaticFieldSpec {
                name: "PLAYBACK_POSITION_UNKNOWN",
                type_descriptor: "J",
                value: StaticFieldValue::Long(-1),
            },
            StaticFieldSpec {
                name: "ACTION_STOP",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_STOP),
            },
            StaticFieldSpec {
                name: "ACTION_PAUSE",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PAUSE),
            },
            StaticFieldSpec {
                name: "ACTION_PLAY",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PLAY),
            },
            StaticFieldSpec {
                name: "ACTION_REWIND",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_REWIND),
            },
            StaticFieldSpec {
                name: "ACTION_SKIP_TO_PREVIOUS",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_SKIP_TO_PREVIOUS),
            },
            StaticFieldSpec {
                name: "ACTION_SKIP_TO_NEXT",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_SKIP_TO_NEXT),
            },
            StaticFieldSpec {
                name: "ACTION_FAST_FORWARD",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_FAST_FORWARD),
            },
            StaticFieldSpec {
                name: "ACTION_SET_RATING",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_SET_RATING),
            },
            StaticFieldSpec {
                name: "ACTION_SEEK_TO",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_SEEK_TO),
            },
            StaticFieldSpec {
                name: "ACTION_PLAY_PAUSE",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PLAY_PAUSE),
            },
            StaticFieldSpec {
                name: "ACTION_PLAY_FROM_MEDIA_ID",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PLAY_FROM_MEDIA_ID),
            },
            StaticFieldSpec {
                name: "ACTION_PLAY_FROM_SEARCH",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PLAY_FROM_SEARCH),
            },
            StaticFieldSpec {
                name: "ACTION_SKIP_TO_QUEUE_ITEM",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_SKIP_TO_QUEUE_ITEM),
            },
            StaticFieldSpec {
                name: "ACTION_PLAY_FROM_URI",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PLAY_FROM_URI),
            },
            StaticFieldSpec {
                name: "ACTION_PREPARE",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PREPARE),
            },
            StaticFieldSpec {
                name: "ACTION_PREPARE_FROM_MEDIA_ID",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PREPARE_FROM_MEDIA_ID),
            },
            StaticFieldSpec {
                name: "ACTION_PREPARE_FROM_SEARCH",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PREPARE_FROM_SEARCH),
            },
            StaticFieldSpec {
                name: "ACTION_PREPARE_FROM_URI",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_PREPARE_FROM_URI),
            },
            StaticFieldSpec {
                name: "ACTION_SET_PLAYBACK_SPEED",
                type_descriptor: "J",
                value: StaticFieldValue::Long(ACTION_SET_PLAYBACK_SPEED),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getState",
                proto: "()I",
                handler: playback_state_get_state,
            },
            MethodSpec {
                name: "getPosition",
                proto: "()J",
                handler: playback_state_get_position,
            },
            MethodSpec {
                name: "getBufferedPosition",
                proto: "()J",
                handler: playback_state_get_buffered_position,
            },
            MethodSpec {
                name: "getPlaybackSpeed",
                proto: "()F",
                handler: playback_state_get_speed,
            },
            MethodSpec {
                name: "getActions",
                proto: "()J",
                handler: playback_state_get_actions,
            },
            MethodSpec {
                name: "getLastPositionUpdateTime",
                proto: "()J",
                handler: playback_state_get_update_time,
            },
            MethodSpec {
                name: "getErrorMessage",
                proto: "()Ljava/lang/CharSequence;",
                handler: playback_state_get_error_message,
            },
            MethodSpec {
                name: "getActiveQueueItemId",
                proto: "()J",
                handler: playback_state_get_active_item_id,
            },
            MethodSpec {
                name: "getExtras",
                proto: "()Landroid/os/Bundle;",
                handler: playback_state_get_extras,
            },
            MethodSpec {
                name: "getCustomActions",
                proto: "()Ljava/util/List;",
                handler: playback_state_get_custom_actions,
            },
            MethodSpec {
                name: "describeContents",
                proto: "()I",
                handler: return_zero,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/session/PlaybackState$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: playback_builder_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/media/session/PlaybackState;)V",
                handler: playback_builder_init_from,
            },
            MethodSpec {
                name: "setState",
                proto: "(IJF)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_state,
            },
            MethodSpec {
                name: "setState",
                proto: "(IJFJ)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_state_with_time,
            },
            MethodSpec {
                name: "setBufferedPosition",
                proto: "(J)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_buffered_position,
            },
            MethodSpec {
                name: "setActions",
                proto: "(J)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_actions,
            },
            MethodSpec {
                name: "setErrorMessage",
                proto: "(Ljava/lang/CharSequence;)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_error_message,
            },
            MethodSpec {
                name: "setActiveQueueItemId",
                proto: "(J)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_active_item_id,
            },
            MethodSpec {
                name: "setExtras",
                proto: "(Landroid/os/Bundle;)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_set_extras,
            },
            MethodSpec {
                name: "addCustomAction",
                proto: "(Landroid/media/session/PlaybackState$CustomAction;)Landroid/media/session/PlaybackState$Builder;",
                handler: playback_builder_add_custom_action,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/media/session/PlaybackState;",
                handler: playback_builder_build,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaMetadata;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "containsKey",
                proto: "(Ljava/lang/String;)Z",
                handler: metadata_contains_key,
            },
            MethodSpec {
                name: "getString",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: metadata_get_string,
            },
            MethodSpec {
                name: "getText",
                proto: "(Ljava/lang/String;)Ljava/lang/CharSequence;",
                handler: metadata_get_string,
            },
            MethodSpec {
                name: "getLong",
                proto: "(Ljava/lang/String;)J",
                handler: metadata_get_long,
            },
            MethodSpec {
                name: "describeContents",
                proto: "()I",
                handler: return_zero,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/media/MediaMetadata$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: metadata_builder_init,
            },
            MethodSpec {
                name: "putString",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Landroid/media/MediaMetadata$Builder;",
                handler: metadata_builder_put,
            },
            MethodSpec {
                name: "putText",
                proto: "(Ljava/lang/String;Ljava/lang/CharSequence;)Landroid/media/MediaMetadata$Builder;",
                handler: metadata_builder_put,
            },
            MethodSpec {
                name: "putLong",
                proto: "(Ljava/lang/String;J)Landroid/media/MediaMetadata$Builder;",
                handler: metadata_builder_put_long,
            },
            MethodSpec {
                name: "putBitmap",
                proto: "(Ljava/lang/String;Landroid/graphics/Bitmap;)Landroid/media/MediaMetadata$Builder;",
                handler: metadata_builder_put,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/media/MediaMetadata;",
                handler: metadata_builder_build,
            },
        ],
    },
];

fn return_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_zero(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn throw_illegal_argument(call: &FrameworkCall<'_>, message: &str) -> DexExecutionResult {
    let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
    let _ = call.write_field(
        &ex,
        &DexFieldId {
            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
            name: "detailMessage".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
        },
        DexValue::String(Rc::from(message)),
    );
    DexExecutionResult::Throw(ex)
}

fn unpack_long_arg(args: &[DexValue], index: usize) -> Option<i64> {
    match args.get(index) {
        Some(DexValue::Long(v)) => Some(*v),
        Some(DexValue::Int(v)) => Some(i64::from(*v)),
        _ => None,
    }
}

fn invoke_guest_void_callback(
    call: &mut FrameworkCall<'_>,
    target: &DexValue,
    method_name: &str,
    parameters: Vec<String>,
    shorty: &str,
    extra_args: Vec<DexValue>,
) -> Result<Option<DexValue>> {
    let Some(class_descriptor) = call.value_class_descriptor(target).map(str::to_owned) else {
        return Ok(None);
    };
    let method = DexMethodId {
        class_descriptor: class_descriptor.clone(),
        name: method_name.to_owned(),
        proto: DexProto {
            shorty: shorty.to_owned(),
            return_type: "V".to_owned(),
            parameters,
        },
    };
    let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&class_descriptor, &method)?
    else {
        return Ok(None);
    };
    let mut invoke_args = Vec::with_capacity(extra_args.len() + 1);
    invoke_args.push(target.clone());
    invoke_args.extend(extra_args);
    match call
        .vm()
        .execute_method(None, &resolved, Some(&invoke_args), call.depth() + 1)?
    {
        DexExecutionResult::Throw(exc) => Ok(Some(exc)),
        _ => Ok(None),
    }
}

fn controller_transport_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/media/session/MediaController;".to_owned(),
        name: "mTransportControls".to_owned(),
        type_descriptor: "Landroid/media/session/MediaController$TransportControls;".to_owned(),
    }
}

fn allocate_controller_for_session(
    call: &mut FrameworkCall<'_>,
    controller_obj: &DexValue,
    session_key: &str,
) {
    let transport = call.alloc_object("Landroid/media/session/MediaController$TransportControls;");
    call.write_field(
        controller_obj,
        &controller_transport_field(),
        transport.clone(),
    );
    let controller_key = call.value_identity_key(controller_obj);
    let transport_key = call.value_identity_key(&transport);
    let mut audio = call.vm().framework().audio.borrow_mut();
    audio
        .media_controller_to_session
        .insert(controller_key, session_key.to_owned());
    audio
        .media_transport_to_session
        .insert(transport_key, session_key.to_owned());
}

// cite: frameworks-base MediaSession.java#MediaSession
fn session_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(context), Some(tag_arg)) = (
        args.first().cloned(),
        args.get(1).cloned(),
        args.get(2).cloned(),
    ) else {
        return Ok(None);
    };
    if matches!(context, DexValue::Null) {
        return Ok(Some(throw_illegal_argument(
            call,
            "context cannot be null.",
        )));
    }
    let Some(tag) = call.vm().string_text(&tag_arg).filter(|s| !s.is_empty()) else {
        return Ok(Some(throw_illegal_argument(
            call,
            "tag cannot be null or empty",
        )));
    };
    let extras = args
        .get(3)
        .cloned()
        .filter(|v| !matches!(v, DexValue::Null));
    let session_key = call.value_identity_key(&receiver);
    let token = call.alloc_object("Landroid/media/session/MediaSession$Token;");
    let token_key = call.value_identity_key(&token);
    let controller = call.alloc_object("Landroid/media/session/MediaController;");
    allocate_controller_for_session(call, &controller, &session_key);
    let mut audio = call.vm().framework().audio.borrow_mut();
    audio
        .media_session_by_token
        .insert(token_key, session_key.clone());
    audio.media_sessions.insert(
        session_key,
        MediaSessionEntry {
            token,
            controller,
            tag,
            active: false,
            flags: 0,
            callback: None,
            playback_state: None,
            metadata: None,
            session_activity: None,
            media_button_receiver: None,
            extras,
            controller_callbacks: Vec::new(),
            released: false,
        },
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#getSessionToken
fn session_get_token(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let token = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_sessions
        .get(&key)
        .map(|s| s.token.clone())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(token)))
}

// cite: frameworks-base MediaSession.java#getController
fn session_get_controller(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let controller = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_sessions
        .get(&key)
        .map(|s| s.controller.clone())
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(controller)))
}

// cite: frameworks-base MediaSession.java#setCallback
fn session_set_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(cb)) = (args.first(), args.get(1)) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let callback = if matches!(cb, DexValue::Null) {
        None
    } else {
        Some(cb.clone())
    };
    if let Some(entry) = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_sessions
        .get_mut(&key)
    {
        entry.callback = callback;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#setPlaybackState
fn session_set_playback_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, state]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let state_val = state.clone();
    let callbacks = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_sessions.get_mut(&key) else {
            return Ok(Some(DexExecutionResult::Void));
        };
        entry.playback_state = if matches!(state_val, DexValue::Null) {
            None
        } else {
            Some(state_val.clone())
        };
        entry.controller_callbacks.clone()
    };
    for cb in callbacks {
        if let Some(exc) = invoke_guest_void_callback(
            call,
            &cb,
            "onPlaybackStateChanged",
            vec!["Landroid/media/session/PlaybackState;".to_owned()],
            "VL",
            vec![state_val.clone()],
        )? {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#setMetadata
fn session_set_metadata(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, metadata]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let meta_val = metadata.clone();
    let callbacks = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_sessions.get_mut(&key) else {
            return Ok(Some(DexExecutionResult::Void));
        };
        entry.metadata = if matches!(meta_val, DexValue::Null) {
            None
        } else {
            Some(meta_val.clone())
        };
        entry.controller_callbacks.clone()
    };
    for cb in callbacks {
        if let Some(exc) = invoke_guest_void_callback(
            call,
            &cb,
            "onMetadataChanged",
            vec!["Landroid/media/MediaMetadata;".to_owned()],
            "VL",
            vec![meta_val.clone()],
        )? {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#setActive
fn session_set_active(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(active)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_sessions
        .get_mut(&key)
    {
        entry.active = *active != 0;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#isActive
fn session_is_active(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let active = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_sessions
        .get(&key)
        .is_some_and(|s| s.active && !s.released);
    Ok(Some(DexExecutionResult::Int(i32::from(active))))
}

// cite: frameworks-base MediaSession.java#setFlags
fn session_set_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(entry) = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_sessions
        .get_mut(&key)
    {
        entry.flags = *flags;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#setMediaButtonReceiver
fn session_set_media_button_receiver(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pi]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let val = if matches!(pi, DexValue::Null) {
        None
    } else {
        Some(pi.clone())
    };
    if let Some(entry) = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_sessions
        .get_mut(&key)
    {
        entry.media_button_receiver = val;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#setSessionActivity
fn session_set_session_activity(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pi]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let val = if matches!(pi, DexValue::Null) {
        None
    } else {
        Some(pi.clone())
    };
    if let Some(entry) = call
        .vm()
        .framework()
        .audio
        .borrow_mut()
        .media_sessions
        .get_mut(&key)
    {
        entry.session_activity = val;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#setExtras
fn session_set_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, bundle]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let val = bundle.clone();
    let callbacks = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_sessions.get_mut(&key) else {
            return Ok(Some(DexExecutionResult::Void));
        };
        entry.extras = if matches!(val, DexValue::Null) {
            None
        } else {
            Some(val.clone())
        };
        entry.controller_callbacks.clone()
    };
    for cb in callbacks {
        if let Some(exc) = invoke_guest_void_callback(
            call,
            &cb,
            "onExtrasChanged",
            vec!["Landroid/os/Bundle;".to_owned()],
            "VL",
            vec![val.clone()],
        )? {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#release
fn session_release(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let callbacks = {
        let mut audio = call.vm().framework().audio.borrow_mut();
        let Some(entry) = audio.media_sessions.get_mut(&key) else {
            return Ok(Some(DexExecutionResult::Void));
        };
        entry.released = true;
        entry.active = false;
        entry.callback = None;
        std::mem::take(&mut entry.controller_callbacks)
    };
    for cb in callbacks {
        if let Some(exc) = invoke_guest_void_callback(
            call,
            &cb,
            "onSessionDestroyed",
            Vec::new(),
            "V",
            Vec::new(),
        )? {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaSession.java#Token
fn token_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, other]) = call.args() else {
        return Ok(None);
    };
    let equal = !matches!(other, DexValue::Null)
        && call.value_identity_key(receiver) == call.value_identity_key(other);
    Ok(Some(DexExecutionResult::Int(i32::from(equal))))
}

// cite: frameworks-base MediaSession.java#Token
fn token_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let mut hash = 0i32;
    for byte in key.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(byte));
    }
    Ok(Some(DexExecutionResult::Int(hash)))
}

// cite: frameworks-base MediaController.java#MediaController
fn controller_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, context, token]) = call.args() else {
        return Ok(None);
    };
    if matches!(context, DexValue::Null) {
        return Ok(Some(throw_illegal_argument(
            call,
            "context shouldn't be null",
        )));
    }
    if matches!(token, DexValue::Null) {
        return Ok(Some(throw_illegal_argument(
            call,
            "token shouldn't be null",
        )));
    }
    let receiver = receiver.clone();
    let token_key = call.value_identity_key(token);
    let session_key = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_session_by_token
        .get(&token_key)
        .cloned();
    if let Some(session_key) = session_key {
        allocate_controller_for_session(call, &receiver, &session_key);
    } else {
        let transport =
            call.alloc_object("Landroid/media/session/MediaController$TransportControls;");
        call.write_field(&receiver, &controller_transport_field(), transport);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn controller_session_key(call: &FrameworkCall<'_>, controller: &DexValue) -> Option<String> {
    let key = call.value_identity_key(controller);
    call.vm()
        .framework()
        .audio
        .borrow()
        .media_controller_to_session
        .get(&key)
        .cloned()
}

// cite: frameworks-base MediaController.java#getTransportControls
fn controller_get_transport_controls(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(existing) = call.read_field(&receiver, &controller_transport_field()) {
        if !matches!(existing, DexValue::Null) {
            return Ok(Some(DexExecutionResult::Value(existing)));
        }
    }
    let transport = call.alloc_object("Landroid/media/session/MediaController$TransportControls;");
    call.write_field(&receiver, &controller_transport_field(), transport.clone());
    if let Some(session_key) = controller_session_key(call, &receiver) {
        let transport_key = call.value_identity_key(&transport);
        call.vm()
            .framework()
            .audio
            .borrow_mut()
            .media_transport_to_session
            .insert(transport_key, session_key);
    }
    Ok(Some(DexExecutionResult::Value(transport)))
}

// cite: frameworks-base MediaController.java#getPlaybackState
fn controller_get_playback_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let state = controller_session_key(call, receiver)
        .and_then(|sk| {
            call.vm()
                .framework()
                .audio
                .borrow()
                .media_sessions
                .get(&sk)
                .and_then(|s| s.playback_state.clone())
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(state)))
}

// cite: frameworks-base MediaController.java#getMetadata
fn controller_get_metadata(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let meta = controller_session_key(call, receiver)
        .and_then(|sk| {
            call.vm()
                .framework()
                .audio
                .borrow()
                .media_sessions
                .get(&sk)
                .and_then(|s| s.metadata.clone())
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(meta)))
}

// cite: frameworks-base MediaController.java#getSessionToken
fn controller_get_session_token(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let token = controller_session_key(call, receiver)
        .and_then(|sk| {
            call.vm()
                .framework()
                .audio
                .borrow()
                .media_sessions
                .get(&sk)
                .map(|s| s.token.clone())
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(token)))
}

// cite: frameworks-base MediaController.java#getExtras
fn controller_get_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let extras = controller_session_key(call, receiver)
        .and_then(|sk| {
            call.vm()
                .framework()
                .audio
                .borrow()
                .media_sessions
                .get(&sk)
                .and_then(|s| s.extras.clone())
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(extras)))
}

// cite: frameworks-base MediaController.java#getFlags
fn controller_get_flags(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let flags = controller_session_key(call, receiver)
        .and_then(|sk| {
            call.vm()
                .framework()
                .audio
                .borrow()
                .media_sessions
                .get(&sk)
                .map(|s| i64::from(s.flags))
        })
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(flags))))
}

// cite: frameworks-base MediaController.java#getTag
fn controller_get_tag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let tag = controller_session_key(call, receiver)
        .and_then(|sk| {
            call.vm()
                .framework()
                .audio
                .borrow()
                .media_sessions
                .get(&sk)
                .map(|s| DexValue::String(Rc::from(s.tag.as_str())))
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(tag)))
}

// cite: frameworks-base MediaController.java#registerCallback
fn controller_register_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(cb)) = (args.first(), args.get(1)) else {
        return Ok(None);
    };
    if matches!(cb, DexValue::Null) {
        return Ok(Some(throw_illegal_argument(
            call,
            "callback must not be null",
        )));
    }
    let cb_clone = cb.clone();
    let cb_key = call.value_identity_key(&cb_clone);
    if let Some(session_key) = controller_session_key(call, receiver) {
        let mut audio = call.vm().framework().audio.borrow_mut();
        if let Some(entry) = audio.media_sessions.get_mut(&session_key) {
            if !entry
                .controller_callbacks
                .iter()
                .any(|existing| call.value_identity_key(existing) == cb_key)
            {
                entry.controller_callbacks.push(cb_clone);
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaController.java#unregisterCallback
fn controller_unregister_callback(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, cb]) = call.args() else {
        return Ok(None);
    };
    if matches!(cb, DexValue::Null) {
        return Ok(Some(throw_illegal_argument(
            call,
            "callback must not be null",
        )));
    }
    let cb_key = call.value_identity_key(cb);
    if let Some(session_key) = controller_session_key(call, receiver) {
        let mut audio = call.vm().framework().audio.borrow_mut();
        if let Some(entry) = audio.media_sessions.get_mut(&session_key) {
            entry
                .controller_callbacks
                .retain(|existing| call.value_identity_key(existing) != cb_key);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn dispatch_transport_callback(
    call: &mut FrameworkCall<'_>,
    transport: &DexValue,
    method_name: &str,
    parameters: Vec<String>,
    shorty: &str,
    extra_args: Vec<DexValue>,
) -> Result<Option<DexExecutionResult>> {
    let t_key = call.value_identity_key(transport);
    let callback = {
        let audio = call.vm().framework().audio.borrow();
        audio
            .media_transport_to_session
            .get(&t_key)
            .and_then(|sk| audio.media_sessions.get(sk))
            .and_then(|s| s.callback.clone())
    };
    if let Some(cb) = callback {
        if let Some(exc) =
            invoke_guest_void_callback(call, &cb, method_name, parameters, shorty, extra_args)?
        {
            return Ok(Some(DexExecutionResult::Throw(exc)));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaController.java#TransportControls, play
fn transport_play(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(call, &receiver, "onPlay", Vec::new(), "V", Vec::new())
}

// cite: frameworks-base MediaController.java#TransportControls, pause
fn transport_pause(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(call, &receiver, "onPause", Vec::new(), "V", Vec::new())
}

// cite: frameworks-base MediaController.java#TransportControls, stop
fn transport_stop(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(call, &receiver, "onStop", Vec::new(), "V", Vec::new())
}

// cite: frameworks-base MediaController.java#TransportControls, seekTo
fn transport_seek_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first().cloned() else {
        return Ok(None);
    };
    let Some(pos) = unpack_long_arg(args, 1) else {
        return Ok(None);
    };
    dispatch_transport_callback(
        call,
        &receiver,
        "onSeekTo",
        vec!["J".to_owned()],
        "VJ",
        vec![DexValue::Long(pos)],
    )
}

// cite: frameworks-base MediaController.java#TransportControls, fastForward
fn transport_fast_forward(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(
        call,
        &receiver,
        "onFastForward",
        Vec::new(),
        "V",
        Vec::new(),
    )
}

// cite: frameworks-base MediaController.java#TransportControls, rewind
fn transport_rewind(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(call, &receiver, "onRewind", Vec::new(), "V", Vec::new())
}

// cite: frameworks-base MediaController.java#TransportControls, skipToNext
fn transport_skip_to_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(call, &receiver, "onSkipToNext", Vec::new(), "V", Vec::new())
}

// cite: frameworks-base MediaController.java#TransportControls, skipToPrevious
fn transport_skip_to_previous(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    dispatch_transport_callback(
        call,
        &receiver,
        "onSkipToPrevious",
        Vec::new(),
        "V",
        Vec::new(),
    )
}

// cite: frameworks-base MediaController.java#TransportControls, sendCustomAction
fn transport_send_custom_action(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, action, args_bundle]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let action = action.clone();
    let args_bundle = args_bundle.clone();
    dispatch_transport_callback(
        call,
        &receiver,
        "onCustomAction",
        vec![
            "Ljava/lang/String;".to_owned(),
            "Landroid/os/Bundle;".to_owned(),
        ],
        "VLL",
        vec![action, args_bundle],
    )
}

// cite: frameworks-base PlaybackState.java#Builder
fn playback_builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .insert(key, PlaybackStateData::default());
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PlaybackState.java#Builder
fn playback_builder_init_from(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, from]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let from_key = call.value_identity_key(from);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let data = audio
        .playback_states
        .get(&from_key)
        .cloned()
        .unwrap_or_default();
    audio.playback_states.insert(key, data);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base PlaybackState.java#Builder, setState
fn playback_builder_set_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, state, position, speed) = match args {
        [r, DexValue::Int(st), DexValue::Long(pos), spd] => {
            (r, *st, *pos, dex_value_as_f32(spd, 0.0))
        }
        [r, DexValue::Int(st), DexValue::Long(pos), DexValue::Long(_), spd] => {
            (r, *st, *pos, dex_value_as_f32(spd, 0.0))
        }
        _ => return Ok(None),
    };
    let update_time = call.vm().current_monotonic_time_nanos() / 1_000_000;
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let data = audio.playback_states.entry(key).or_default();
    data.state = state;
    data.position = position;
    data.speed = speed;
    data.update_time = update_time;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, setState
fn playback_builder_set_state_with_time(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, state, position, speed, update_time) = match args {
        [r, DexValue::Int(st), DexValue::Long(pos), spd, DexValue::Long(t)] => {
            (r, *st, *pos, dex_value_as_f32(spd, 0.0), *t)
        }
        [r, DexValue::Int(st), DexValue::Long(pos), DexValue::Long(_), spd, DexValue::Long(t), DexValue::Long(_)] => {
            (r, *st, *pos, dex_value_as_f32(spd, 0.0), *t)
        }
        _ => return Ok(None),
    };
    let key = call.value_identity_key(receiver);
    let mut audio = call.vm().framework().audio.borrow_mut();
    let data = audio.playback_states.entry(key).or_default();
    data.state = state;
    data.position = position;
    data.speed = speed;
    data.update_time = update_time;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, setBufferedPosition
fn playback_builder_set_buffered_position(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let Some(pos) = unpack_long_arg(args, 1) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .entry(key)
        .or_default()
        .buffered_position = pos;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, setActions
fn playback_builder_set_actions(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let Some(actions) = unpack_long_arg(args, 1) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .entry(key)
        .or_default()
        .actions = actions;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, setErrorMessage
fn playback_builder_set_error_message(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, msg]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .entry(key)
        .or_default()
        .error_message = if matches!(msg, DexValue::Null) {
        None
    } else {
        Some(msg.clone())
    };
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, setActiveQueueItemId
fn playback_builder_set_active_item_id(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let Some(receiver) = args.first() else {
        return Ok(None);
    };
    let Some(id) = unpack_long_arg(args, 1) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .entry(key)
        .or_default()
        .active_item_id = id;
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, setExtras
fn playback_builder_set_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, bundle]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .entry(key)
        .or_default()
        .extras = if matches!(bundle, DexValue::Null) {
        None
    } else {
        Some(bundle.clone())
    };
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, addCustomAction
fn playback_builder_add_custom_action(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, action]) = call.args() else {
        return Ok(None);
    };
    if !matches!(action, DexValue::Null) {
        let key = call.value_identity_key(receiver);
        call.vm()
            .framework()
            .audio
            .borrow_mut()
            .playback_states
            .entry(key)
            .or_default()
            .custom_actions
            .push(action.clone());
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base PlaybackState.java#Builder, build
fn playback_builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let builder_key = call.value_identity_key(receiver);
    let data = call
        .vm()
        .framework()
        .audio
        .borrow()
        .playback_states
        .get(&builder_key)
        .cloned()
        .unwrap_or_default();
    let state_obj = call.alloc_object("Landroid/media/session/PlaybackState;");
    let state_key = call.value_identity_key(&state_obj);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .playback_states
        .insert(state_key, data);
    Ok(Some(DexExecutionResult::Value(state_obj)))
}

fn read_playback_state(call: &FrameworkCall<'_>, receiver: &DexValue) -> PlaybackStateData {
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow()
        .playback_states
        .get(&key)
        .cloned()
        .unwrap_or_default()
}

// cite: frameworks-base PlaybackState.java#getState
fn playback_state_get_state(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        read_playback_state(call, receiver).state,
    )))
}

// cite: frameworks-base PlaybackState.java#getPosition
fn playback_state_get_position(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        read_playback_state(call, receiver).position,
    ))))
}

// cite: frameworks-base PlaybackState.java#getBufferedPosition
fn playback_state_get_buffered_position(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        read_playback_state(call, receiver).buffered_position,
    ))))
}

// cite: frameworks-base PlaybackState.java#getPlaybackSpeed
fn playback_state_get_speed(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Float(
        read_playback_state(call, receiver).speed,
    ))))
}

// cite: frameworks-base PlaybackState.java#getActions
fn playback_state_get_actions(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        read_playback_state(call, receiver).actions,
    ))))
}

// cite: frameworks-base PlaybackState.java#getLastPositionUpdateTime
fn playback_state_get_update_time(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        read_playback_state(call, receiver).update_time,
    ))))
}

// cite: frameworks-base PlaybackState.java#getErrorMessage
fn playback_state_get_error_message(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        read_playback_state(call, receiver)
            .error_message
            .unwrap_or(DexValue::Null),
    )))
}

// cite: frameworks-base PlaybackState.java#getActiveQueueItemId
fn playback_state_get_active_item_id(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        read_playback_state(call, receiver).active_item_id,
    ))))
}

// cite: frameworks-base PlaybackState.java#getExtras
fn playback_state_get_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        read_playback_state(call, receiver)
            .extras
            .unwrap_or(DexValue::Null),
    )))
}

// cite: frameworks-base PlaybackState.java#getCustomActions
fn playback_state_get_custom_actions(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let actions = read_playback_state(call, receiver).custom_actions;
    let list = call.vm().new_array_list(actions, call.depth())?;
    Ok(Some(DexExecutionResult::Value(list)))
}

// cite: frameworks-base MediaMetadata.java#Builder
fn metadata_builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_metadata
        .insert(key, HashMap::new());
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base MediaMetadata.java#Builder, putString, putText, putBitmap
fn metadata_builder_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, key_arg, val]) = call.args() else {
        return Ok(None);
    };
    if let Some(k) = call.vm().string_text(key_arg) {
        let map_key = call.value_identity_key(receiver);
        call.vm()
            .framework()
            .audio
            .borrow_mut()
            .media_metadata
            .entry(map_key)
            .or_default()
            .insert(k, val.clone());
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base MediaMetadata.java#Builder, putLong
fn metadata_builder_put_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (Some(receiver), Some(key_arg)) = (args.first(), args.get(1)) else {
        return Ok(None);
    };
    let Some(val) = unpack_long_arg(args, 2) else {
        return Ok(None);
    };
    if let Some(k) = call.vm().string_text(key_arg) {
        let map_key = call.value_identity_key(receiver);
        call.vm()
            .framework()
            .audio
            .borrow_mut()
            .media_metadata
            .entry(map_key)
            .or_default()
            .insert(k, DexValue::Long(val));
    }
    Ok(Some(DexExecutionResult::Value(receiver.clone())))
}

// cite: frameworks-base MediaMetadata.java#Builder, build
fn metadata_builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let builder_key = call.value_identity_key(receiver);
    let data = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_metadata
        .get(&builder_key)
        .cloned()
        .unwrap_or_default();
    let obj = call.alloc_object("Landroid/media/MediaMetadata;");
    let obj_key = call.value_identity_key(&obj);
    call.vm()
        .framework()
        .audio
        .borrow_mut()
        .media_metadata
        .insert(obj_key, data);
    Ok(Some(DexExecutionResult::Value(obj)))
}

// cite: frameworks-base MediaMetadata.java#containsKey
fn metadata_contains_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, key_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(k) = call.vm().string_text(key_arg) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    let map_key = call.value_identity_key(receiver);
    let found = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_metadata
        .get(&map_key)
        .is_some_and(|m| m.contains_key(&k));
    Ok(Some(DexExecutionResult::Int(i32::from(found))))
}

// cite: frameworks-base MediaMetadata.java#getString, getText
fn metadata_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, key_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(k) = call.vm().string_text(key_arg) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let map_key = call.value_identity_key(receiver);
    let val = call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_metadata
        .get(&map_key)
        .and_then(|m| m.get(&k))
        .cloned()
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(val)))
}

// cite: frameworks-base MediaMetadata.java#getLong
fn metadata_get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, key_arg]) = call.args() else {
        return Ok(None);
    };
    let Some(k) = call.vm().string_text(key_arg) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Long(0))));
    };
    let map_key = call.value_identity_key(receiver);
    let val = match call
        .vm()
        .framework()
        .audio
        .borrow()
        .media_metadata
        .get(&map_key)
        .and_then(|m| m.get(&k))
    {
        Some(DexValue::Long(v)) => *v,
        Some(DexValue::Int(v)) => i64::from(*v),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Long(val))))
}
