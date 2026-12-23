use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, FrameworkNewInstanceKind,
    InstanceFieldSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_ABSTRACT, ACC_FINAL,
    ACC_PUBLIC,
};

fn default_int_zero(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn default_long_zero(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Long(0))
}

fn default_null(_ctx: &FrameworkFieldContext<'_>, _obj: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

const fn writable_int_field(name: &'static str) -> InstanceFieldSpec {
    InstanceFieldSpec {
        name,
        type_descriptor: "I",
        default: default_int_zero,
        writable: true,
    }
}

const fn writable_long_field(name: &'static str) -> InstanceFieldSpec {
    InstanceFieldSpec {
        name,
        type_descriptor: "J",
        default: default_long_zero,
        writable: true,
    }
}

const fn writable_obj_field(
    name: &'static str,
    type_descriptor: &'static str,
) -> InstanceFieldSpec {
    InstanceFieldSpec {
        name,
        type_descriptor,
        default: default_null,
        writable: true,
    }
}

// cite: frameworks-base Notification.java#Notification, Builder, Action, Style, MediaStyle, BigTextStyle, InboxStyle, DecoratedCustomViewStyle, DecoratedMediaCustomViewStyle, BubbleMetadata
// cite: frameworks-base NotificationChannel.java#NotificationChannel
// cite: frameworks-base NotificationManager.java#NotificationManager
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/app/NotificationChannel;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base NotificationChannel.java#NotificationChannel, getId, getName, getDescription, getImportance, setDescription, setGroup, setShowBadge, setSound, enableLights, setLightColor, enableVibration, setVibrationPattern, setImportance, setLockscreenVisibility
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
                handler: channel_init,
            },
            MethodSpec {
                name: "getId",
                proto: "()Ljava/lang/String;",
                handler: channel_get_id,
            },
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/CharSequence;",
                handler: channel_get_name,
            },
            MethodSpec {
                name: "getDescription",
                proto: "()Ljava/lang/String;",
                handler: channel_get_description,
            },
            MethodSpec {
                name: "getImportance",
                proto: "()I",
                handler: channel_get_importance,
            },
            MethodSpec {
                name: "setDescription",
                proto: "(Ljava/lang/String;)V",
                handler: channel_set_description,
            },
            MethodSpec {
                name: "setGroup",
                proto: "(Ljava/lang/String;)V",
                handler: channel_set_group,
            },
            MethodSpec {
                name: "setShowBadge",
                proto: "(Z)V",
                handler: channel_set_show_badge,
            },
            MethodSpec {
                name: "setSound",
                proto: "(Landroid/net/Uri;Landroid/media/AudioAttributes;)V",
                handler: channel_set_sound,
            },
            MethodSpec {
                name: "enableLights",
                proto: "(Z)V",
                handler: channel_enable_lights,
            },
            MethodSpec {
                name: "setLightColor",
                proto: "(I)V",
                handler: channel_set_light_color,
            },
            MethodSpec {
                name: "enableVibration",
                proto: "(Z)V",
                handler: channel_enable_vibration,
            },
            MethodSpec {
                name: "setVibrationPattern",
                proto: "([J)V",
                handler: channel_set_vibration_pattern,
            },
            MethodSpec {
                name: "setImportance",
                proto: "(I)V",
                handler: channel_set_importance,
            },
            MethodSpec {
                name: "setLockscreenVisibility",
                proto: "(I)V",
                handler: channel_set_lockscreen_visibility,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/NotificationManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base NotificationManager.java#VISIBILITY_NO_OVERRIDE, IMPORTANCE_UNSPECIFIED, IMPORTANCE_NONE, IMPORTANCE_MIN, IMPORTANCE_LOW, IMPORTANCE_DEFAULT, IMPORTANCE_HIGH, IMPORTANCE_MAX
            StaticFieldSpec {
                name: "VISIBILITY_NO_OVERRIDE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1000),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_UNSPECIFIED",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1000),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_NONE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_MIN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_LOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_HIGH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(4),
            },
            StaticFieldSpec {
                name: "IMPORTANCE_MAX",
                type_descriptor: "I",
                value: StaticFieldValue::Int(5),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base NotificationManager.java#createNotificationChannel, createNotificationChannels, getNotificationChannel, deleteNotificationChannel, notify, cancel, cancelAll, areNotificationsEnabled, getImportance
            MethodSpec {
                name: "createNotificationChannel",
                proto: "(Landroid/app/NotificationChannel;)V",
                handler: manager_create_channel,
            },
            MethodSpec {
                name: "createNotificationChannels",
                proto: "(Ljava/util/List;)V",
                handler: manager_create_channels,
            },
            MethodSpec {
                name: "getNotificationChannel",
                proto: "(Ljava/lang/String;)Landroid/app/NotificationChannel;",
                handler: manager_get_channel,
            },
            MethodSpec {
                name: "deleteNotificationChannel",
                proto: "(Ljava/lang/String;)V",
                handler: manager_delete_channel,
            },
            MethodSpec {
                name: "notify",
                proto: "(ILandroid/app/Notification;)V",
                handler: manager_notify_id,
            },
            MethodSpec {
                name: "notify",
                proto: "(Ljava/lang/String;ILandroid/app/Notification;)V",
                handler: manager_notify_tag_id,
            },
            MethodSpec {
                name: "cancel",
                proto: "(I)V",
                handler: manager_cancel_id,
            },
            MethodSpec {
                name: "cancel",
                proto: "(Ljava/lang/String;I)V",
                handler: manager_cancel_tag_id,
            },
            MethodSpec {
                name: "cancelAll",
                proto: "()V",
                handler: manager_cancel_all,
            },
            // cite: frameworks-base NotificationManager.java#getActiveNotifications
            MethodSpec {
                name: "getActiveNotifications",
                proto: "()[Landroid/service/notification/StatusBarNotification;",
                handler: manager_get_active_notifications,
            },
            MethodSpec {
                name: "areNotificationsEnabled",
                proto: "()Z",
                handler: return_one,
            },
            MethodSpec {
                name: "getImportance",
                proto: "()I",
                handler: manager_get_importance,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base Notification.java#DEFAULT_ALL, DEFAULT_SOUND, DEFAULT_VIBRATE, DEFAULT_LIGHTS, FLAG_SHOW_LIGHTS, FLAG_ONGOING_EVENT, FLAG_INSISTENT, FLAG_ONLY_ALERT_ONCE, FLAG_AUTO_CANCEL, FLAG_NO_CLEAR, FLAG_FOREGROUND_SERVICE, FLAG_HIGH_PRIORITY, FLAG_LOCAL_ONLY, FLAG_GROUP_SUMMARY, PRIORITY_DEFAULT, PRIORITY_LOW, PRIORITY_MIN, PRIORITY_HIGH, PRIORITY_MAX, COLOR_DEFAULT, VISIBILITY_PUBLIC, VISIBILITY_PRIVATE, VISIBILITY_SECRET
            StaticFieldSpec {
                name: "DEFAULT_ALL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1),
            },
            StaticFieldSpec {
                name: "DEFAULT_SOUND",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "DEFAULT_VIBRATE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "DEFAULT_LIGHTS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(4),
            },
            StaticFieldSpec {
                name: "FLAG_SHOW_LIGHTS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0001),
            },
            StaticFieldSpec {
                name: "FLAG_ONGOING_EVENT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0002),
            },
            StaticFieldSpec {
                name: "FLAG_INSISTENT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0004),
            },
            StaticFieldSpec {
                name: "FLAG_ONLY_ALERT_ONCE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0008),
            },
            StaticFieldSpec {
                name: "FLAG_AUTO_CANCEL",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0010),
            },
            StaticFieldSpec {
                name: "FLAG_NO_CLEAR",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0020),
            },
            StaticFieldSpec {
                name: "FLAG_FOREGROUND_SERVICE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0040),
            },
            StaticFieldSpec {
                name: "FLAG_HIGH_PRIORITY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0080),
            },
            StaticFieldSpec {
                name: "FLAG_LOCAL_ONLY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0100),
            },
            StaticFieldSpec {
                name: "FLAG_GROUP_SUMMARY",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0x0000_0200),
            },
            StaticFieldSpec {
                name: "PRIORITY_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "PRIORITY_LOW",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1),
            },
            StaticFieldSpec {
                name: "PRIORITY_MIN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-2),
            },
            StaticFieldSpec {
                name: "PRIORITY_HIGH",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "PRIORITY_MAX",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "COLOR_DEFAULT",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "VISIBILITY_PUBLIC",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "VISIBILITY_PRIVATE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "VISIBILITY_SECRET",
                type_descriptor: "I",
                value: StaticFieldValue::Int(-1),
            },
        ],
        instance_fields: &[
            // cite: frameworks-base Notification.java#when, icon, iconLevel, number, contentIntent, deleteIntent, fullScreenIntent, tickerText, tickerView, contentView, bigContentView, headsUpContentView, largeIcon, sound, audioStreamType, audioAttributes, vibrate, ledARGB, ledOnMS, ledOffMS, defaults, flags, priority, color, visibility, category, extras, actions, publicVersion
            writable_long_field("when"),
            writable_int_field("icon"),
            writable_int_field("iconLevel"),
            writable_int_field("number"),
            writable_obj_field("contentIntent", "Landroid/app/PendingIntent;"),
            writable_obj_field("deleteIntent", "Landroid/app/PendingIntent;"),
            writable_obj_field("fullScreenIntent", "Landroid/app/PendingIntent;"),
            writable_obj_field("tickerText", "Ljava/lang/CharSequence;"),
            writable_obj_field("tickerView", "Landroid/widget/RemoteViews;"),
            writable_obj_field("contentView", "Landroid/widget/RemoteViews;"),
            writable_obj_field("bigContentView", "Landroid/widget/RemoteViews;"),
            writable_obj_field("headsUpContentView", "Landroid/widget/RemoteViews;"),
            writable_obj_field("largeIcon", "Landroid/graphics/Bitmap;"),
            writable_obj_field("sound", "Landroid/net/Uri;"),
            writable_int_field("audioStreamType"),
            writable_obj_field("audioAttributes", "Landroid/media/AudioAttributes;"),
            writable_obj_field("vibrate", "[J"),
            writable_int_field("ledARGB"),
            writable_int_field("ledOnMS"),
            writable_int_field("ledOffMS"),
            writable_int_field("defaults"),
            writable_int_field("flags"),
            writable_int_field("priority"),
            writable_int_field("color"),
            writable_int_field("visibility"),
            writable_obj_field("category", "Ljava/lang/String;"),
            writable_obj_field("extras", "Landroid/os/Bundle;"),
            writable_obj_field("actions", "[Landroid/app/Notification$Action;"),
            writable_obj_field("publicVersion", "Landroid/app/Notification;"),
        ],
        methods: &[
            // cite: frameworks-base Notification.java#Notification, getChannelId
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: notification_init,
            },
            MethodSpec {
                name: "getChannelId",
                proto: "()Ljava/lang/String;",
                handler: notification_get_channel_id,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#Builder
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: builder_init_context,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/String;)V",
                handler: builder_init_context_channel,
            },
            MethodSpec {
                name: "setChannelId",
                proto: "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
                handler: builder_set_channel_id,
            },
            MethodSpec {
                name: "setWhen",
                proto: "(J)Landroid/app/Notification$Builder;",
                handler: builder_set_when,
            },
            MethodSpec {
                name: "setSmallIcon",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_small_icon,
            },
            MethodSpec {
                name: "setSmallIcon",
                proto: "(II)Landroid/app/Notification$Builder;",
                handler: builder_set_small_icon_level,
            },
            MethodSpec {
                name: "setSmallIcon",
                proto: "(Landroid/graphics/drawable/Icon;)Landroid/app/Notification$Builder;",
                handler: builder_set_small_icon_obj,
            },
            MethodSpec {
                name: "setContent",
                proto: "(Landroid/widget/RemoteViews;)Landroid/app/Notification$Builder;",
                handler: builder_set_content,
            },
            MethodSpec {
                name: "setCustomContentView",
                proto: "(Landroid/widget/RemoteViews;)Landroid/app/Notification$Builder;",
                handler: builder_set_content,
            },
            MethodSpec {
                name: "setCustomBigContentView",
                proto: "(Landroid/widget/RemoteViews;)Landroid/app/Notification$Builder;",
                handler: builder_set_big_content_view,
            },
            MethodSpec {
                name: "setCustomHeadsUpContentView",
                proto: "(Landroid/widget/RemoteViews;)Landroid/app/Notification$Builder;",
                handler: builder_set_heads_up_content_view,
            },
            MethodSpec {
                name: "setTicker",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                handler: builder_set_ticker,
            },
            MethodSpec {
                name: "setTicker",
                proto: "(Ljava/lang/CharSequence;Landroid/widget/RemoteViews;)Landroid/app/Notification$Builder;",
                handler: builder_set_ticker_with_views,
            },
            MethodSpec {
                name: "setVibrate",
                proto: "([J)Landroid/app/Notification$Builder;",
                handler: builder_set_vibrate,
            },
            MethodSpec {
                name: "setLights",
                proto: "(III)Landroid/app/Notification$Builder;",
                handler: builder_set_lights,
            },
            MethodSpec {
                name: "setOngoing",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_ongoing,
            },
            MethodSpec {
                name: "setOnlyAlertOnce",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_only_alert_once,
            },
            MethodSpec {
                name: "setAutoCancel",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_auto_cancel,
            },
            MethodSpec {
                name: "setDefaults",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_defaults,
            },
            MethodSpec {
                name: "setContentTitle",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                handler: builder_set_content_title,
            },
            MethodSpec {
                name: "setContentText",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                handler: builder_set_content_text,
            },
            MethodSpec {
                name: "setContentInfo",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                handler: builder_set_content_info,
            },
            MethodSpec {
                name: "setContentIntent",
                proto: "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;",
                handler: builder_set_content_intent,
            },
            MethodSpec {
                name: "setDeleteIntent",
                proto: "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;",
                handler: builder_set_delete_intent,
            },
            MethodSpec {
                name: "setFullScreenIntent",
                proto: "(Landroid/app/PendingIntent;Z)Landroid/app/Notification$Builder;",
                handler: builder_set_full_screen_intent,
            },
            MethodSpec {
                name: "setLargeIcon",
                proto: "(Landroid/graphics/Bitmap;)Landroid/app/Notification$Builder;",
                handler: builder_set_large_icon,
            },
            MethodSpec {
                name: "setLargeIcon",
                proto: "(Landroid/graphics/drawable/Icon;)Landroid/app/Notification$Builder;",
                handler: builder_set_large_icon_obj,
            },
            MethodSpec {
                name: "setNumber",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_number,
            },
            MethodSpec {
                name: "setProgress",
                proto: "(IIZ)Landroid/app/Notification$Builder;",
                handler: builder_set_progress,
            },
            MethodSpec {
                name: "setSubText",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                handler: builder_set_sub_text,
            },
            MethodSpec {
                name: "setUsesChronometer",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_uses_chronometer,
            },
            MethodSpec {
                name: "setPriority",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_priority,
            },
            MethodSpec {
                name: "setShowWhen",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_show_when,
            },
            MethodSpec {
                name: "setLocalOnly",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_local_only,
            },
            MethodSpec {
                name: "setGroup",
                proto: "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
                handler: builder_set_group,
            },
            MethodSpec {
                name: "setGroupSummary",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_group_summary,
            },
            MethodSpec {
                name: "setSortKey",
                proto: "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
                handler: builder_set_sort_key,
            },
            MethodSpec {
                name: "setCategory",
                proto: "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
                handler: builder_set_category,
            },
            MethodSpec {
                name: "setColor",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_color,
            },
            MethodSpec {
                name: "setVisibility",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_visibility,
            },
            MethodSpec {
                name: "setPublicVersion",
                proto: "(Landroid/app/Notification;)Landroid/app/Notification$Builder;",
                handler: builder_set_public_version,
            },
            MethodSpec {
                name: "setSound",
                proto: "(Landroid/net/Uri;)Landroid/app/Notification$Builder;",
                handler: builder_set_sound_uri,
            },
            MethodSpec {
                name: "setSound",
                proto: "(Landroid/net/Uri;Landroid/media/AudioAttributes;)Landroid/app/Notification$Builder;",
                handler: builder_set_sound_uri_attrs,
            },
            MethodSpec {
                name: "setSound",
                proto: "(Landroid/net/Uri;I)Landroid/app/Notification$Builder;",
                handler: builder_set_sound_uri_stream,
            },
            MethodSpec {
                name: "setExtras",
                proto: "(Landroid/os/Bundle;)Landroid/app/Notification$Builder;",
                handler: builder_set_extras,
            },
            MethodSpec {
                name: "addExtras",
                proto: "(Landroid/os/Bundle;)Landroid/app/Notification$Builder;",
                handler: builder_add_extras,
            },
            MethodSpec {
                name: "setRemoteInputHistory",
                proto: "([Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                handler: builder_set_remote_input_history,
            },
            MethodSpec {
                name: "setBadgeIconType",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_badge_icon_type,
            },
            MethodSpec {
                name: "setShortcutId",
                proto: "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
                handler: builder_set_shortcut_id,
            },
            MethodSpec {
                name: "setTimeoutAfter",
                proto: "(J)Landroid/app/Notification$Builder;",
                handler: builder_set_timeout_after,
            },
            MethodSpec {
                name: "setGroupAlertBehavior",
                proto: "(I)Landroid/app/Notification$Builder;",
                handler: builder_set_group_alert_behavior,
            },
            MethodSpec {
                name: "setColorized",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_colorized,
            },
            MethodSpec {
                name: "setAllowSystemGeneratedContextualActions",
                proto: "(Z)Landroid/app/Notification$Builder;",
                handler: builder_set_allow_contextual_actions,
            },
            MethodSpec {
                name: "setBubbleMetadata",
                proto: "(Landroid/app/Notification$BubbleMetadata;)Landroid/app/Notification$Builder;",
                handler: builder_set_bubble_metadata,
            },
            MethodSpec {
                name: "setStyle",
                proto: "(Landroid/app/Notification$Style;)Landroid/app/Notification$Builder;",
                handler: builder_set_style,
            },
            MethodSpec {
                name: "addAction",
                proto: "(Landroid/app/Notification$Action;)Landroid/app/Notification$Builder;",
                handler: builder_add_action,
            },
            MethodSpec {
                name: "addAction",
                proto: "(ILjava/lang/CharSequence;Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;",
                handler: builder_add_action_fields,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/app/Notification;",
                handler: builder_build,
            },
            MethodSpec {
                name: "getNotification",
                proto: "()Landroid/app/Notification;",
                handler: builder_build,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$Action;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[
            // cite: frameworks-base Notification.java#icon, title, actionIntent
            writable_int_field("icon"),
            writable_obj_field("title", "Ljava/lang/CharSequence;"),
            writable_obj_field("actionIntent", "Landroid/app/PendingIntent;"),
        ],
        methods: &[
            // cite: frameworks-base Notification.java#getExtras
            MethodSpec {
                name: "getExtras",
                proto: "()Landroid/os/Bundle;",
                handler: action_get_extras,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$Action$Builder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#Action
            MethodSpec {
                name: "<init>",
                proto: "(ILjava/lang/CharSequence;Landroid/app/PendingIntent;)V",
                handler: action_builder_init_res,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/graphics/drawable/Icon;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V",
                handler: action_builder_init_icon,
            },
            MethodSpec {
                name: "setAllowGeneratedReplies",
                proto: "(Z)Landroid/app/Notification$Action$Builder;",
                handler: action_builder_set_allow_generated_replies,
            },
            MethodSpec {
                name: "setSemanticAction",
                proto: "(I)Landroid/app/Notification$Action$Builder;",
                handler: action_builder_set_semantic_action,
            },
            MethodSpec {
                name: "setContextual",
                proto: "(Z)Landroid/app/Notification$Action$Builder;",
                handler: action_builder_set_contextual,
            },
            MethodSpec {
                name: "addExtras",
                proto: "(Landroid/os/Bundle;)Landroid/app/Notification$Action$Builder;",
                handler: action_builder_add_extras,
            },
            MethodSpec {
                name: "addRemoteInput",
                proto: "(Landroid/app/RemoteInput;)Landroid/app/Notification$Action$Builder;",
                handler: action_builder_add_remote_input,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/app/Notification$Action;",
                handler: action_builder_build,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$Style;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: Some(FrameworkNewInstanceKind::Abstract),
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
        descriptor: "Landroid/app/Notification$MediaStyle;",
        superclass: Some("Landroid/app/Notification$Style;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#MediaStyle
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "setShowActionsInCompactView",
                proto: "([I)Landroid/app/Notification$MediaStyle;",
                handler: media_style_set_show_actions_in_compact_view,
            },
            MethodSpec {
                name: "setMediaSession",
                proto: "(Landroid/media/session/MediaSession$Token;)Landroid/app/Notification$MediaStyle;",
                handler: media_style_set_media_session,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$BigTextStyle;",
        superclass: Some("Landroid/app/Notification$Style;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#BigTextStyle
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "bigText",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$BigTextStyle;",
                handler: big_text_style_big_text,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$InboxStyle;",
        superclass: Some("Landroid/app/Notification$Style;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#InboxStyle
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "addLine",
                proto: "(Ljava/lang/CharSequence;)Landroid/app/Notification$InboxStyle;",
                handler: inbox_style_add_line,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$DecoratedCustomViewStyle;",
        superclass: Some("Landroid/app/Notification$Style;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#DecoratedCustomViewStyle
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$DecoratedMediaCustomViewStyle;",
        superclass: Some("Landroid/app/Notification$MediaStyle;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Notification.java#DecoratedMediaCustomViewStyle
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/app/Notification$BubbleMetadata;",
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
        descriptor: "Landroid/app/RemoteInput;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_one(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn ensure_notification_extras(call: &FrameworkCall<'_>, notification: &DexValue) -> DexValue {
    let field = notification_field("extras", "Landroid/os/Bundle;");
    if let Some(existing) = call.read_field(notification, &field) {
        if !matches!(existing, DexValue::Null) {
            return existing;
        }
    }
    let extras = call.vm().allocate_object("Landroid/os/Bundle;".to_owned());
    call.write_field(notification, &field, extras.clone());
    extras
}

fn put_notification_extra(
    call: &FrameworkCall<'_>,
    notification: &DexValue,
    key: &str,
    value: DexValue,
) {
    let extras = ensure_notification_extras(call, notification);
    let extras_key = call.value_identity_key(&extras);
    call.collections_mut()
        .bundle_entries
        .insert((extras_key, key.to_owned()), value);
}

fn merge_bundle_entries(call: &FrameworkCall<'_>, target: &DexValue, source: &DexValue) {
    if matches!(source, DexValue::Null) {
        return;
    }
    let target_key = call.value_identity_key(target);
    let source_key = call.value_identity_key(source);
    let mut collections = call.collections_mut();
    let entries: Vec<(String, DexValue)> = collections
        .bundle_entries
        .iter()
        .filter(|((bundle, _), _)| bundle == &source_key)
        .map(|((_, key), value)| (key.clone(), value.clone()))
        .collect();
    for (key, value) in entries {
        collections
            .bundle_entries
            .insert((target_key.clone(), key), value);
    }
}

fn field_id(class_descriptor: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn channel_field(name: &str, type_descriptor: &str) -> DexFieldId {
    field_id("Landroid/app/NotificationChannel;", name, type_descriptor)
}

fn notification_field(name: &str, type_descriptor: &str) -> DexFieldId {
    field_id("Landroid/app/Notification;", name, type_descriptor)
}

fn builder_notification_field() -> DexFieldId {
    field_id(
        "Landroid/app/Notification$Builder;",
        "mN",
        "Landroid/app/Notification;",
    )
}

fn action_field(name: &str, type_descriptor: &str) -> DexFieldId {
    field_id("Landroid/app/Notification$Action;", name, type_descriptor)
}

fn action_builder_field(name: &str, type_descriptor: &str) -> DexFieldId {
    field_id(
        "Landroid/app/Notification$Action$Builder;",
        name,
        type_descriptor,
    )
}

// cite: frameworks-base NotificationChannel.java#NotificationChannel, DEFAULT_IMPORTANCE, DEFAULT_SHOW_BADGE, DEFAULT_VISIBILITY
fn channel_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, id, name, DexValue::Int(importance)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let id = id.clone();
    let name = name.clone();
    let importance = *importance;
    call.write_field(&receiver, &channel_field("mId", "Ljava/lang/String;"), id);
    call.write_field(
        &receiver,
        &channel_field("mName", "Ljava/lang/CharSequence;"),
        name,
    );
    call.write_field(
        &receiver,
        &channel_field("mImportance", "I"),
        DexValue::Int(importance),
    );
    call.write_field(
        &receiver,
        &channel_field("mShowBadge", "Z"),
        DexValue::Int(1),
    );
    call.write_field(
        &receiver,
        &channel_field("mLockscreenVisibility", "I"),
        DexValue::Int(-1000),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn channel_get_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let val = call
        .read_field(&receiver, &channel_field("mId", "Ljava/lang/String;"))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(val)))
}

fn channel_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let val = call
        .read_field(
            &receiver,
            &channel_field("mName", "Ljava/lang/CharSequence;"),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(val)))
}

fn channel_get_description(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let val = call
        .read_field(&receiver, &channel_field("mDesc", "Ljava/lang/String;"))
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(val)))
}

// cite: frameworks-base NotificationChannel.java#getImportance, IMPORTANCE_UNSPECIFIED
fn channel_get_importance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let importance = match call.read_field(&receiver, &channel_field("mImportance", "I")) {
        Some(DexValue::Int(v)) => v,
        _ => -1000,
    };
    Ok(Some(DexExecutionResult::Int(importance)))
}

fn channel_set_description(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, desc]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let desc = desc.clone();
    call.write_field(
        &receiver,
        &channel_field("mDesc", "Ljava/lang/String;"),
        desc,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn channel_set_group(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, group]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let group = group.clone();
    call.write_field(
        &receiver,
        &channel_field("mGroup", "Ljava/lang/String;"),
        group,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn channel_set_show_badge(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = val.clone();
    call.write_field(&receiver, &channel_field("mShowBadge", "Z"), val);
    Ok(Some(DexExecutionResult::Void))
}

fn channel_set_sound(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, sound, attrs]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sound = sound.clone();
    let attrs = attrs.clone();
    call.write_field(
        &receiver,
        &channel_field("mSound", "Landroid/net/Uri;"),
        sound,
    );
    call.write_field(
        &receiver,
        &channel_field("mAudioAttributes", "Landroid/media/AudioAttributes;"),
        attrs,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn channel_enable_lights(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = val.clone();
    call.write_field(&receiver, &channel_field("mLights", "Z"), val);
    Ok(Some(DexExecutionResult::Void))
}

fn channel_set_light_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = val.clone();
    call.write_field(&receiver, &channel_field("mLightColor", "I"), val);
    Ok(Some(DexExecutionResult::Void))
}

fn channel_enable_vibration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = val.clone();
    call.write_field(&receiver, &channel_field("mVibrationEnabled", "Z"), val);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base NotificationChannel.java#setVibrationPattern
fn channel_set_vibration_pattern(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pattern]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let pattern = pattern.clone();
    let enabled = !matches!(pattern, DexValue::Null)
        && call.vm().array_length(&pattern).is_some_and(|len| len > 0);
    call.write_field(&receiver, &channel_field("mVibration", "[J"), pattern);
    call.write_field(
        &receiver,
        &channel_field("mVibrationEnabled", "Z"),
        DexValue::Int(i32::from(enabled)),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn channel_set_importance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = val.clone();
    call.write_field(&receiver, &channel_field("mImportance", "I"), val);
    Ok(Some(DexExecutionResult::Void))
}

fn channel_set_lockscreen_visibility(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, val]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = val.clone();
    call.write_field(&receiver, &channel_field("mLockscreenVisibility", "I"), val);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base NotificationManager.java#createNotificationChannel
fn manager_create_channel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, channel]) = call.args() else {
        return Ok(None);
    };
    if matches!(channel, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let channel = channel.clone();
    if let Some(DexValue::String(id)) =
        call.read_field(&channel, &channel_field("mId", "Ljava/lang/String;"))
    {
        call.app_mut()
            .notification_channels
            .insert(id.to_string(), channel);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base NotificationManager.java#createNotificationChannels
fn manager_create_channels(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, list]) = call.args() else {
        return Ok(None);
    };
    if matches!(list, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let list = list.clone();
    let list_key = call.value_identity_key(&list);
    let mut channels = call
        .collections()
        .list_entries
        .get(&list_key)
        .cloned()
        .unwrap_or_default();
    if channels.is_empty() {
        let size_method = crate::dex::DexMethodId {
            class_descriptor: "Ljava/util/List;".to_owned(),
            name: "size".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        let get_method = crate::dex::DexMethodId {
            class_descriptor: "Ljava/util/List;".to_owned(),
            name: "get".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LI".to_owned(),
                return_type: "Ljava/lang/Object;".to_owned(),
                parameters: vec!["I".to_owned()],
            },
        };
        if let Some(desc) = call.value_class_descriptor(&list).map(str::to_owned) {
            if let (Some(size_res), Some(get_res)) = (
                call.vm()
                    .resolve_exact_method_in_class_hierarchy(&desc, &size_method)?,
                call.vm()
                    .resolve_exact_method_in_class_hierarchy(&desc, &get_method)?,
            ) {
                if let DexExecutionResult::Int(len) = call.vm().execute_method(
                    None,
                    &size_res,
                    Some(&[list.clone()]),
                    call.depth() + 1,
                )? {
                    for i in 0..len.max(0) {
                        if let DexExecutionResult::Value(item) = call.vm().execute_method(
                            None,
                            &get_res,
                            Some(&[list.clone(), DexValue::Int(i)]),
                            call.depth() + 1,
                        )? {
                            channels.push(item);
                        }
                    }
                }
            }
        }
    }
    for channel in channels {
        if let Some(DexValue::String(id)) =
            call.read_field(&channel, &channel_field("mId", "Ljava/lang/String;"))
        {
            call.app_mut()
                .notification_channels
                .insert(id.to_string(), channel);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn manager_get_channel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, id]) = call.args() else {
        return Ok(None);
    };
    let DexValue::String(id) = id else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let channel = call
        .app()
        .notification_channels
        .get(id.as_ref())
        .cloned()
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(channel)))
}

fn manager_delete_channel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, id]) = call.args() else {
        return Ok(None);
    };
    if let DexValue::String(id) = id {
        call.app_mut().notification_channels.remove(id.as_ref());
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base NotificationManager.java#notify
fn manager_notify_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, DexValue::Int(id), notification]) = call.args() else {
        return Ok(None);
    };
    if matches!(notification, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let id = *id;
    let notification = notification.clone();
    call.app_mut()
        .notifications
        .insert((None, id), notification);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base NotificationManager.java#notify
fn manager_notify_tag_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, tag, DexValue::Int(id), notification]) = call.args() else {
        return Ok(None);
    };
    if matches!(notification, DexValue::Null) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let tag = match tag {
        DexValue::String(s) => Some(s.to_string()),
        _ => None,
    };
    let id = *id;
    let notification = notification.clone();
    call.app_mut().notifications.insert((tag, id), notification);
    Ok(Some(DexExecutionResult::Void))
}

