use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

// cite: frameworks-base Context.java#getSystemService, POWER_SERVICE
#[test]
fn builtin_context_get_system_service_returns_named_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("power")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/os/PowerManager;:power")
        )))
    );
}

// cite: frameworks-base Context.java#getSystemService, CONNECTIVITY_SERVICE
#[test]
fn frameworks_system_service_registry_returns_connectivity_manager() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("connectivity")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/net/ConnectivityManager;:connectivity")
        )))
    );
}

// cite: frameworks-base SystemServiceRegistry.java#ACCESSIBILITY_SERVICE, AccessibilityManager
#[test]
fn frameworks_system_service_registry_returns_typed_accessibility_manager() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("accessibility")),
    ]);
    let expected = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/accessibility/AccessibilityManager;:accessibility",
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(expected.clone()))
    );
    assert!(program.value_matches_type(
        &expected,
        "Landroid/view/accessibility/AccessibilityManager;"
    ));
}

// cite: frameworks-base SystemServiceRegistry.java#CLIPBOARD_SERVICE, ClipboardManager
// cite: frameworks-base ClipboardManager.java#ClipboardManager
#[test]
fn frameworks_system_service_registry_returns_clipboard_manager() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("clipboard")),
    ]);
    let expected = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/ClipboardManager;:clipboard",
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(expected.clone()))
    );
    assert!(program.value_matches_type(&expected, "Landroid/content/ClipboardManager;"));
    assert!(program.value_matches_type(&expected, "Landroid/text/ClipboardManager;"));
}

// cite: frameworks-base SystemServiceRegistry.java#VIBRATOR_MANAGER_SERVICE, VibratorManager, SystemVibratorManager
// cite: frameworks-base SystemVibratorManager.java#SystemVibratorManager
#[test]
fn frameworks_system_service_registry_returns_system_vibrator_manager() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("vibrator_manager")),
    ]);
    let expected = DexValue::Reference(std::rc::Rc::from(
        "Landroid/os/SystemVibratorManager;:vibrator_manager",
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(expected.clone()))
    );
    assert!(program.value_matches_type(&expected, "Landroid/os/VibratorManager;"));
}

// cite: frameworks-base SystemServiceRegistry.java#WINDOW_SERVICE, WindowManager
// cite: frameworks-base WindowManagerImpl.java#WindowManagerImpl
#[test]
fn frameworks_system_service_registry_returns_window_manager_impl() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("window")),
    ]);
    let expected =
        DexValue::Reference(std::rc::Rc::from("Landroid/view/WindowManagerImpl;:window"));

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(expected.clone()))
    );
    assert!(program.value_matches_type(&expected, "Landroid/view/WindowManager;"));
}

#[test]
fn builtin_context_get_system_service_class_returns_typed_service_reference() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Class;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Class;:Landroid/view/autofill/AutofillManager;",
        )),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/view/autofill/AutofillManager;:autofill")
        )))
    );
}

// cite: frameworks-base Context.java#getSystemService
// cite: frameworks-base SystemServiceRegistry.java#VIBRATOR_MANAGER_SERVICE, VibratorManager, SystemVibratorManager
#[test]
fn frameworks_context_system_service_by_class_uses_runtime_service_type() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/Class;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Class;:Landroid/os/VibratorManager;",
        )),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/os/SystemVibratorManager;:vibrator_manager")
        )))
    );
}

#[test]
fn builtin_context_get_main_looper_returns_main_looper() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getMainLooper".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/Looper;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/os/Looper;:main")
        )))
    );
}

#[test]
// cite: frameworks-base ContextImpl.java#getClassLoader
fn builtin_context_get_class_loader_returns_application_loader() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getClassLoader".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/ClassLoader;".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/lang/ClassLoader;.app")
        )))
    );
}

// cite: libcore Duration.java#ofMillis, ofSeconds, toNanos, toMillis, isZero
// cite: libcore LocalTime.java#ofNanoOfDay, toNanoOfDay, format
// cite: libcore DateTimeFormatter.java#ofPattern
#[test]
fn java_time_duration_and_local_time_format_contract() {
    let program = DexProgram::new(Vec::new());
    let of_millis = DexMethodId {
        class_descriptor: "Ljava/time/Duration;".to_owned(),
        name: "ofMillis".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/time/Duration;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let to_nanos = DexMethodId {
        class_descriptor: "Ljava/time/Duration;".to_owned(),
        name: "toNanos".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };
    let of_nano_of_day = DexMethodId {
        class_descriptor: "Ljava/time/LocalTime;".to_owned(),
        name: "ofNanoOfDay".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LJ".to_owned(),
            return_type: "Ljava/time/LocalTime;".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let of_pattern = DexMethodId {
        class_descriptor: "Ljava/time/format/DateTimeFormatter;".to_owned(),
        name: "ofPattern".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/time/format/DateTimeFormatter;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let format_time = DexMethodId {
        class_descriptor: "Ljava/time/LocalTime;".to_owned(),
        name: "format".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/time/format/DateTimeFormatter;".to_owned()],
        },
    };

    let Some(DexExecutionResult::Value(duration)) = program.invoke_method(
        &of_millis,
        Some(&test_invocation(vec![
            DexValue::Long(65_200),
            DexValue::Long(65_200),
        ])),
    ) else {
        panic!("Duration.ofMillis should return a Duration");
    };
    assert_eq!(
        program.invoke_method(&to_nanos, Some(&test_invocation(vec![duration]))),
        Some(DexExecutionResult::Value(DexValue::Long(65_200_000_000)))
    );

    let Some(DexExecutionResult::Value(local_time)) = program.invoke_method(
        &of_nano_of_day,
        Some(&test_invocation(vec![
            DexValue::Long(65_200_000_000),
            DexValue::Long(65_200_000_000),
        ])),
    ) else {
        panic!("LocalTime.ofNanoOfDay should return a LocalTime");
    };
    let Some(DexExecutionResult::Value(formatter)) = program.invoke_method(
        &of_pattern,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "mm:ss.S",
        ))])),
    ) else {
        panic!("DateTimeFormatter.ofPattern should return a formatter");
    };
    assert_eq!(
        program.invoke_method(
            &format_time,
            Some(&test_invocation(vec![local_time, formatter])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("01:05.2")
        )))
    );
}