fn manager_cancel_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, DexValue::Int(id)]) = call.args() else {
        return Ok(None);
    };
    let id = *id;
    call.app_mut().notifications.remove(&(None, id));
    Ok(Some(DexExecutionResult::Void))
}

fn manager_cancel_tag_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_receiver, tag, DexValue::Int(id)]) = call.args() else {
        return Ok(None);
    };
    let tag = match tag {
        DexValue::String(s) => Some(s.to_string()),
        _ => None,
    };
    let id = *id;
    call.app_mut().notifications.remove(&(tag, id));
    Ok(Some(DexExecutionResult::Void))
}

fn manager_cancel_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    call.app_mut().notifications.clear();
    Ok(Some(DexExecutionResult::Void))
}

fn manager_get_active_notifications(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    if !call.app_mut().notifications.is_empty() {
        return Ok(None);
    }
    let array = call.vm().allocate_filled_array(
        "[Landroid/service/notification/StatusBarNotification;".to_owned(),
        Vec::new(),
    );
    Ok(Some(DexExecutionResult::Value(array)))
}

fn manager_get_importance(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(3)))
}

// cite: frameworks-base Notification.java#Notification
fn init_notification_fields(call: &FrameworkCall<'_>, notification: &DexValue) {
    let extras = call.vm().allocate_object("Landroid/os/Bundle;".to_owned());
    call.write_field(
        notification,
        &notification_field("extras", "Landroid/os/Bundle;"),
        extras,
    );
    call.write_field(
        notification,
        &notification_field("audioStreamType", "I"),
        DexValue::Int(-1),
    );
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    call.write_field(
        notification,
        &notification_field("when", "J"),
        DexValue::Long(now_ms),
    );
    call.write_field(
        notification,
        &notification_field("flags", "I"),
        DexValue::Int(0),
    );
}

fn notification_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    init_notification_fields(call, &receiver);
    Ok(Some(DexExecutionResult::Void))
}

fn notification_get_channel_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let channel = call
        .read_field(
            &receiver,
            &notification_field("mChannelId", "Ljava/lang/String;"),
        )
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(channel)))
}

fn ensure_builder_notification(call: &FrameworkCall<'_>, builder: &DexValue) -> DexValue {
    let field = builder_notification_field();
    if let Some(existing) = call.read_field(builder, &field) {
        if !matches!(existing, DexValue::Null) {
            return existing;
        }
    }
    let notification = call
        .vm()
        .allocate_object("Landroid/app/Notification;".to_owned());
    init_notification_fields(call, &notification);
    call.write_field(builder, &field, notification.clone());
    notification
}

fn builder_init_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let _ = ensure_builder_notification(call, &receiver);
    Ok(Some(DexExecutionResult::Void))
}

fn builder_init_context_channel(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, _context, channel_id]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let channel_id = channel_id.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mChannelId", "Ljava/lang/String;"),
        channel_id,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn builder_set_channel_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, channel_id]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let channel_id = channel_id.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mChannelId", "Ljava/lang/String;"),
        channel_id,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_flag(call: &FrameworkCall<'_>, builder: &DexValue, mask: i32, enabled: bool) {
    let notification = ensure_builder_notification(call, builder);
    let flags_field = notification_field("flags", "I");
    let current = match call.read_field(&notification, &flags_field) {
        Some(DexValue::Int(flags)) => flags,
        _ => 0,
    };
    let next = if enabled {
        current | mask
    } else {
        current & !mask
    };
    call.write_field(&notification, &flags_field, DexValue::Int(next));
}