// cite: frameworks-base AudioRecord.java#getMinBufferSize, startRecording, stop, getRecordingState
// cite: frameworks-base MediaFormat.java#createAudioFormat, setInteger, getInteger
// cite: frameworks-base MediaCodec.java#createEncoderByType, configure, start, dequeueInputBuffer, queueInputBuffer, dequeueOutputBuffer
#[test]
#[cfg_attr(
    not(feature = "media-ffmpeg"),
    ignore = "needs the media-ffmpeg AAC encoder"
)]
fn audio_record_and_media_codec_contract() {
    let program = DexProgram::new(Vec::new());
    let min_buf = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "getMinBufferSize".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IIII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned(), "I".to_owned(), "I".to_owned()],
        },
    };
    assert_eq!(
        program.invoke_method(
            &min_buf,
            Some(&test_invocation(vec![
                DexValue::Int(16_000),
                DexValue::Int(16),
                DexValue::Int(2),
            ])),
        ),
        Some(DexExecutionResult::Int(3200))
    );

    let create_format = DexMethodId {
        class_descriptor: "Landroid/media/MediaFormat;".to_owned(),
        name: "createAudioFormat".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLII".to_owned(),
            return_type: "Landroid/media/MediaFormat;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let get_int = DexMethodId {
        class_descriptor: "Landroid/media/MediaFormat;".to_owned(),
        name: "getInteger".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(fmt)) = program.invoke_method(
        &create_format,
        Some(&test_invocation(vec![
            DexValue::String(std::rc::Rc::from("audio/mp4a-latm")),
            DexValue::Int(16_000),
            DexValue::Int(1),
        ])),
    ) else {
        panic!("MediaFormat.createAudioFormat should return a format");
    };
    assert_eq!(
        program.invoke_method(
            &get_int,
            Some(&test_invocation(vec![
                fmt.clone(),
                DexValue::String(std::rc::Rc::from("sample-rate")),
            ])),
        ),
        Some(DexExecutionResult::Int(16_000))
    );

    let create_encoder = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "createEncoderByType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/media/MediaCodec;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let configure = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "configure".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLLI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/media/MediaFormat;".to_owned(),
                "Landroid/view/Surface;".to_owned(),
                "Landroid/media/MediaCrypto;".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let start = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "start".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let dequeue_out = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "dequeueOutputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
                "J".to_owned(),
            ],
        },
    };
    let Some(DexExecutionResult::Value(codec)) = program.invoke_method(
        &create_encoder,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "audio/mp4a-latm",
        ))])),
    ) else {
        panic!("MediaCodec.createEncoderByType should return a codec");
    };
    assert_eq!(
        program.invoke_method(
            &configure,
            Some(&test_invocation(vec![
                codec.clone(),
                fmt,
                DexValue::Null,
                DexValue::Null,
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&start, Some(&test_invocation(vec![codec.clone()]))),
        Some(DexExecutionResult::Void)
    );
    let info = program.allocate_object("Landroid/media/MediaCodec$BufferInfo;".to_owned());
    assert_eq!(
        program.invoke_method(
            &dequeue_out,
            Some(&test_invocation(vec![codec, info, DexValue::Long(0)])),
        ),
        Some(DexExecutionResult::Int(-2))
    );
}

// cite: libcore Objects.java#equals
// cite: libcore Deque.java#Deque
#[test]
fn objects_equals_and_array_deque_methods_contract() {
    let program = DexProgram::new(Vec::new());
    let equals = DexMethodId {
        class_descriptor: "Ljava/util/Objects;".to_owned(),
        name: "equals".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Ljava/lang/Object;".to_owned(),
                "Ljava/lang/Object;".to_owned(),
            ],
        },
    };
    assert_eq!(
        program.invoke_method(
            &equals,
            Some(&test_invocation(vec![DexValue::Null, DexValue::Null])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &equals,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("a")),
                DexValue::String(std::rc::Rc::from("a")),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &equals,
            Some(&test_invocation(vec![
                DexValue::String(std::rc::Rc::from("a")),
                DexValue::Null,
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );

    let deque = program.allocate_object("Ljava/util/ArrayDeque;".to_owned());
    let init = DexMethodId {
        class_descriptor: "Ljava/util/ArrayDeque;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let add_first = DexMethodId {
        class_descriptor: "Ljava/util/Deque;".to_owned(),
        name: "addFirst".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/Object;".to_owned()],
        },
    };
    let get_first = DexMethodId {
        class_descriptor: "Ljava/util/Deque;".to_owned(),
        name: "getFirst".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_empty = DexMethodId {
        class_descriptor: "Ljava/util/Deque;".to_owned(),
        name: "isEmpty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    assert_eq!(
        program.invoke_method(&init, Some(&test_invocation(vec![deque.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_empty, Some(&test_invocation(vec![deque.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &add_first,
            Some(&test_invocation(vec![
                deque.clone(),
                DexValue::String(std::rc::Rc::from("head")),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_empty, Some(&test_invocation(vec![deque.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&get_first, Some(&test_invocation(vec![deque]))),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("head")
        )))
    );
}

// cite: frameworks-base Intent.java#setFlags, addFlags, getFlags, setClass, getComponent
// cite: frameworks-base ContextImpl.java#checkSelfPermission
#[test]
fn intent_component_flags_and_context_null_permission_contracts() {
    let program = DexProgram::new(Vec::new());
    let intent = program.allocate_object("Landroid/content/Intent;".to_owned());
    let context = program.allocate_object("Landroid/app/Activity;".to_owned());
    let init_class = DexMethodId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "Ljava/lang/Class;".to_owned(),
            ],
        },
    };
    let set_flags = DexMethodId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "setFlags".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/content/Intent;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let add_flags = DexMethodId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "addFlags".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/content/Intent;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_flags = DexMethodId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "getFlags".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_component = DexMethodId {
        class_descriptor: "Landroid/content/Intent;".to_owned(),
        name: "getComponent".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/content/ComponentName;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let check_self_permission = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "checkSelfPermission".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    program.invoke_method(
        &init_class,
        Some(&test_invocation(vec![
            intent.clone(),
            context.clone(),
            DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Lcom/example/Target;")),
        ])),
    );
    assert!(matches!(
        program.invoke_method(&get_component, Some(&test_invocation(vec![intent.clone()]))),
        Some(DexExecutionResult::Value(DexValue::Object(_)))
    ));
    program.invoke_method(
        &set_flags,
        Some(&test_invocation(vec![intent.clone(), DexValue::Int(0x10)])),
    );
    program.invoke_method(
        &add_flags,
        Some(&test_invocation(vec![intent.clone(), DexValue::Int(0x04)])),
    );
    assert_eq!(
        program.invoke_method(&get_flags, Some(&test_invocation(vec![intent]))),
        Some(DexExecutionResult::Int(0x14))
    );
    assert!(matches!(
        program.invoke_method(
            &check_self_permission,
            Some(&test_invocation(vec![context, DexValue::Null]))
        ),
        Some(DexExecutionResult::Throw(_))
    ));
}

// cite: frameworks-base AudioRecord.java#AudioRecord, startRecording, stop, release, read, READ_NON_BLOCKING
#[test]
fn audio_record_capture_stream_reads_pcm16_pcm8_float_and_direct_byte_buffer() {
    let program = DexProgram::new(Vec::new());
    let ar_init = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let ar_start = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "startRecording".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ar_stop = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "stop".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ar_read_shorts_mode = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "read".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILIII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "[S".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let ar_read_bytes_mode = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "read".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILIII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "[B".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let ar_read_floats_mode = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "read".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILIII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "[F".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let ar_read_bb_mode = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "read".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Ljava/nio/ByteBuffer;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };

    let record = program.allocate_object("Landroid/media/AudioRecord;".to_owned());
    assert_eq!(
        program.invoke_method(
            &ar_init,
            Some(&test_invocation(vec![
                record.clone(),
                DexValue::Int(1),
                DexValue::Int(16_000),
                DexValue::Int(16),
                DexValue::Int(2),
                DexValue::Int(3200),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&ar_start, Some(&test_invocation(vec![record.clone()]))),
        Some(DexExecutionResult::Void)
    );

    let key = crate::framework::helpers::map_identity_key(&record);
    let manual = std::sync::Arc::new(crate::audio::AudioCaptureStream::new_manual(16_000, 1));
    program
        .runtime
        .framework
        .audio
        .borrow_mut()
        .audio_records
        .get_mut(&key)
        .expect("audio record entry should exist")
        .capture = Some(std::sync::Arc::clone(&manual));

    let short_buf = program.allocate_array("[S".to_owned(), 4).unwrap();
    assert_eq!(
        program.invoke_method(
            &ar_read_shorts_mode,
            Some(&test_invocation(vec![
                record.clone(),
                short_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(4),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(0))
    );

    manual.push_interleaved_f32(&[0.5, -0.5, 1.0, -1.0]);
    assert_eq!(
        program.invoke_method(
            &ar_read_shorts_mode,
            Some(&test_invocation(vec![
                record.clone(),
                short_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(4),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(4))
    );
    let s0 = program.fw().read_array_value(&short_buf, 0).unwrap();
    let s1 = program.fw().read_array_value(&short_buf, 1).unwrap();
    let s2 = program.fw().read_array_value(&short_buf, 2).unwrap();
    let s3 = program.fw().read_array_value(&short_buf, 3).unwrap();
    assert_eq!(s0, DexValue::Int(16_384));
    assert_eq!(s1, DexValue::Int(-16_384));
    assert_eq!(s2, DexValue::Int(32_767));
    assert_eq!(s3, DexValue::Int(-32_767));

    manual.push_interleaved_f32(&[0.5, -1.0]);
    let byte_buf = program.allocate_array("[B".to_owned(), 4).unwrap();
    assert_eq!(
        program.invoke_method(
            &ar_read_bytes_mode,
            Some(&test_invocation(vec![
                record.clone(),
                byte_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(4),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(4))
    );
    let expected_le: Vec<i32> = [16_384i16, -32_767i16]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .map(|b| i32::from(b as i8))
        .collect();
    for (idx, expected) in expected_le.into_iter().enumerate() {
        assert_eq!(
            program.fw().read_array_value(&byte_buf, idx as i32),
            Some(DexValue::Int(expected))
        );
    }

    let alloc_direct = DexMethodId {
        class_descriptor: "Ljava/nio/ByteBuffer;".to_owned(),
        name: "allocateDirect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/nio/ByteBuffer;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(direct_bb)) = program.invoke_method(
        &alloc_direct,
        Some(&test_invocation(vec![DexValue::Int(8)])),
    ) else {
        panic!("ByteBuffer.allocateDirect should return ByteBuffer");
    };
    manual.push_interleaved_f32(&[1.0, -0.5]);
    assert_eq!(
        program.invoke_method(
            &ar_read_bb_mode,
            Some(&test_invocation(vec![
                record.clone(),
                direct_bb.clone(),
                DexValue::Int(4),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(4))
    );
    let bb_key = crate::framework::helpers::map_identity_key(&direct_bb);
    {
        let nio = program.runtime.framework.nio.borrow();
        let nio_buf = nio.buffers.get(&bb_key).expect("direct buffer entry");
        assert_eq!(nio_buf.position, 0);
        let storage = nio_buf.storage.borrow();
        assert_eq!(&storage[0..2], &32_767i16.to_le_bytes());
        assert_eq!(&storage[2..4], &(-16_384i16).to_le_bytes());
    }

    assert_eq!(
        program.invoke_method(&ar_stop, Some(&test_invocation(vec![record]))),
        Some(DexExecutionResult::Void)
    );

    let float_rec = program.allocate_object("Landroid/media/AudioRecord;".to_owned());
    program.invoke_method(
        &ar_init,
        Some(&test_invocation(vec![
            float_rec.clone(),
            DexValue::Int(1),
            DexValue::Int(16_000),
            DexValue::Int(16),
            DexValue::Int(4),
            DexValue::Int(6400),
        ])),
    );
    program.invoke_method(&ar_start, Some(&test_invocation(vec![float_rec.clone()])));
    let fkey = crate::framework::helpers::map_identity_key(&float_rec);
    let fmanual = std::sync::Arc::new(crate::audio::AudioCaptureStream::new_manual(16_000, 1));
    program
        .runtime
        .framework
        .audio
        .borrow_mut()
        .audio_records
        .get_mut(&fkey)
        .unwrap()
        .capture = Some(std::sync::Arc::clone(&fmanual));
    fmanual.push_interleaved_f32(&[0.25, -0.75]);
    let float_buf = program.allocate_array("[F".to_owned(), 2).unwrap();
    assert_eq!(
        program.invoke_method(
            &ar_read_floats_mode,
            Some(&test_invocation(vec![
                float_rec.clone(),
                float_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(2),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.fw().read_array_value(&float_buf, 0),
        Some(DexValue::Int(0.25f32.to_bits() as i32))
    );
    assert_eq!(
        program.fw().read_array_value(&float_buf, 1),
        Some(DexValue::Int((-0.75f32).to_bits() as i32))
    );
    program.invoke_method(&ar_stop, Some(&test_invocation(vec![float_rec])));

    let pcm8_rec = program.allocate_object("Landroid/media/AudioRecord;".to_owned());
    program.invoke_method(
        &ar_init,
        Some(&test_invocation(vec![
            pcm8_rec.clone(),
            DexValue::Int(1),
            DexValue::Int(16_000),
            DexValue::Int(16),
            DexValue::Int(3),
            DexValue::Int(1600),
        ])),
    );
    program.invoke_method(&ar_start, Some(&test_invocation(vec![pcm8_rec.clone()])));
    let p8key = crate::framework::helpers::map_identity_key(&pcm8_rec);
    let p8manual = std::sync::Arc::new(crate::audio::AudioCaptureStream::new_manual(16_000, 1));
    program
        .runtime
        .framework
        .audio
        .borrow_mut()
        .audio_records
        .get_mut(&p8key)
        .unwrap()
        .capture = Some(std::sync::Arc::clone(&p8manual));
    p8manual.push_interleaved_f32(&[0.0, 1.0, -1.0]);
    let pcm8_buf = program.allocate_array("[B".to_owned(), 3).unwrap();
    assert_eq!(
        program.invoke_method(
            &ar_read_bytes_mode,
            Some(&test_invocation(vec![
                pcm8_rec.clone(),
                pcm8_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(3),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.fw().read_array_value(&pcm8_buf, 0),
        Some(DexValue::Int(i32::from(128u8 as i8)))
    );
    assert_eq!(
        program.fw().read_array_value(&pcm8_buf, 1),
        Some(DexValue::Int(i32::from(255u8 as i8)))
    );
    assert_eq!(
        program.fw().read_array_value(&pcm8_buf, 2),
        Some(DexValue::Int(i32::from(1u8 as i8)))
    );
    program.invoke_method(&ar_stop, Some(&test_invocation(vec![pcm8_rec])));
}

// cite: frameworks-base AudioRecord.java#read, READ_BLOCKING, stop, release
#[test]
fn audio_record_read_blocking_parks_background_thread_and_unparks_on_stop() {
    let program = DexProgram::new(Vec::new());
    let ar_init = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let ar_start = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "startRecording".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ar_stop = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "stop".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ar_read_shorts = DexMethodId {
        class_descriptor: "Landroid/media/AudioRecord;".to_owned(),
        name: "read".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["[S".to_owned(), "I".to_owned(), "I".to_owned()],
        },
    };

    let record = program.allocate_object("Landroid/media/AudioRecord;".to_owned());
    program.invoke_method(
        &ar_init,
        Some(&test_invocation(vec![
            record.clone(),
            DexValue::Int(1),
            DexValue::Int(16_000),
            DexValue::Int(16),
            DexValue::Int(2),
            DexValue::Int(3200),
        ])),
    );
    program.invoke_method(&ar_start, Some(&test_invocation(vec![record.clone()])));

    let key = crate::framework::helpers::map_identity_key(&record);
    let manual = std::sync::Arc::new(crate::audio::AudioCaptureStream::new_manual(16_000, 1));
    program
        .runtime
        .framework
        .audio
        .borrow_mut()
        .audio_records
        .get_mut(&key)
        .unwrap()
        .capture = Some(std::sync::Arc::clone(&manual));

    let short_buf = program.allocate_array("[S".to_owned(), 4).unwrap();
    let worker = DexValue::Object(DexObjectRef {
        id: 777,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Thread;"),
    });

    let blocked = program.with_current_guest_thread(worker.clone(), || {
        program.invoke_method(
            &ar_read_shorts,
            Some(&test_invocation(vec![
                record.clone(),
                short_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(4),
            ])),
        )
    });
    match blocked {
        Some(DexExecutionResult::Parked(mut parked)) => {
            assert!(parked.take_retry_invocation());
            let timeout = parked.park_timeout_nanos().expect("park timeout");
            assert!((2_000_000..=30_000_000).contains(&timeout));
        }
        other => panic!("expected READ_BLOCKING on empty capture to park, got {other:?}"),
    }
    assert_eq!(
        program
            .runtime
            .framework
            .audio
            .borrow()
            .audio_records
            .get(&key)
            .unwrap()
            .waiters,
        vec![worker.clone()]
    );

    manual.push_interleaved_f32(&[0.5, -0.5, 0.25, -0.25]);
    let resumed = program.with_current_guest_thread(worker.clone(), || {
        program.invoke_method(
            &ar_read_shorts,
            Some(&test_invocation(vec![
                record.clone(),
                short_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(4),
            ])),
        )
    });
    assert_eq!(resumed, Some(DexExecutionResult::Int(4)));
    assert!(program
        .runtime
        .framework
        .audio
        .borrow()
        .audio_records
        .get(&key)
        .unwrap()
        .waiters
        .is_empty());

    let blocked_again = program.with_current_guest_thread(worker.clone(), || {
        program.invoke_method(
            &ar_read_shorts,
            Some(&test_invocation(vec![
                record.clone(),
                short_buf.clone(),
                DexValue::Int(0),
                DexValue::Int(4),
            ])),
        )
    });
    assert!(matches!(blocked_again, Some(DexExecutionResult::Parked(_))));
    program
        .runtime
        .store_parked_thread(&worker, DexParkedExecution::retry_after_timeout(10_000_000))
        .unwrap();

    assert_eq!(
        program.invoke_method(&ar_stop, Some(&test_invocation(vec![record.clone()]))),
        Some(DexExecutionResult::Void)
    );
    {
        let vm = program.runtime.vm.borrow();
        assert!(vm.parked_threads.is_empty());
        assert_eq!(vm.thread_resumes.len(), 1);
        assert_eq!(vm.thread_resumes[0].thread, worker);
    }

    let after_stop = program.with_current_guest_thread(worker, || {
        program.invoke_method(
            &ar_read_shorts,
            Some(&test_invocation(vec![
                record,
                short_buf,
                DexValue::Int(0),
                DexValue::Int(4),
            ])),
        )
    });
    assert_eq!(after_stop, Some(DexExecutionResult::Int(0)));
}

// cite: frameworks-base MediaFormat.java#createAudioFormat, setInteger, getByteBuffer
// cite: frameworks-base MediaCodec.java#createEncoderByType, configure, start, dequeueInputBuffer, getInputBuffer, queueInputBuffer, dequeueOutputBuffer, getOutputBuffer, getOutputFormat, releaseOutputBuffer, stop, release
// cite: frameworks-base MediaMuxer.java#MediaMuxer, addTrack, start, writeSampleData, stop, release
// cite: libcore UUID.java#UUID, toString
#[cfg(all(
    feature = "media-ffmpeg",
    feature = "audio-decode",
    not(target_family = "wasm")
))]
#[test]
fn media_codec_aac_encoder_and_media_muxer_write_valid_m4a_via_guest_filesystem() {
    let app_dir = std::env::temp_dir().join(format!(
        "aesopfenestra-media-muxer-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&app_dir);
    let data_dir = app_dir.join("apps/com.example/data");
    let files_dir = data_dir.join("files");
    let shared_dir = app_dir.join("storage");
    std::fs::create_dir_all(&files_dir).expect("files dir should be created");
    std::fs::create_dir_all(&shared_dir).expect("shared dir should be created");
    let program =
        DexProgram::with_guest_filesystem(Vec::new(), "com.example", data_dir.clone(), shared_dir)
            .expect("program should load guest filesystem");

    let uuid = construct(
        &program,
        "Ljava/util/UUID;",
        &["J", "J"],
        &[
            DexValue::Long(0x0123_4567_89ab_cdef_u64 as i64),
            DexValue::Long(0xfedc_ba98_7654_3210_u64 as i64),
        ],
    );
    assert_eq!(
        text(&program, &uuid),
        "01234567-89ab-cdef-fedc-ba9876543210"
    );

    let create_format = DexMethodId {
        class_descriptor: "Landroid/media/MediaFormat;".to_owned(),
        name: "createAudioFormat".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLII".to_owned(),
            return_type: "Landroid/media/MediaFormat;".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let set_int = DexMethodId {
        class_descriptor: "Landroid/media/MediaFormat;".to_owned(),
        name: "setInteger".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let get_bb = DexMethodId {
        class_descriptor: "Landroid/media/MediaFormat;".to_owned(),
        name: "getByteBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/nio/ByteBuffer;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(fmt)) = program.invoke_method(
        &create_format,
        Some(&test_invocation(vec![
            DexValue::String(std::rc::Rc::from("audio/mp4a-latm")),
            DexValue::Int(32_000),
            DexValue::Int(1),
        ])),
    ) else {
        panic!("MediaFormat.createAudioFormat should return MediaFormat");
    };
    program.invoke_method(
        &set_int,
        Some(&test_invocation(vec![
            fmt.clone(),
            DexValue::String(std::rc::Rc::from("bitrate")),
            DexValue::Int(48_000),
        ])),
    );

    let create_enc = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "createEncoderByType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/media/MediaCodec;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let configure = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "configure".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLLI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/media/MediaFormat;".to_owned(),
                "Landroid/view/Surface;".to_owned(),
                "Landroid/media/MediaCrypto;".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let start_codec = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "start".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let dequeue_in = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "dequeueInputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let get_in = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "getInputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/nio/ByteBuffer;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let queue_in = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "queueInputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIIJI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "J".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let dequeue_out = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "dequeueOutputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILJ".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
                "J".to_owned(),
            ],
        },
    };
    let get_out = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "getOutputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/nio/ByteBuffer;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_out_fmt = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "getOutputFormat".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/media/MediaFormat;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let rel_out = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "releaseOutputBuffer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Z".to_owned()],
        },
    };
    let stop_codec = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "stop".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let release_codec = DexMethodId {
        class_descriptor: "Landroid/media/MediaCodec;".to_owned(),
        name: "release".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(codec)) = program.invoke_method(
        &create_enc,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            "audio/mp4a-latm",
        ))])),
    ) else {
        panic!("MediaCodec.createEncoderByType should return codec");
    };
    program.invoke_method(
        &configure,
        Some(&test_invocation(vec![
            codec.clone(),
            fmt,
            DexValue::Null,
            DexValue::Null,
            DexValue::Int(1),
        ])),
    );
    program.invoke_method(&start_codec, Some(&test_invocation(vec![codec.clone()])));

    let info = program.allocate_object("Landroid/media/MediaCodec$BufferInfo;".to_owned());
    assert_eq!(
        program.invoke_method(
            &dequeue_out,
            Some(&test_invocation(vec![
                codec.clone(),
                info.clone(),
                DexValue::Long(0),
            ])),
        ),
        Some(DexExecutionResult::Int(-2))
    );
    let Some(DexExecutionResult::Value(out_fmt)) =
        program.invoke_method(&get_out_fmt, Some(&test_invocation(vec![codec.clone()])))
    else {
        panic!("getOutputFormat should return MediaFormat");
    };
    let Some(DexExecutionResult::Value(csd_bb)) = program.invoke_method(
        &get_bb,
        Some(&test_invocation(vec![
            out_fmt.clone(),
            DexValue::String(std::rc::Rc::from("csd-0")),
        ])),
    ) else {
        panic!("output format should contain csd-0 ByteBuffer");
    };
    let csd_key = crate::framework::helpers::map_identity_key(&csd_bb);
    {
        let nio = program.runtime.framework.nio.borrow();
        let buf = nio.buffers.get(&csd_key).expect("csd-0 NIO buffer");
        assert!(
            buf.limit >= 2,
            "expected >= 2 bytes of AAC AudioSpecificConfig"
        );
    }

    let mux_init = DexMethodId {
        class_descriptor: "Landroid/media/MediaMuxer;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let mux_add = DexMethodId {
        class_descriptor: "Landroid/media/MediaMuxer;".to_owned(),
        name: "addTrack".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["Landroid/media/MediaFormat;".to_owned()],
        },
    };
    let mux_start = DexMethodId {
        class_descriptor: "Landroid/media/MediaMuxer;".to_owned(),
        name: "start".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let mux_write = DexMethodId {
        class_descriptor: "Landroid/media/MediaMuxer;".to_owned(),
        name: "writeSampleData".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VILL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Ljava/nio/ByteBuffer;".to_owned(),
                "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
            ],
        },
    };
    let mux_stop = DexMethodId {
        class_descriptor: "Landroid/media/MediaMuxer;".to_owned(),
        name: "stop".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let mux_release = DexMethodId {
        class_descriptor: "Landroid/media/MediaMuxer;".to_owned(),
        name: "release".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };

    let bad_mux = program.allocate_object("Landroid/media/MediaMuxer;".to_owned());
    assert!(matches!(
        program.invoke_method(
            &mux_init,
            Some(&test_invocation(vec![
                bad_mux.clone(),
                DexValue::Null,
                DexValue::Int(0),
            ])),
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert!(matches!(
        program.invoke_method(
            &mux_init,
            Some(&test_invocation(vec![
                bad_mux,
                DexValue::String(std::rc::Rc::from("/data/user/0/com.example/files/bad.m4a")),
                DexValue::Int(99),
            ])),
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let muxer = program.allocate_object("Landroid/media/MediaMuxer;".to_owned());
    let guest_out_path = "/data/user/0/com.example/files/recorded.m4a";
    assert_eq!(
        program.invoke_method(
            &mux_init,
            Some(&test_invocation(vec![
                muxer.clone(),
                DexValue::String(std::rc::Rc::from(guest_out_path)),
                DexValue::Int(0),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &mux_add,
            Some(&test_invocation(vec![muxer.clone(), out_fmt]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&mux_start, Some(&test_invocation(vec![muxer.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert!(matches!(
        program.invoke_method(&mux_start, Some(&test_invocation(vec![muxer.clone()]))),
        Some(DexExecutionResult::Throw(_))
    ));

    let total_samples = 8_000usize;
    let mut pcm_bytes = Vec::with_capacity(total_samples * 2);
    for i in 0..total_samples {
        let t = (i as f32) / 32_000.0;
        let sample =
            ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.6 * 32767.0).round() as i16;
        pcm_bytes.extend_from_slice(&sample.to_le_bytes());
    }

    let mut written_samples = 0usize;
    for chunk in pcm_bytes.chunks(2048) {
        let Some(DexExecutionResult::Int(in_idx)) = program.invoke_method(
            &dequeue_in,
            Some(&test_invocation(vec![codec.clone(), DexValue::Long(0)])),
        ) else {
            panic!("dequeueInputBuffer should return slot");
        };
        assert!(in_idx >= 0);
        let Some(DexExecutionResult::Value(in_bb)) = program.invoke_method(
            &get_in,
            Some(&test_invocation(vec![codec.clone(), DexValue::Int(in_idx)])),
        ) else {
            panic!("getInputBuffer should return ByteBuffer");
        };
        let in_key = crate::framework::helpers::map_identity_key(&in_bb);
        {
            let nio = program.runtime.framework.nio.borrow();
            let buf = nio.buffers.get(&in_key).unwrap();
            buf.storage.borrow_mut()[..chunk.len()].copy_from_slice(chunk);
        }
        let pts_us = ((written_samples as i64) * 1_000_000) / 32_000;
        program.invoke_method(
            &queue_in,
            Some(&test_invocation(vec![
                codec.clone(),
                DexValue::Int(in_idx),
                DexValue::Int(0),
                DexValue::Int(chunk.len() as i32),
                DexValue::Long(pts_us),
                DexValue::Int(0),
            ])),
        );
        written_samples += chunk.len() / 2;

        while let Some(DexExecutionResult::Int(out_idx)) = program.invoke_method(
            &dequeue_out,
            Some(&test_invocation(vec![
                codec.clone(),
                info.clone(),
                DexValue::Long(0),
            ])),
        ) {
            if out_idx < 0 {
                break;
            }
            let Some(DexExecutionResult::Value(out_bb)) = program.invoke_method(
                &get_out,
                Some(&test_invocation(vec![
                    codec.clone(),
                    DexValue::Int(out_idx),
                ])),
            ) else {
                panic!("getOutputBuffer should return ByteBuffer");
            };
            program.invoke_method(
                &mux_write,
                Some(&test_invocation(vec![
                    muxer.clone(),
                    DexValue::Int(0),
                    out_bb,
                    info.clone(),
                ])),
            );
            program.invoke_method(
                &rel_out,
                Some(&test_invocation(vec![
                    codec.clone(),
                    DexValue::Int(out_idx),
                    DexValue::Int(0),
                ])),
            );
        }
    }

    let Some(DexExecutionResult::Int(eos_in_idx)) = program.invoke_method(
        &dequeue_in,
        Some(&test_invocation(vec![codec.clone(), DexValue::Long(0)])),
    ) else {
        panic!("dequeueInputBuffer for EOS should return slot");
    };
    program.invoke_method(
        &queue_in,
        Some(&test_invocation(vec![
            codec.clone(),
            DexValue::Int(eos_in_idx),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Long(250_000),
            DexValue::Int(4),
        ])),
    );
    let mut saw_eos = false;
    while let Some(DexExecutionResult::Int(out_idx)) = program.invoke_method(
        &dequeue_out,
        Some(&test_invocation(vec![
            codec.clone(),
            info.clone(),
            DexValue::Long(0),
        ])),
    ) {
        if out_idx < 0 {
            break;
        }
        let flags_field = DexFieldId {
            class_descriptor: "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
            name: "flags".to_owned(),
            type_descriptor: "I".to_owned(),
        };
        let flags = match program.fw().read_stored_instance_field(&info, &flags_field) {
            Some(DexValue::Int(f)) => f,
            _ => 0,
        };
        let Some(DexExecutionResult::Value(out_bb)) = program.invoke_method(
            &get_out,
            Some(&test_invocation(vec![
                codec.clone(),
                DexValue::Int(out_idx),
            ])),
        ) else {
            panic!("getOutputBuffer should return ByteBuffer");
        };
        program.invoke_method(
            &mux_write,
            Some(&test_invocation(vec![
                muxer.clone(),
                DexValue::Int(0),
                out_bb,
                info.clone(),
            ])),
        );
        program.invoke_method(
            &rel_out,
            Some(&test_invocation(vec![
                codec.clone(),
                DexValue::Int(out_idx),
                DexValue::Int(0),
            ])),
        );
        if (flags & 4) != 0 {
            saw_eos = true;
            break;
        }
    }
    assert!(saw_eos, "expected BUFFER_FLAG_END_OF_STREAM output");

    program.invoke_method(&mux_stop, Some(&test_invocation(vec![muxer.clone()])));
    program.invoke_method(&mux_release, Some(&test_invocation(vec![muxer])));
    program.invoke_method(&stop_codec, Some(&test_invocation(vec![codec.clone()])));
    program.invoke_method(&release_codec, Some(&test_invocation(vec![codec])));

    let m4a_bytes = std::fs::read(files_dir.join("recorded.m4a"))
        .expect("recorded.m4a should exist in sandboxed app files dir");
    assert!(m4a_bytes.len() > 256);
    let decoded = crate::audio::decode_audio_slice(
        crate::audio::SharedByteSlice::from_vec(m4a_bytes),
        Some("m4a"),
    )
    .expect("symphonia should decode MediaCodec+MediaMuxer M4A");
    assert_eq!(decoded.sample_rate, 32_000);
    assert_eq!(decoded.channels, 1);
    let rms = (decoded
        .samples
        .iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        / (decoded.samples.len().max(1) as f64))
        .sqrt();
    assert!(rms > 0.2, "expected audible sine wave RMS, got {rms}");
    let _ = std::fs::remove_dir_all(&app_dir);
}

#[test]
fn aosp_media_codec_and_muxer_state_machine_validation() {
    // cite: frameworks-base MediaCodec.java#configure, start, release
    // cite: frameworks-base MediaMuxer.java#MediaMuxer, addTrack, start, stop
    // cite: frameworks-base MediaFormat.java#getInteger
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str, name: &str, ret: &str, params: Vec<&str>, args: Vec<DexValue>| {
        let shorty = std::iter::once(ret.chars().next().unwrap())
            .chain(params.iter().map(|p| p.chars().next().unwrap()))
            .collect();
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&method, Some(&test_invocation(args)))
    };

    let Some(DexExecutionResult::Value(codec)) = invoke(
        "Landroid/media/MediaCodec;",
        "createEncoderByType",
        "Landroid/media/MediaCodec;",
        vec!["Ljava/lang/String;"],
        vec![DexValue::String(std::rc::Rc::from("audio/mp4a-latm"))],
    ) else {
        panic!("MediaCodec.createEncoderByType failed");
    };
    assert!(matches!(
        invoke(
            "Landroid/media/MediaCodec;",
            "start",
            "V",
            vec![],
            vec![codec.clone()]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    let _ = invoke(
        "Landroid/media/MediaCodec;",
        "release",
        "V",
        vec![],
        vec![codec.clone()],
    );
    assert!(matches!(
        invoke(
            "Landroid/media/MediaCodec;",
            "start",
            "V",
            vec![],
            vec![codec]
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let fmt = program.allocate_object("Landroid/media/MediaFormat;".to_owned());
    let _ = invoke(
        "Landroid/media/MediaFormat;",
        "<init>",
        "V",
        vec![],
        vec![fmt.clone()],
    );
    let _ = invoke(
        "Landroid/media/MediaFormat;",
        "setString",
        "V",
        vec!["Ljava/lang/String;", "Ljava/lang/String;"],
        vec![
            fmt.clone(),
            DexValue::String(std::rc::Rc::from("mime")),
            DexValue::String(std::rc::Rc::from("audio/mp4a-latm")),
        ],
    );
    assert!(matches!(
        invoke(
            "Landroid/media/MediaFormat;",
            "getInteger",
            "I",
            vec!["Ljava/lang/String;"],
            vec![fmt, DexValue::String(std::rc::Rc::from("mime"))]
        ),
        Some(DexExecutionResult::Throw(_))
    ));

    let muxer = program.allocate_object("Landroid/media/MediaMuxer;".to_owned());
    assert!(matches!(
        invoke(
            "Landroid/media/MediaMuxer;",
            "<init>",
            "V",
            vec!["Ljava/lang/String;", "I"],
            vec![
                muxer.clone(),
                DexValue::String(std::rc::Rc::from("/tmp/bad.mp4")),
                DexValue::Int(99),
            ]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert_eq!(
        invoke(
            "Landroid/media/MediaMuxer;",
            "<init>",
            "V",
            vec!["Ljava/lang/String;", "I"],
            vec![
                muxer,
                DexValue::String(std::rc::Rc::from("/tmp/bad.webm")),
                DexValue::Int(1),
            ]
        ),
        None
    );
}

// cite: frameworks-base MediaExtractor.java#MediaExtractor, setDataSource, getTrackCount, getTrackFormat, selectTrack, readSampleData, getSampleTrackIndex, getSampleTime, getSampleFlags, advance, seekTo, release
// cite: frameworks-base MediaCodec.java#createDecoderByType, configure, start, dequeueInputBuffer, getInputBuffer, queueInputBuffer, dequeueOutputBuffer, getOutputBuffer, getOutputFormat, releaseOutputBuffer, flush, stop, release
#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
#[test]
fn media_extractor_and_media_codec_aac_decode_roundtrip_on_muxed_m4a() {
    use std::io::Cursor;

    let sample_rate = 32_000u32;
    let channels = 1u16;
    let mut encoder = crate::media::AudioEncoder::new_aac(crate::media::AudioEncoderConfig {
        sample_rate,
        channels,
        bit_rate: 48_000,
    })
    .expect("AAC encoder create");

    let total_frames = (sample_rate / 2) as usize;
    let mut pcm_bytes = Vec::with_capacity(total_frames * 2);
    for i in 0..total_frames {
        let t = (i as f32) / (sample_rate as f32);
        let sample = ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5 * 32767.0) as i16;
        pcm_bytes.extend_from_slice(&sample.to_le_bytes());
    }

    let tmp_dir = std::env::temp_dir().join(format!(
        "aesopfenestra-p7-extractor-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("create test dir");
    let m4a_host_path = tmp_dir.join("clip.m4a");
    {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .read(true)
            .truncate(true)
            .open(&m4a_host_path)
            .expect("open m4a file");
        let mut muxer = crate::media::MediaMuxerWriter::create_mp4(file).expect("create mp4 muxer");
        let track = muxer
            .add_audio_track(&crate::media::MuxerTrackConfig {
                sample_rate,
                channels,
                bit_rate: 48_000,
                csd0: encoder.codec_specific_data().to_vec(),
            })
            .expect("add aac track");
        muxer.start().expect("muxer start");
        for (idx, chunk) in pcm_bytes.chunks(2048).enumerate() {
            let pts_us = ((idx as i64 * 1024) * 1_000_000) / i64::from(sample_rate);
            for pkt in encoder.push_pcm_s16(chunk, pts_us).expect("encode") {
                muxer
                    .write_sample(track, &pkt.bytes, pkt.pts_us, pkt.is_keyframe)
                    .expect("write sample");
            }
        }
        for pkt in encoder.flush().expect("flush") {
            muxer
                .write_sample(track, &pkt.bytes, pkt.pts_us, pkt.is_keyframe)
                .expect("write flushed");
        }
        muxer.stop().expect("muxer stop");
    }
    let m4a_bytes = std::fs::read(&m4a_host_path).expect("read muxed m4a");
    assert!(Cursor::new(&m4a_bytes).get_ref().len() > 256);

    let data_dir = tmp_dir.join("apps/com.example.recorder/data");
    let files_dir = data_dir.join("files");
    let shared_dir = tmp_dir.join("storage");
    std::fs::create_dir_all(&files_dir).expect("files dir");
    std::fs::create_dir_all(&shared_dir).expect("shared dir");
    std::fs::write(files_dir.join("clip.m4a"), &m4a_bytes).expect("write guest clip.m4a");
    let program =
        DexProgram::with_guest_filesystem(Vec::new(), "com.example.recorder", data_dir, shared_dir)
            .expect("program with guest filesystem");
    let guest_path = "/data/user/0/com.example.recorder/files/clip.m4a";

    let invoke = |class: &str,
                  name: &str,
                  ret: &str,
                  params: Vec<&str>,
                  args: Vec<DexValue>|
     -> Option<DexExecutionResult> {
        let m = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: String::new(),
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&m, Some(&test_invocation(args)))
    };

    let extractor = program.allocate_object("Landroid/media/MediaExtractor;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/media/MediaExtractor;",
            "<init>",
            "V",
            vec![],
            vec![extractor.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/media/MediaExtractor;",
            "setDataSource",
            "V",
            vec!["Ljava/lang/String;"],
            vec![
                extractor.clone(),
                DexValue::String(std::rc::Rc::from(guest_path)),
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/media/MediaExtractor;",
            "getTrackCount",
            "I",
            vec![],
            vec![extractor.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    let Some(DexExecutionResult::Value(track_fmt)) = invoke(
        "Landroid/media/MediaExtractor;",
        "getTrackFormat",
        "Landroid/media/MediaFormat;",
        vec!["I"],
        vec![extractor.clone(), DexValue::Int(0)],
    ) else {
        panic!("getTrackFormat(0) should return MediaFormat");
    };
    assert_eq!(
        invoke(
            "Landroid/media/MediaFormat;",
            "getString",
            "Ljava/lang/String;",
            vec!["Ljava/lang/String;"],
            vec![
                track_fmt.clone(),
                DexValue::String(std::rc::Rc::from("mime")),
            ]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("audio/mp4a-latm")
        )))
    );
    assert_eq!(
        invoke(
            "Landroid/media/MediaExtractor;",
            "selectTrack",
            "V",
            vec!["I"],
            vec![extractor.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Void)
    );

    let Some(DexExecutionResult::Value(decoder)) = invoke(
        "Landroid/media/MediaCodec;",
        "createDecoderByType",
        "Landroid/media/MediaCodec;",
        vec!["Ljava/lang/String;"],
        vec![DexValue::String(std::rc::Rc::from("audio/mp4a-latm"))],
    ) else {
        panic!("createDecoderByType should return MediaCodec");
    };
    assert_eq!(
        invoke(
            "Landroid/media/MediaCodec;",
            "configure",
            "V",
            vec![
                "Landroid/media/MediaFormat;",
                "Landroid/view/Surface;",
                "Landroid/media/MediaCrypto;",
                "I",
            ],
            vec![
                decoder.clone(),
                track_fmt,
                DexValue::Null,
                DexValue::Null,
                DexValue::Int(0),
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/media/MediaCodec;",
            "start",
            "V",
            vec![],
            vec![decoder.clone()]
        ),
        Some(DexExecutionResult::Void)
    );

    let info = program.allocate_object("Landroid/media/MediaCodec$BufferInfo;".to_owned());
    let size_field = DexFieldId {
        class_descriptor: "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
        name: "size".to_owned(),
        type_descriptor: "I".to_owned(),
    };
    let flags_field = DexFieldId {
        class_descriptor: "Landroid/media/MediaCodec$BufferInfo;".to_owned(),
        name: "flags".to_owned(),
        type_descriptor: "I".to_owned(),
    };

    let mut total_pcm_bytes = 0usize;
    let mut saw_format_changed = false;
    let mut saw_eos = false;
    let mut input_done = false;
    for _ in 0..200 {
        if !input_done {
            if let Some(DexExecutionResult::Int(in_idx)) = invoke(
                "Landroid/media/MediaCodec;",
                "dequeueInputBuffer",
                "I",
                vec!["J"],
                vec![decoder.clone(), DexValue::Long(0)],
            ) {
                if in_idx >= 0 {
                    let Some(DexExecutionResult::Value(in_buf)) = invoke(
                        "Landroid/media/MediaCodec;",
                        "getInputBuffer",
                        "Ljava/nio/ByteBuffer;",
                        vec!["I"],
                        vec![decoder.clone(), DexValue::Int(in_idx)],
                    ) else {
                        panic!("getInputBuffer should return ByteBuffer");
                    };
                    let Some(DexExecutionResult::Int(sample_size)) = invoke(
                        "Landroid/media/MediaExtractor;",
                        "readSampleData",
                        "I",
                        vec!["Ljava/nio/ByteBuffer;", "I"],
                        vec![extractor.clone(), in_buf, DexValue::Int(0)],
                    ) else {
                        panic!("readSampleData failed");
                    };
                    if sample_size < 0 {
                        input_done = true;
                        invoke(
                            "Landroid/media/MediaCodec;",
                            "queueInputBuffer",
                            "V",
                            vec!["I", "I", "I", "J", "I"],
                            vec![
                                decoder.clone(),
                                DexValue::Int(in_idx),
                                DexValue::Int(0),
                                DexValue::Int(0),
                                DexValue::Long(0),
                                DexValue::Int(4),
                            ],
                        );
                    } else {
                        let pts = match invoke(
                            "Landroid/media/MediaExtractor;",
                            "getSampleTime",
                            "J",
                            vec![],
                            vec![extractor.clone()],
                        ) {
                            Some(DexExecutionResult::Value(DexValue::Long(t))) => t,
                            _ => 0,
                        };
                        invoke(
                            "Landroid/media/MediaCodec;",
                            "queueInputBuffer",
                            "V",
                            vec!["I", "I", "I", "J", "I"],
                            vec![
                                decoder.clone(),
                                DexValue::Int(in_idx),
                                DexValue::Int(0),
                                DexValue::Int(sample_size),
                                DexValue::Long(pts),
                                DexValue::Int(0),
                            ],
                        );
                        invoke(
                            "Landroid/media/MediaExtractor;",
                            "advance",
                            "Z",
                            vec![],
                            vec![extractor.clone()],
                        );
                    }
                }
            }
        }
        loop {
            match invoke(
                "Landroid/media/MediaCodec;",
                "dequeueOutputBuffer",
                "I",
                vec!["Landroid/media/MediaCodec$BufferInfo;", "J"],
                vec![decoder.clone(), info.clone(), DexValue::Long(0)],
            ) {
                Some(DexExecutionResult::Int(-2)) => {
                    saw_format_changed = true;
                }
                Some(DexExecutionResult::Int(out_idx)) if out_idx >= 0 => {
                    if let Some(DexValue::Int(sz)) =
                        program.read_stored_instance_field(&info, &size_field)
                    {
                        total_pcm_bytes += sz.max(0) as usize;
                    }
                    if let Some(DexValue::Int(fl)) =
                        program.read_stored_instance_field(&info, &flags_field)
                    {
                        if (fl & 4) != 0 {
                            saw_eos = true;
                        }
                    }
                    invoke(
                        "Landroid/media/MediaCodec;",
                        "releaseOutputBuffer",
                        "V",
                        vec!["I", "Z"],
                        vec![decoder.clone(), DexValue::Int(out_idx), DexValue::Int(0)],
                    );
                }
                _ => break,
            }
        }
        if saw_eos {
            break;
        }
    }
    assert!(
        saw_format_changed,
        "decoder should emit INFO_OUTPUT_FORMAT_CHANGED"
    );
    assert!(saw_eos, "decoder should emit BUFFER_FLAG_END_OF_STREAM");
    assert!(
        total_pcm_bytes >= total_frames * 2 * 3 / 4,
        "expected decoded PCM bytes >= {}, got {}",
        total_frames * 2 * 3 / 4,
        total_pcm_bytes
    );

    assert_eq!(
        invoke(
            "Landroid/media/MediaExtractor;",
            "seekTo",
            "V",
            vec!["J", "I"],
            vec![extractor.clone(), DexValue::Long(100_000), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/media/MediaCodec;",
            "flush",
            "V",
            vec![],
            vec![decoder.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    invoke(
        "Landroid/media/MediaCodec;",
        "stop",
        "V",
        vec![],
        vec![decoder.clone()],
    );
    invoke(
        "Landroid/media/MediaCodec;",
        "release",
        "V",
        vec![],
        vec![decoder],
    );
    invoke(
        "Landroid/media/MediaExtractor;",
        "release",
        "V",
        vec![],
        vec![extractor],
    );
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

// cite: frameworks-base MediaSession.java#MediaSession, getSessionToken, setPlaybackState, setActive, isActive, release
// cite: frameworks-base MediaController.java#MediaController, getPlaybackState, getTransportControls, getTag
// cite: frameworks-base PlaybackState.java#Builder, setState, setActions, build, getState, getPosition, getActions
// cite: frameworks-base RemoteCallbackList.java#RemoteCallbackList, register, unregister, beginBroadcast, getBroadcastItem, finishBroadcast, kill
// cite: libcore File.java#toString
#[test]
fn media_session_playback_state_remote_callback_list_and_file_to_string_contract() {
    let program = DexProgram::new(Vec::new());
    let invoke = |class: &str,
                  name: &str,
                  ret: &str,
                  params: Vec<&str>,
                  args: Vec<DexValue>|
     -> Option<DexExecutionResult> {
        let m = DexMethodId {
            class_descriptor: class.to_owned(),
            name: name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: String::new(),
                return_type: ret.to_owned(),
                parameters: params.into_iter().map(str::to_owned).collect(),
            },
        };
        program.invoke_method(&m, Some(&test_invocation(args)))
    };

    let ctx = program.allocate_object("Landroid/content/Context;".to_owned());
    let session = program.allocate_object("Landroid/media/session/MediaSession;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/media/session/MediaSession;",
            "<init>",
            "V",
            vec!["Landroid/content/Context;", "Ljava/lang/String;"],
            vec![
                session.clone(),
                ctx.clone(),
                DexValue::String(std::rc::Rc::from("TestSession")),
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    let Some(DexExecutionResult::Value(token)) = invoke(
        "Landroid/media/session/MediaSession;",
        "getSessionToken",
        "Landroid/media/session/MediaSession$Token;",
        vec![],
        vec![session.clone()],
    ) else {
        panic!("getSessionToken should return Token");
    };
    let controller = program.allocate_object("Landroid/media/session/MediaController;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/media/session/MediaController;",
            "<init>",
            "V",
            vec![
                "Landroid/content/Context;",
                "Landroid/media/session/MediaSession$Token;",
            ],
            vec![controller.clone(), ctx, token]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/media/session/MediaController;",
            "getTag",
            "Ljava/lang/String;",
            vec![],
            vec![controller.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("TestSession")
        )))
    );

    let builder =
        program.allocate_object("Landroid/media/session/PlaybackState$Builder;".to_owned());
    invoke(
        "Landroid/media/session/PlaybackState$Builder;",
        "<init>",
        "V",
        vec![],
        vec![builder.clone()],
    );
    invoke(
        "Landroid/media/session/PlaybackState$Builder;",
        "setState",
        "Landroid/media/session/PlaybackState$Builder;",
        vec!["I", "J", "F"],
        vec![
            builder.clone(),
            DexValue::Int(3),
            DexValue::Long(1234),
            DexValue::Float(1.0),
        ],
    );
    invoke(
        "Landroid/media/session/PlaybackState$Builder;",
        "setActions",
        "Landroid/media/session/PlaybackState$Builder;",
        vec!["J"],
        vec![builder.clone(), DexValue::Long(0x0206)],
    );
    let Some(DexExecutionResult::Value(state)) = invoke(
        "Landroid/media/session/PlaybackState$Builder;",
        "build",
        "Landroid/media/session/PlaybackState;",
        vec![],
        vec![builder],
    ) else {
        panic!("PlaybackState$Builder.build should return PlaybackState");
    };
    invoke(
        "Landroid/media/session/MediaSession;",
        "setPlaybackState",
        "V",
        vec!["Landroid/media/session/PlaybackState;"],
        vec![session.clone(), state],
    );
    let Some(DexExecutionResult::Value(read_state)) = invoke(
        "Landroid/media/session/MediaController;",
        "getPlaybackState",
        "Landroid/media/session/PlaybackState;",
        vec![],
        vec![controller],
    ) else {
        panic!("getPlaybackState should return PlaybackState");
    };
    assert_eq!(
        invoke(
            "Landroid/media/session/PlaybackState;",
            "getState",
            "I",
            vec![],
            vec![read_state.clone()]
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        invoke(
            "Landroid/media/session/PlaybackState;",
            "getPosition",
            "J",
            vec![],
            vec![read_state.clone()]
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1234)))
    );
    assert_eq!(
        invoke(
            "Landroid/media/session/PlaybackState;",
            "getActions",
            "J",
            vec![],
            vec![read_state]
        ),
        Some(DexExecutionResult::Value(DexValue::Long(0x0206)))
    );
    invoke(
        "Landroid/media/session/MediaSession;",
        "setActive",
        "V",
        vec!["Z"],
        vec![session.clone(), DexValue::Int(1)],
    );
    assert_eq!(
        invoke(
            "Landroid/media/session/MediaSession;",
            "isActive",
            "Z",
            vec![],
            vec![session.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    invoke(
        "Landroid/media/session/MediaSession;",
        "release",
        "V",
        vec![],
        vec![session],
    );

    let rcl = program.allocate_object("Landroid/os/RemoteCallbackList;".to_owned());
    let cb = program.allocate_object("Landroid/os/IInterface;".to_owned());
    invoke(
        "Landroid/os/RemoteCallbackList;",
        "<init>",
        "V",
        vec![],
        vec![rcl.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/os/RemoteCallbackList;",
            "register",
            "Z",
            vec!["Landroid/os/IInterface;"],
            vec![rcl.clone(), cb.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/os/RemoteCallbackList;",
            "beginBroadcast",
            "I",
            vec![],
            vec![rcl.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/os/RemoteCallbackList;",
            "getBroadcastItem",
            "Landroid/os/IInterface;",
            vec!["I"],
            vec![rcl.clone(), DexValue::Int(0)]
        ),
        Some(DexExecutionResult::Value(cb.clone()))
    );
    assert!(matches!(
        invoke(
            "Landroid/os/RemoteCallbackList;",
            "beginBroadcast",
            "I",
            vec![],
            vec![rcl.clone()]
        ),
        Some(DexExecutionResult::Throw(_))
    ));
    assert_eq!(
        invoke(
            "Landroid/os/RemoteCallbackList;",
            "finishBroadcast",
            "V",
            vec![],
            vec![rcl.clone()]
        ),
        Some(DexExecutionResult::Void)
    );
    invoke(
        "Landroid/os/RemoteCallbackList;",
        "kill",
        "V",
        vec![],
        vec![rcl.clone()],
    );
    assert_eq!(
        invoke(
            "Landroid/os/RemoteCallbackList;",
            "register",
            "Z",
            vec!["Landroid/os/IInterface;"],
            vec![rcl, cb]
        ),
        Some(DexExecutionResult::Int(0))
    );

    let file = program.allocate_object("Ljava/io/File;".to_owned());
    invoke(
        "Ljava/io/File;",
        "<init>",
        "V",
        vec!["Ljava/lang/String;"],
        vec![
            file.clone(),
            DexValue::String(std::rc::Rc::from("/data/user/0/app/clip.m4a")),
        ],
    );
    assert_eq!(
        invoke(
            "Ljava/io/File;",
            "toString",
            "Ljava/lang/String;",
            vec![],
            vec![file]
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("/data/user/0/app/clip.m4a")
        )))
    );
}

// cite: frameworks-base Context.java#getSystemService, LOCATION_SERVICE
// cite: frameworks-base SystemServiceRegistry.java#LOCATION_SERVICE, LocationManager
#[test]
fn frameworks_system_service_registry_returns_location_manager() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/content/Context;".to_owned(),
        name: "getSystemService".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::Reference(std::rc::Rc::from("context")),
        DexValue::String(std::rc::Rc::from("location")),
    ]);

    assert_eq!(
        program.invoke_method(&method, Some(&invocation)),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/location/LocationManager;:location")
        )))
    );
}

// cite: frameworks-base AudioManager.java#registerAudioDeviceCallback, broadcastDeviceListChange_sync, NativeEventHandlerDelegate
// cite: frameworks-base AudioDeviceInfo.java#getType, TYPE_BUILTIN_SPEAKER, TYPE_BUILTIN_MIC
#[test]
fn aosp_audio_manager_posts_the_current_devices_to_a_new_device_callback_once() {
    const LISTENER: &str = "Ltest/DeviceListener;";
    const DEVICES: &str = "[Landroid/media/AudioDeviceInfo;";
    let class = TestClass {
        descriptor: LISTENER,
        superclass: "Landroid/media/AudioDeviceCallback;",
        static_fields: &[("count", "I"), ("last", DEVICES)],
        methods: vec![TestMethod {
            name: "onAudioDevicesAdded",
            return_type: "V",
            parameters: &[DEVICES],
            constructor: false,
            registers: 3,
            code: vec![
                Op::SputObject(2, "last"),
                Op::Sget(0, "count"),
                Op::AddLit8(0, 0, 1),
                Op::Sput(0, "count"),
                Op::ReturnVoid,
            ],
        }],
    };
    let dex = crate::dex::parse_dex_file("devices.dex", build_dex(&class)).expect("dex");
    let program = DexProgram::new(vec![dex]);
    let recorded = |name: &str, type_descriptor: &str| {
        program.read_static_field(&DexFieldId {
            class_descriptor: LISTENER.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        })
    };
    let manager = DexValue::Reference(std::rc::Rc::from("Landroid/media/AudioManager;:audio"));
    let listener = program.allocate_object(LISTENER.to_owned());
    for _ in 0..2 {
        call_library(
            &program,
            "Landroid/media/AudioManager;",
            "registerAudioDeviceCallback(Landroid/media/AudioDeviceCallback;Landroid/os/Handler;)V",
            vec![manager.clone(), listener.clone(), DexValue::Null],
        );
    }
    assert!(matches!(
        recorded("count", "I"),
        None | Some(DexValue::Int(0))
    ));

    program
        .fw()
        .dispatch_pending_main_loop(100, 100, 0)
        .expect("main loop");
    assert_eq!(recorded("count", "I"), Some(DexValue::Int(1)));
    let types: Vec<_> = recorded("last", DEVICES)
        .and_then(|devices| program.fw().array_to_vec(&devices))
        .expect("devices")
        .into_iter()
        .map(|device| {
            call_library(
                &program,
                "Landroid/media/AudioDeviceInfo;",
                "getType()I",
                vec![device],
            )
        })
        .collect();
    assert_eq!(
        types,
        [2, 15].map(|kind| Some(DexExecutionResult::Int(kind)))
    );
}

fn intent_with(program: &DexProgram, setters: &[(&str, &[DexValue])]) -> DexValue {
    let intent = construct(program, "Landroid/content/Intent;", &[], &[]);
    for (signature, arguments) in setters {
        returned(on(program, &intent, signature, arguments));
    }
    intent
}

fn intent_text(program: &DexProgram, intent: &DexValue, signature: &str) -> String {
    text(program, &returned(on(program, intent, signature, &[])))
}

const PUT_INTS: &str = "putExtra(Ljava/lang/String;[I)Landroid/content/Intent;";
const PUT_BUNDLE: &str = "putExtra(Ljava/lang/String;Landroid/os/Bundle;)Landroid/content/Intent;";
const GET_INTS: &str = "getIntArrayExtra(Ljava/lang/String;)[I";
const GET_BUNDLE: &str = "getBundleExtra(Ljava/lang/String;)Landroid/os/Bundle;";
const GET_PARCELABLE: &str = "getParcelableExtra(Ljava/lang/String;)Landroid/os/Parcelable;";
const GET_EXTRAS: &str = "getExtras()Landroid/os/Bundle;";

// cite: frameworks-base Intent.java#getIntArrayExtra, getBundleExtra, getStringArrayExtra, getParcelableExtra, removeExtra, Intent
// cite: frameworks-base BaseBundle.java#getIntArray
#[test]
fn intent_extras_are_typed_and_a_copy_keeps_its_own() {
    let program = DexProgram::new(Vec::new());
    let ints = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(3)]);
    let bundle = construct(&program, "Landroid/os/Bundle;", &[], &[]);
    let original = intent_with(
        &program,
        &[
            (PUT_INTS, &[string_value("ints"), ints.clone()]),
            (PUT_BUNDLE, &[string_value("bundle"), bundle.clone()]),
        ],
    );
    let extra = |intent: &DexValue, signature, name| {
        returned(on(&program, intent, signature, &[string_value(name)]))
    };
    assert_eq!(extra(&original, GET_INTS, "ints"), ints);
    assert_eq!(extra(&original, GET_BUNDLE, "bundle"), bundle);
    assert_eq!(extra(&original, GET_PARCELABLE, "bundle"), bundle);
    assert_eq!(extra(&original, GET_BUNDLE, "ints"), DexValue::Null);
    assert_eq!(
        extra(
            &original,
            "getStringArrayExtra(Ljava/lang/String;)[Ljava/lang/String;",
            "ints"
        ),
        DexValue::Null
    );

    let copy = construct(
        &program,
        "Landroid/content/Intent;",
        &["Landroid/content/Intent;"],
        std::slice::from_ref(&original),
    );
    for name in ["ints", "bundle"] {
        on(
            &program,
            &copy,
            "removeExtra(Ljava/lang/String;)V",
            &[string_value(name)],
        );
    }
    assert_eq!(
        returned(on(&program, &copy, GET_EXTRAS, &[])),
        DexValue::Null
    );
    assert_eq!(extra(&original, GET_INTS, "ints"), ints);
}

// cite: frameworks-base Intent.java#writeToParcel, readFromParcel, CREATOR, setClassName
// cite: frameworks-base Uri.java#writeToParcel, createFromParcel
#[test]
fn intent_goes_through_a_parcel_and_comes_back_through_its_creator() {
    let program = DexProgram::new(Vec::new());
    let uri = returned(call_builtin(
        &program,
        "Landroid/net/Uri;",
        "parse(Ljava/lang/String;)Landroid/net/Uri;",
        vec![string_value("https://example.org/a")],
    ));
    let ints = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(3)]);
    let sent = intent_with(
        &program,
        &[
            (
                "setAction(Ljava/lang/String;)Landroid/content/Intent;",
                &[string_value("open")],
            ),
            (
                "setDataAndType(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
                &[uri, string_value("text/html")],
            ),
            (
                "setClassName(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                &[
                    string_value("org.example"),
                    string_value("org.example.Main"),
                ],
            ),
            (
                "setFlags(I)Landroid/content/Intent;",
                &[DexValue::Int(0x1000_0000)],
            ),
            (PUT_INTS, &[string_value("ints"), ints]),
        ],
    );
    let parcel = returned(call_builtin(
        &program,
        "Landroid/os/Parcel;",
        "obtain()Landroid/os/Parcel;",
        Vec::new(),
    ));
    on(
        &program,
        &sent,
        "writeToParcel(Landroid/os/Parcel;I)V",
        &[parcel.clone(), DexValue::Int(0)],
    );
    on(
        &program,
        &parcel,
        "setDataPosition(I)V",
        &[DexValue::Int(0)],
    );
    let creator = program
        .fw()
        .java_static_field(
            "Landroid/content/Intent;",
            "CREATOR",
            "Landroid/os/Parcelable$Creator;",
            0,
        )
        .expect("creator");
    let received = call(
        &program,
        &creator,
        "createFromParcel",
        &["Landroid/os/Parcel;"],
        "Ljava/lang/Object;",
        std::slice::from_ref(&parcel),
    );

    for (signature, expected) in [
        ("getAction()Ljava/lang/String;", "open"),
        ("getData()Landroid/net/Uri;", "https://example.org/a"),
        ("getType()Ljava/lang/String;", "text/html"),
    ] {
        assert_eq!(intent_text(&program, &received, signature), expected);
    }
    assert_eq!(
        on(&program, &received, "getFlags()I", &[]),
        Some(DexExecutionResult::Int(0x1000_0000))
    );
    let component = returned(on(
        &program,
        &received,
        "getComponent()Landroid/content/ComponentName;",
        &[],
    ));
    for (signature, expected) in [
        ("getPackageName()Ljava/lang/String;", "org.example"),
        ("getClassName()Ljava/lang/String;", "org.example.Main"),
    ] {
        assert_eq!(intent_text(&program, &component, signature), expected);
    }
    let ints = returned(on(&program, &received, GET_INTS, &[string_value("ints")]));
    assert_eq!(
        program.fw().array_to_vec(&ints),
        Some(vec![DexValue::Int(3)])
    );
    assert_eq!(
        on(&program, &parcel, "dataAvail()I", &[]),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base Intent.java#makeMainActivity, makeRestartActivityTask, resolveActivity, FLAG_ACTIVITY_NEW_TASK, FLAG_ACTIVITY_CLEAR_TASK
#[test]
fn restart_activity_task_is_the_main_intent_in_a_cleared_new_task() {
    let program = DexProgram::new(Vec::new());
    let component = construct(
        &program,
        "Landroid/content/ComponentName;",
        &[STRING, STRING],
        &[
            string_value("org.example"),
            string_value("org.example.Main"),
        ],
    );
    for (name, flags) in [
        ("makeMainActivity", 0),
        ("makeRestartActivityTask", 0x1000_8000),
    ] {
        let intent = returned(call_builtin(
            &program,
            "Landroid/content/Intent;",
            &format!("{name}(Landroid/content/ComponentName;)Landroid/content/Intent;"),
            vec![component.clone()],
        ));
        assert_eq!(
            intent_text(&program, &intent, "getAction()Ljava/lang/String;"),
            "android.intent.action.MAIN"
        );
        assert_eq!(
            on(&program, &intent, "getFlags()I", &[]),
            Some(DexExecutionResult::Int(flags))
        );
        assert_eq!(
            returned(on(
                &program,
                &intent,
                "resolveActivity(Landroid/content/pm/PackageManager;)Landroid/content/ComponentName;",
                &[DexValue::Null],
            )),
            component
        );
    }
}