fn builder_set_when(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(when) = call.arg(1).cloned() else {
        return Ok(None);
    };
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(&notification, &notification_field("when", "J"), when);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_small_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let icon = icon.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(&notification, &notification_field("icon", "I"), icon);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_small_icon_level(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon, level]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let icon = icon.clone();
    let level = level.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(&notification, &notification_field("icon", "I"), icon);
    call.write_field(&notification, &notification_field("iconLevel", "I"), level);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_content(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, views]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let views = views.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("contentView", "Landroid/widget/RemoteViews;"),
        views,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_big_content_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, views]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let views = views.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("bigContentView", "Landroid/widget/RemoteViews;"),
        views,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_heads_up_content_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, views]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let views = views.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("headsUpContentView", "Landroid/widget/RemoteViews;"),
        views,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_ticker(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, ticker]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let ticker = ticker.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("tickerText", "Ljava/lang/CharSequence;"),
        ticker,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_ticker_with_views(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, ticker, views]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let ticker = ticker.clone();
    let views = views.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("tickerText", "Ljava/lang/CharSequence;"),
        ticker,
    );
    call.write_field(
        &notification,
        &notification_field("tickerView", "Landroid/widget/RemoteViews;"),
        views,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_vibrate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, pattern]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let pattern = pattern.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(&notification, &notification_field("vibrate", "[J"), pattern);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setLights, FLAG_SHOW_LIGHTS
fn builder_set_lights(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, argb, DexValue::Int(on_ms), DexValue::Int(off_ms)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let argb = argb.clone();
    let on_ms = *on_ms;
    let off_ms = *off_ms;
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(&notification, &notification_field("ledARGB", "I"), argb);
    call.write_field(
        &notification,
        &notification_field("ledOnMS", "I"),
        DexValue::Int(on_ms),
    );
    call.write_field(
        &notification,
        &notification_field("ledOffMS", "I"),
        DexValue::Int(off_ms),
    );
    builder_set_flag(call, &receiver, 0x0000_0001, on_ms != 0 || off_ms != 0);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_ongoing(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    builder_set_flag(call, &receiver, 0x0000_0002, *val != 0);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_only_alert_once(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    builder_set_flag(call, &receiver, 0x0000_0008, *val != 0);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_auto_cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    builder_set_flag(call, &receiver, 0x0000_0010, *val != 0);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_local_only(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    builder_set_flag(call, &receiver, 0x0000_0100, *val != 0);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_group_summary(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    builder_set_flag(call, &receiver, 0x0000_0200, *val != 0);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_defaults(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, defaults]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let defaults = defaults.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("defaults", "I"),
        defaults,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_content_intent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, intent]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let intent = intent.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("contentIntent", "Landroid/app/PendingIntent;"),
        intent,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_delete_intent(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, intent]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let intent = intent.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("deleteIntent", "Landroid/app/PendingIntent;"),
        intent,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setFullScreenIntent, FLAG_HIGH_PRIORITY
fn builder_set_full_screen_intent(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, intent, DexValue::Int(high_priority)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let intent = intent.clone();
    let high_priority = *high_priority != 0;
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("fullScreenIntent", "Landroid/app/PendingIntent;"),
        intent,
    );
    builder_set_flag(call, &receiver, 0x0000_0080, high_priority);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_large_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, bitmap]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let bitmap = bitmap.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("largeIcon", "Landroid/graphics/Bitmap;"),
        bitmap,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_number(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, number]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let number = number.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(&notification, &notification_field("number", "I"), number);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_priority(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, priority]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let priority = priority.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("priority", "I"),
        priority,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_category(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, category]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let category = category.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("category", "Ljava/lang/String;"),
        category,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setColor, sanitizeColor
fn builder_set_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sanitized = if *color != 0 {
        *color | (0xFF00_0000u32 as i32)
    } else {
        0
    };
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("color", "I"),
        DexValue::Int(sanitized),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_visibility(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, visibility]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let visibility = visibility.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("visibility", "I"),
        visibility,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_public_version(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, public_version]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let public_version = public_version.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("publicVersion", "Landroid/app/Notification;"),
        public_version,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_sound_uri(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, sound]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sound = sound.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("sound", "Landroid/net/Uri;"),
        sound,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_sound_uri_attrs(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, sound, attrs]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sound = sound.clone();
    let attrs = attrs.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("sound", "Landroid/net/Uri;"),
        sound,
    );
    call.write_field(
        &notification,
        &notification_field("audioAttributes", "Landroid/media/AudioAttributes;"),
        attrs,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_set_sound_uri_stream(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, sound, stream_type]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sound = sound.clone();
    let stream_type = stream_type.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("sound", "Landroid/net/Uri;"),
        sound,
    );
    call.write_field(
        &notification,
        &notification_field("audioStreamType", "I"),
        stream_type,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setExtras, addExtras
fn builder_set_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, extras]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let extras = extras.clone();
    let notification = ensure_builder_notification(call, &receiver);
    let target = call.vm().allocate_object("Landroid/os/Bundle;".to_owned());
    if !matches!(extras, DexValue::Null) {
        merge_bundle_entries(call, &target, &extras);
    }
    call.write_field(
        &notification,
        &notification_field("extras", "Landroid/os/Bundle;"),
        target,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#addExtras
fn builder_add_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, extras]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let extras = extras.clone();
    let notification = ensure_builder_notification(call, &receiver);
    if !matches!(extras, DexValue::Null) {
        let target = ensure_notification_extras(call, &notification);
        merge_bundle_entries(call, &target, &extras);
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setSmallIcon
fn builder_set_small_icon_obj(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let icon = icon.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mSmallIcon", "Landroid/graphics/drawable/Icon;"),
        icon,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setLargeIcon
fn builder_set_large_icon_obj(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let icon = icon.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mLargeIcon", "Landroid/graphics/drawable/Icon;"),
        icon,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setContentTitle, EXTRA_TITLE
fn builder_set_content_title(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, title]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let title = title.clone();
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.title", title);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setContentText, EXTRA_TEXT
fn builder_set_content_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, text]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let text = text.clone();
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.text", text);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setContentInfo, EXTRA_INFO_TEXT
fn builder_set_content_info(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, info]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let info = info.clone();
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.infoText", info);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setSubText, EXTRA_SUB_TEXT
fn builder_set_sub_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, sub_text]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sub_text = sub_text.clone();
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.subText", sub_text);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setProgress, EXTRA_PROGRESS, EXTRA_PROGRESS_MAX, EXTRA_PROGRESS_INDETERMINATE
fn builder_set_progress(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(max), DexValue::Int(progress), DexValue::Int(indeterminate)]) =
        call.args()
    else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let max = *max;
    let progress = *progress;
    let indeterminate = *indeterminate;
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(
        call,
        &notification,
        "android.progressMax",
        DexValue::Int(max),
    );
    put_notification_extra(
        call,
        &notification,
        "android.progress",
        DexValue::Int(progress),
    );
    put_notification_extra(
        call,
        &notification,
        "android.progressIndeterminate",
        DexValue::Int(i32::from(indeterminate != 0)),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setUsesChronometer, EXTRA_SHOW_CHRONOMETER
fn builder_set_uses_chronometer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = i32::from(*val != 0);
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(
        call,
        &notification,
        "android.showChronometer",
        DexValue::Int(val),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setShowWhen, EXTRA_SHOW_WHEN
fn builder_set_show_when(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = i32::from(*val != 0);
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.showWhen", DexValue::Int(val));
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setGroup
fn builder_set_group(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, group]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let group = group.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mGroupKey", "Ljava/lang/String;"),
        group,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setSortKey
fn builder_set_sort_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, sort_key]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let sort_key = sort_key.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mSortKey", "Ljava/lang/String;"),
        sort_key,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setRemoteInputHistory, EXTRA_REMOTE_INPUT_HISTORY
fn builder_set_remote_input_history(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, history]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let history = history.clone();
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.remoteInputHistory", history);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setBadgeIconType
fn builder_set_badge_icon_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(icon)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let icon = *icon;
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mBadgeIcon", "I"),
        DexValue::Int(icon),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setShortcutId
fn builder_set_shortcut_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, shortcut_id]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let shortcut_id = shortcut_id.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mShortcutId", "Ljava/lang/String;"),
        shortcut_id,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setTimeoutAfter
fn builder_set_timeout_after(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, duration) = match args {
        [r, DexValue::Long(d)] | [r, DexValue::Long(d), _] => (r.clone(), *d),
        _ => return Ok(None),
    };
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mTimeout", "J"),
        DexValue::Long(duration),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setGroupAlertBehavior
fn builder_set_group_alert_behavior(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(behavior)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let behavior = *behavior;
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mGroupAlertBehavior", "I"),
        DexValue::Int(behavior),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setColorized, EXTRA_COLORIZED
fn builder_set_colorized(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = i32::from(*val != 0);
    let notification = ensure_builder_notification(call, &receiver);
    put_notification_extra(call, &notification, "android.colorized", DexValue::Int(val));
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setAllowSystemGeneratedContextualActions
fn builder_set_allow_contextual_actions(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let val = i32::from(*val != 0);
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field("mAllowSystemGeneratedContextualActions", "Z"),
        DexValue::Int(val),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setBubbleMetadata
fn builder_set_bubble_metadata(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, data]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let data = data.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &notification,
        &notification_field(
            "mBubbleMetadata",
            "Landroid/app/Notification$BubbleMetadata;",
        ),
        data,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#setStyle, EXTRA_TEMPLATE
fn builder_set_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, style]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let style = style.clone();
    let notification = ensure_builder_notification(call, &receiver);
    call.write_field(
        &receiver,
        &field_id(
            "Landroid/app/Notification$Builder;",
            "mStyle",
            "Landroid/app/Notification$Style;",
        ),
        style.clone(),
    );
    if let Some(desc) = call.value_class_descriptor(&style) {
        let java_name = desc
            .trim_start_matches('L')
            .trim_end_matches(';')
            .replace('/', ".");
        put_notification_extra(
            call,
            &notification,
            "android.template",
            DexValue::String(std::rc::Rc::from(java_name)),
        );
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_add_action(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, action]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let action = action.clone();
    if !matches!(action, DexValue::Null) {
        let notification = ensure_builder_notification(call, &receiver);
        let actions_field = notification_field("actions", "[Landroid/app/Notification$Action;");
        let mut items = call
            .read_field(&notification, &actions_field)
            .and_then(|arr| call.vm().array_to_vec(&arr))
            .unwrap_or_default();
        items.push(action);
        let new_array = call
            .vm()
            .allocate_filled_array("[Landroid/app/Notification$Action;".to_owned(), items);
        call.write_field(&notification, &actions_field, new_array);
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn builder_add_action_fields(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon, title, intent]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let action = call
        .vm()
        .allocate_object("Landroid/app/Notification$Action;".to_owned());
    call.write_field(&action, &action_field("icon", "I"), icon.clone());
    call.write_field(
        &action,
        &action_field("title", "Ljava/lang/CharSequence;"),
        title.clone(),
    );
    call.write_field(
        &action,
        &action_field("actionIntent", "Landroid/app/PendingIntent;"),
        intent.clone(),
    );
    let notification = ensure_builder_notification(call, &receiver);
    let actions_field = notification_field("actions", "[Landroid/app/Notification$Action;");
    let mut items = call
        .read_field(&notification, &actions_field)
        .and_then(|arr| call.vm().array_to_vec(&arr))
        .unwrap_or_default();
    items.push(action);
    let new_array = call
        .vm()
        .allocate_filled_array("[Landroid/app/Notification$Action;".to_owned(), items);
    call.write_field(&notification, &actions_field, new_array);
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#build
fn builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let notification = ensure_builder_notification(call, &receiver);
    Ok(Some(DexExecutionResult::Value(notification)))
}

fn action_get_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let extras_field = action_field("mExtras", "Landroid/os/Bundle;");
    if let Some(existing) = call.read_field(&receiver, &extras_field) {
        if !matches!(existing, DexValue::Null) {
            return Ok(Some(DexExecutionResult::Value(existing)));
        }
    }
    let bundle = call.vm().allocate_object("Landroid/os/Bundle;".to_owned());
    call.write_field(&receiver, &extras_field, bundle.clone());
    Ok(Some(DexExecutionResult::Value(bundle)))
}

fn action_builder_init_res(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon, title, intent]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(&receiver, &action_builder_field("mIcon", "I"), icon.clone());
    call.write_field(
        &receiver,
        &action_builder_field("mTitle", "Ljava/lang/CharSequence;"),
        title.clone(),
    );
    call.write_field(
        &receiver,
        &action_builder_field("mIntent", "Landroid/app/PendingIntent;"),
        intent.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Notification.java#Action
fn action_builder_init_icon(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, icon, title, intent]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(
        &receiver,
        &action_builder_field("mIcon", "I"),
        DexValue::Int(0),
    );
    call.write_field(
        &receiver,
        &action_builder_field("mIconObj", "Landroid/graphics/drawable/Icon;"),
        icon.clone(),
    );
    call.write_field(
        &receiver,
        &action_builder_field("mTitle", "Ljava/lang/CharSequence;"),
        title.clone(),
    );
    call.write_field(
        &receiver,
        &action_builder_field("mIntent", "Landroid/app/PendingIntent;"),
        intent.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Notification.java#Action
fn action_builder_set_allow_generated_replies(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(
        &receiver,
        &action_builder_field("mAllowGeneratedReplies", "Z"),
        DexValue::Int(i32::from(*val != 0)),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#Action
fn action_builder_set_semantic_action(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(
        &receiver,
        &action_builder_field("mSemanticAction", "I"),
        DexValue::Int(*val),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#Action
fn action_builder_set_contextual(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, DexValue::Int(val)]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    call.write_field(
        &receiver,
        &action_builder_field("mIsContextual", "Z"),
        DexValue::Int(i32::from(*val != 0)),
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#Action
fn action_builder_add_remote_input(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, remote_input]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let remote_input = remote_input.clone();
    if !matches!(remote_input, DexValue::Null) {
        let field = action_builder_field("mRemoteInputs", "[Landroid/app/RemoteInput;");
        let mut items = call
            .read_field(&receiver, &field)
            .and_then(|arr| call.vm().array_to_vec(&arr))
            .unwrap_or_default();
        items.push(remote_input);
        let arr = call
            .vm()
            .allocate_filled_array("[Landroid/app/RemoteInput;".to_owned(), items);
        call.write_field(&receiver, &field, arr);
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#Action
fn action_builder_add_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, extras]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let extras = extras.clone();
    if !matches!(extras, DexValue::Null) {
        let field = action_builder_field("mExtras", "Landroid/os/Bundle;");
        let target = match call.read_field(&receiver, &field) {
            Some(existing) if !matches!(existing, DexValue::Null) => existing,
            _ => {
                let bundle = call.vm().allocate_object("Landroid/os/Bundle;".to_owned());
                call.write_field(&receiver, &field, bundle.clone());
                bundle
            }
        };
        merge_bundle_entries(call, &target, &extras);
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#MediaStyle
fn media_style_set_show_actions_in_compact_view(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, actions]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let actions = actions.clone();
    call.write_field(
        &receiver,
        &field_id(
            "Landroid/app/Notification$MediaStyle;",
            "mActionsToShowInCompact",
            "[I",
        ),
        actions,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#MediaStyle, setMediaSession
fn media_style_set_media_session(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, token]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let token = token.clone();
    call.write_field(
        &receiver,
        &field_id(
            "Landroid/app/Notification$MediaStyle;",
            "mToken",
            "Landroid/media/session/MediaSession$Token;",
        ),
        token,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#BigTextStyle
fn big_text_style_big_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, text]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let text = text.clone();
    call.write_field(
        &receiver,
        &field_id(
            "Landroid/app/Notification$BigTextStyle;",
            "mBigText",
            "Ljava/lang/CharSequence;",
        ),
        text,
    );
    Ok(Some(DexExecutionResult::Value(receiver)))
}

// cite: frameworks-base Notification.java#InboxStyle
fn inbox_style_add_line(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, line]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    let line = line.clone();
    if !matches!(line, DexValue::Null) {
        let field = field_id(
            "Landroid/app/Notification$InboxStyle;",
            "mTexts",
            "[Ljava/lang/CharSequence;",
        );
        let mut items = call
            .read_field(&receiver, &field)
            .and_then(|arr| call.vm().array_to_vec(&arr))
            .unwrap_or_default();
        items.push(line);
        let arr = call
            .vm()
            .allocate_filled_array("[Ljava/lang/CharSequence;".to_owned(), items);
        call.write_field(&receiver, &field, arr);
    }
    Ok(Some(DexExecutionResult::Value(receiver)))
}

fn action_builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let action = call
        .vm()
        .allocate_object("Landroid/app/Notification$Action;".to_owned());
    let icon = call
        .read_field(&receiver, &action_builder_field("mIcon", "I"))
        .unwrap_or(DexValue::Int(0));
    let title = call
        .read_field(
            &receiver,
            &action_builder_field("mTitle", "Ljava/lang/CharSequence;"),
        )
        .unwrap_or(DexValue::Null);
    let intent = call
        .read_field(
            &receiver,
            &action_builder_field("mIntent", "Landroid/app/PendingIntent;"),
        )
        .unwrap_or(DexValue::Null);
    let extras = call
        .read_field(
            &receiver,
            &action_builder_field("mExtras", "Landroid/os/Bundle;"),
        )
        .unwrap_or_else(|| call.vm().allocate_object("Landroid/os/Bundle;".to_owned()));
    call.write_field(&action, &action_field("icon", "I"), icon);
    call.write_field(
        &action,
        &action_field("title", "Ljava/lang/CharSequence;"),
        title,
    );
    call.write_field(
        &action,
        &action_field("actionIntent", "Landroid/app/PendingIntent;"),
        intent,
    );
    call.write_field(
        &action,
        &action_field("mExtras", "Landroid/os/Bundle;"),
        extras,
    );
    for (name, ty) in [
        ("mIconObj", "Landroid/graphics/drawable/Icon;"),
        ("mAllowGeneratedReplies", "Z"),
        ("mSemanticAction", "I"),
        ("mIsContextual", "Z"),
        ("mRemoteInputs", "[Landroid/app/RemoteInput;"),
    ] {
        if let Some(val) = call.read_field(&receiver, &action_builder_field(name, ty)) {
            call.write_field(&action, &action_field(name, ty), val);
        }
    }
    Ok(Some(DexExecutionResult::Value(action)))
}
