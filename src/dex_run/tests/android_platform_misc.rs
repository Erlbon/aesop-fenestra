use super::super::*;
use super::helpers::*;

#[test]
fn builtin_android_log_is_loggable_returns_false() {
    let program = DexProgram::new(Vec::new());
    let is_loggable = DexMethodId {
        class_descriptor: "Landroid/util/Log;".to_owned(),
        name: "isLoggable".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned(), "I".to_owned()],
        },
    };
    let info = DexMethodId {
        class_descriptor: "Landroid/util/Log;".to_owned(),
        name: "i".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/String;".to_owned(),
            ],
        },
    };
    let error = DexMethodId {
        class_descriptor: "Landroid/util/Log;".to_owned(),
        name: "e".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILLL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/Throwable;".to_owned(),
            ],
        },
    };
    let invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("AppCompatDelegate")),
        DexValue::String(std::rc::Rc::from("message")),
    ]);
    let error_invocation = test_invocation(vec![
        DexValue::String(std::rc::Rc::from("AppCompatDelegate")),
        DexValue::String(std::rc::Rc::from("message")),
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Ljava/lang/Throwable;"),
        }),
    ]);

    assert_eq!(
        program.invoke_method(&is_loggable, None),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&info, Some(&invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&error, Some(&error_invocation)),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_android_trace_methods_are_noops() {
    let program = DexProgram::new(Vec::new());
    let begin_section = DexMethodId {
        class_descriptor: "Landroid/os/Trace;".to_owned(),
        name: "beginSection".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let end_section = DexMethodId {
        class_descriptor: "Landroid/os/Trace;".to_owned(),
        name: "endSection".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_enabled = DexMethodId {
        class_descriptor: "Landroid/os/Trace;".to_owned(),
        name: "isEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(
            &begin_section,
            Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
                "Compose:initializeView"
            ))]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&end_section, None),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_enabled, None),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_android_strict_mode_vm_policy_is_available() {
    let program = DexProgram::new(Vec::new());
    let get_vm_policy = DexMethodId {
        class_descriptor: "Landroid/os/StrictMode;".to_owned(),
        name: "getVmPolicy".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/StrictMode$VmPolicy;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_vm_policy = DexMethodId {
        class_descriptor: "Landroid/os/StrictMode;".to_owned(),
        name: "setVmPolicy".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/os/StrictMode$VmPolicy;".to_owned()],
        },
    };
    let policy = DexValue::Reference(std::rc::Rc::from(
        "Landroid/os/StrictMode$VmPolicy;:default",
    ));

    assert_eq!(
        program.invoke_method(&get_vm_policy, None),
        Some(DexExecutionResult::Value(policy.clone()))
    );
    assert_eq!(
        program.invoke_method(&set_vm_policy, Some(&test_invocation(vec![policy]))),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_content_observer_constructor_stores_handler() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/database/ContentObserver;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/os/Handler;".to_owned()],
        },
    };
    let observer = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Ls83;"),
    });
    let handler = DexValue::Object(DexObjectRef {
        id: 13,
        class_descriptor: std::rc::Rc::from("Landroid/os/Handler;"),
    });
    let handler_field = DexFieldId {
        class_descriptor: "Landroid/database/ContentObserver;".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "mHandler".to_owned(),
    };

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![observer.clone(), handler.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&observer, &handler_field),
        Some(handler)
    );
}

#[test]
fn builtin_animation_utils_current_time_uses_bootstrap_clock() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/animation/AnimationUtils;".to_owned(),
        name: "currentAnimationTimeMillis".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "J".to_owned(),
            return_type: "J".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert_eq!(
        program.invoke_method(&method, None),
        Some(DexExecutionResult::Value(DexValue::Long(0)))
    );
}

#[test]
fn builtin_android_vibrator_service_methods_are_noops() {
    let program = DexProgram::new(Vec::new());
    let get_default_vibrator = DexMethodId {
        class_descriptor: "Landroid/os/VibratorManager;".to_owned(),
        name: "getDefaultVibrator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/os/Vibrator;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_vibrator = DexMethodId {
        class_descriptor: "Landroid/os/Vibrator;".to_owned(),
        name: "hasVibrator".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let vibrate = DexMethodId {
        class_descriptor: "Landroid/os/Vibrator;".to_owned(),
        name: "vibrate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["J".to_owned()],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/os/SystemVibratorManager;:vibrator_manager",
    ));
    let vibrator = DexValue::Reference(std::rc::Rc::from("Landroid/os/Vibrator;:default"));

    assert_eq!(
        program.invoke_method(&get_default_vibrator, Some(&test_invocation(vec![manager]))),
        Some(DexExecutionResult::Value(vibrator.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &has_vibrator,
            Some(&test_invocation(vec![vibrator.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &vibrate,
            Some(&test_invocation(vec![vibrator, DexValue::Long(20)]))
        ),
        Some(DexExecutionResult::Void)
    );
}

#[test]
fn builtin_sound_pool_builder_and_playback_follow_aosp() {
    // cite: frameworks-base SoundPool.java#Builder, load, play
    let program = DexProgram::new(Vec::new());
    let builder_constructor = DexMethodId {
        class_descriptor: "Landroid/media/SoundPool$Builder;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_max_streams = DexMethodId {
        class_descriptor: "Landroid/media/SoundPool$Builder;".to_owned(),
        name: "setMaxStreams".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Landroid/media/SoundPool$Builder;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let build = DexMethodId {
        class_descriptor: "Landroid/media/SoundPool$Builder;".to_owned(),
        name: "build".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/media/SoundPool;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let load = DexMethodId {
        class_descriptor: "Landroid/media/SoundPool;".to_owned(),
        name: "load".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Landroid/content/Context;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let play = DexMethodId {
        class_descriptor: "Landroid/media/SoundPool;".to_owned(),
        name: "play".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IIFFIIF".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "F".to_owned(),
            ],
        },
    };
    let builder = DexValue::Object(DexObjectRef {
        id: 11,
        class_descriptor: std::rc::Rc::from("Landroid/media/SoundPool$Builder;"),
    });

    assert_eq!(
        program.invoke_method(
            &builder_constructor,
            Some(&test_invocation(vec![builder.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_max_streams,
            Some(&test_invocation(vec![builder.clone(), DexValue::Int(4)]))
        ),
        Some(DexExecutionResult::Value(builder.clone()))
    );
    let Some(DexExecutionResult::Value(sound_pool)) =
        program.invoke_method(&build, Some(&test_invocation(vec![builder])))
    else {
        panic!("SoundPool.Builder.build did not return a SoundPool");
    };
    assert_eq!(
        value_class_descriptor(&sound_pool),
        Some("Landroid/media/SoundPool;")
    );
    assert_eq!(
        program.invoke_method(
            &load,
            Some(&test_invocation(vec![
                sound_pool.clone(),
                DexValue::Reference(std::rc::Rc::from("Landroid/content/Context;.bootstrap")),
                DexValue::Int(2131820544),
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &play,
            Some(&test_invocation(vec![
                sound_pool.clone(),
                DexValue::Int(1),
                DexValue::Float(1.0),
                DexValue::Float(1.0),
                DexValue::Int(1),
                DexValue::Int(0),
                DexValue::Float(1.0),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    let wav = crate::audio::tests::make_test_wav_pcm16_mono(44_100, &vec![4000i16; 441]);
    let afd = program.allocate_object("Landroid/content/res/AssetFileDescriptor;".to_owned());
    program
        .runtime
        .framework
        .resources
        .borrow_mut()
        .asset_fds
        .insert(
            map_identity_key(&afd),
            crate::framework::state::AssetFdState {
                asset_path: "click.wav".to_owned(),
                bytes: std::sync::Arc::from(wav),
                closed: false,
            },
        );
    let load_afd = DexMethodId {
        class_descriptor: "Landroid/media/SoundPool;".to_owned(),
        name: "load".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "Landroid/content/res/AssetFileDescriptor;".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    assert_eq!(
        program.invoke_method(
            &load_afd,
            Some(&test_invocation(vec![
                sound_pool.clone(),
                afd,
                DexValue::Int(1),
            ]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(
            &play,
            Some(&test_invocation(vec![
                sound_pool,
                DexValue::Int(2),
                DexValue::Float(1.0),
                DexValue::Float(1.0),
                DexValue::Int(1),
                DexValue::Int(0),
                DexValue::Float(1.0),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_accessibility_manager_reports_disabled_by_default() {
    let program = DexProgram::new(Vec::new());
    let is_enabled = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "isEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let is_touch_exploration_enabled = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "isTouchExplorationEnabled".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/accessibility/AccessibilityManager;:accessibility",
    ));

    assert_eq!(
        program.invoke_method(&is_enabled, Some(&test_invocation(vec![manager.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &is_touch_exploration_enabled,
            Some(&test_invocation(vec![manager]))
        ),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_accessibility_manager_tracks_state_listeners() {
    let program = DexProgram::new(Vec::new());
    let add_state = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "addAccessibilityStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/view/accessibility/AccessibilityManager$AccessibilityStateChangeListener;"
                    .to_owned(),
            ],
        },
    };
    let remove_state = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "removeAccessibilityStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/view/accessibility/AccessibilityManager$AccessibilityStateChangeListener;"
                    .to_owned(),
            ],
        },
    };
    let add_touch_exploration = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "addTouchExplorationStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/view/accessibility/AccessibilityManager$TouchExplorationStateChangeListener;"
                    .to_owned(),
            ],
        },
    };
    let remove_touch_exploration = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "removeTouchExplorationStateChangeListener".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/view/accessibility/AccessibilityManager$TouchExplorationStateChangeListener;"
                    .to_owned(),
            ],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/accessibility/AccessibilityManager;:accessibility",
    ));
    let state_listener = DexValue::Reference(
        std::rc::Rc::from("Landroid/view/accessibility/AccessibilityManager$AccessibilityStateChangeListener;:compose"
            .to_owned()),
    );
    let touch_exploration_listener = DexValue::Reference(
        std::rc::Rc::from("Landroid/view/accessibility/AccessibilityManager$TouchExplorationStateChangeListener;:compose"
            .to_owned()),
    );
    let state_invocation = test_invocation(vec![manager.clone(), state_listener.clone()]);
    let touch_invocation =
        test_invocation(vec![manager.clone(), touch_exploration_listener.clone()]);

    assert_eq!(
        program.invoke_method(&add_state, Some(&state_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&add_state, Some(&state_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .accessibility_state_change_listeners
            .get(&map_identity_key(&manager))
            .cloned(),
        Some(vec![state_listener])
    );
    assert_eq!(
        program.invoke_method(&add_touch_exploration, Some(&touch_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .view
            .borrow()
            .accessibility_touch_exploration_state_change_listeners
            .get(&map_identity_key(&manager))
            .cloned(),
        Some(vec![touch_exploration_listener])
    );
    assert_eq!(
        program.invoke_method(&remove_state, Some(&state_invocation)),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&remove_state, Some(&state_invocation)),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&remove_touch_exploration, Some(&touch_invocation)),
        Some(DexExecutionResult::Int(1))
    );
}

#[test]
fn builtin_sparse_array_stores_values_by_int_key() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let put = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Ljava/lang/Object;".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let value_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "valueAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let key_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "keyAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let remove_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseArray;".to_owned(),
        name: "removeAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let array = DexValue::Reference(std::rc::Rc::from("sparse-array"));
    let value = DexValue::Reference(std::rc::Rc::from("stored-value"));

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &put,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(42),
                value.clone(),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&size, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(42)])),
        ),
        Some(DexExecutionResult::Value(value.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &key_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        program.invoke_method(
            &value_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Value(value))
    );
    assert_eq!(
        program.invoke_method(
            &remove_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&size, Some(&test_invocation(vec![array]))),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base SparseArray.java#contentEquals
#[test]
fn aosp_sparse_array_content_equals_compares_keys_and_equal_values() {
    const SPARSE_ARRAY: &str = "Landroid/util/SparseArray;";
    let program = DexProgram::new(Vec::new());
    let array_of = |pairs: &[(i32, i32)]| {
        let array = construct(&program, SPARSE_ARRAY, &[], &[]);
        for (key, value) in pairs {
            let value = call_static(
                &program,
                "Ljava/lang/Integer;",
                "valueOf",
                &["I"],
                "Ljava/lang/Integer;",
                &[DexValue::Int(*value)],
            );
            call(
                &program,
                &array,
                "put",
                &["I", OBJECT],
                "V",
                &[DexValue::Int(*key), value],
            );
        }
        array
    };
    let equals = |other: DexValue| {
        call(
            &program,
            &array_of(&[(1, 10), (2, 2_000)]),
            "contentEquals",
            &[SPARSE_ARRAY],
            "Z",
            &[other],
        )
    };

    assert_eq!(equals(array_of(&[(2, 2_000), (1, 10)])), DexValue::Int(1));
    assert_eq!(equals(array_of(&[(1, 10), (2, 2_001)])), DexValue::Int(0));
    assert_eq!(equals(array_of(&[(1, 10), (3, 2_000)])), DexValue::Int(0));
    assert_eq!(equals(array_of(&[(1, 10)])), DexValue::Int(0));
    assert_eq!(equals(DexValue::Null), DexValue::Int(0));
}

#[test]
fn builtin_autofill_value_for_text_stores_trimmed_text_payload() {
    let program = DexProgram::new(Vec::new());
    let for_text = DexMethodId {
        class_descriptor: "Landroid/view/autofill/AutofillValue;".to_owned(),
        name: "forText".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/view/autofill/AutofillValue;".to_owned(),
            parameters: vec!["Ljava/lang/CharSequence;".to_owned()],
        },
    };
    let type_field = DexFieldId {
        class_descriptor: "Landroid/view/autofill/AutofillValue;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mType".to_owned(),
    };
    let value_field = DexFieldId {
        class_descriptor: "Landroid/view/autofill/AutofillValue;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "mValue".to_owned(),
    };

    let Some(DexExecutionResult::Value(text_value)) = program.invoke_method(
        &for_text,
        Some(&test_invocation(vec![DexValue::String(std::rc::Rc::from(
            " \tMeditation\n",
        ))])),
    ) else {
        panic!("AutofillValue.forText should return a value object");
    };
    assert_eq!(
        value_class_descriptor(&text_value),
        Some("Landroid/view/autofill/AutofillValue;")
    );
    assert_eq!(
        program.read_stored_instance_field(&text_value, &type_field),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&text_value, &value_field),
        Some(DexValue::String(std::rc::Rc::from("Meditation")))
    );

    let Some(DexExecutionResult::Value(null_value)) =
        program.invoke_method(&for_text, Some(&test_invocation(vec![DexValue::Null])))
    else {
        panic!("AutofillValue.forText(null) should return a value object");
    };
    assert_eq!(
        program.read_stored_instance_field(&null_value, &value_field),
        Some(DexValue::Null)
    );

    let char_sequence = DexValue::Object(DexObjectRef {
        id: 41,
        class_descriptor: std::rc::Rc::from("Landroid/text/SpannableString;"),
    });
    let Some(DexExecutionResult::Value(object_value)) = program.invoke_method(
        &for_text,
        Some(&test_invocation(vec![char_sequence.clone()])),
    ) else {
        panic!("AutofillValue.forText(object CharSequence) should return a value object");
    };
    assert_eq!(
        program.read_stored_instance_field(&object_value, &value_field),
        Some(char_sequence)
    );
}

#[test]
fn builtin_autofill_value_for_toggle_stores_boxed_boolean_payload() {
    let program = DexProgram::new(Vec::new());
    let for_toggle = DexMethodId {
        class_descriptor: "Landroid/view/autofill/AutofillValue;".to_owned(),
        name: "forToggle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LZ".to_owned(),
            return_type: "Landroid/view/autofill/AutofillValue;".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let type_field = DexFieldId {
        class_descriptor: "Landroid/view/autofill/AutofillValue;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mType".to_owned(),
    };
    let value_field = DexFieldId {
        class_descriptor: "Landroid/view/autofill/AutofillValue;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "mValue".to_owned(),
    };

    let Some(DexExecutionResult::Value(toggle_value)) =
        program.invoke_method(&for_toggle, Some(&test_invocation(vec![DexValue::Int(1)])))
    else {
        panic!("AutofillValue.forToggle should return a value object");
    };
    assert_eq!(
        program.read_stored_instance_field(&toggle_value, &type_field),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(&toggle_value, &value_field),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/Boolean;:true"
        )))
    );
}

#[test]
fn builtin_autofill_manager_notify_view_visibility_changed_accepts_view_id_and_visibility() {
    let program = DexProgram::new(Vec::new());
    let notify = DexMethodId {
        class_descriptor: "Landroid/view/autofill/AutofillManager;".to_owned(),
        name: "notifyViewVisibilityChanged".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLIZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "I".to_owned(),
                "Z".to_owned(),
            ],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/autofill/AutofillManager;:autofill",
    ));
    let view = DexValue::Object(DexObjectRef {
        id: 51,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });

    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                manager.clone(),
                view,
                DexValue::Int(7),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                manager,
                DexValue::Null,
                DexValue::Int(7),
                DexValue::Int(1),
            ])),
        ),
        None
    );
}

#[test]
fn builtin_autofill_manager_notify_value_changed_accepts_virtual_value() {
    let program = DexProgram::new(Vec::new());
    let notify = DexMethodId {
        class_descriptor: "Landroid/view/autofill/AutofillManager;".to_owned(),
        name: "notifyValueChanged".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "I".to_owned(),
                "Landroid/view/autofill/AutofillValue;".to_owned(),
            ],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/autofill/AutofillManager;:autofill",
    ));
    let view = DexValue::Object(DexObjectRef {
        id: 52,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });
    let value = DexValue::Object(DexObjectRef {
        id: 53,
        class_descriptor: std::rc::Rc::from("Landroid/view/autofill/AutofillValue;"),
    });

    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                manager.clone(),
                view.clone(),
                DexValue::Int(9),
                value,
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                manager,
                view,
                DexValue::Int(9),
                DexValue::Null,
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/view/autofill/AutofillManager;:autofill"
                )),
                DexValue::Null,
                DexValue::Int(9),
                DexValue::Null,
            ])),
        ),
        None
    );
}

#[test]
fn builtin_autofill_manager_notify_view_entered_accepts_virtual_bounds() {
    let program = DexProgram::new(Vec::new());
    let notify = DexMethodId {
        class_descriptor: "Landroid/view/autofill/AutofillManager;".to_owned(),
        name: "notifyViewEntered".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/view/View;".to_owned(),
                "I".to_owned(),
                "Landroid/graphics/Rect;".to_owned(),
            ],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/autofill/AutofillManager;:autofill",
    ));
    let view = DexValue::Object(DexObjectRef {
        id: 54,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });
    let bounds = DexValue::Object(DexObjectRef {
        id: 55,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });

    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                manager.clone(),
                view.clone(),
                DexValue::Int(12),
                bounds,
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                manager,
                view,
                DexValue::Int(12),
                DexValue::Null,
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &notify,
            Some(&test_invocation(vec![
                DexValue::Reference(std::rc::Rc::from(
                    "Landroid/view/autofill/AutofillManager;:autofill"
                )),
                DexValue::Null,
                DexValue::Int(12),
                DexValue::Null,
            ])),
        ),
        None
    );
}

#[test]
fn builtin_input_method_manager_restart_input_and_show_soft_input_accept_view() {
    let program = DexProgram::new(Vec::new());
    let restart_input = DexMethodId {
        class_descriptor: "Landroid/view/inputmethod/InputMethodManager;".to_owned(),
        name: "restartInput".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        },
    };
    let show_soft_input = DexMethodId {
        class_descriptor: "Landroid/view/inputmethod/InputMethodManager;".to_owned(),
        name: "showSoftInput".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned(), "I".to_owned()],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/content/SystemService;:input_method",
    ));
    let view = DexValue::Object(DexObjectRef {
        id: 56,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });

    assert_eq!(
        program.invoke_method(
            &restart_input,
            Some(&test_invocation(vec![manager.clone(), view]))
        ),
        Some(DexExecutionResult::Void)
    );
    let view = DexValue::Object(DexObjectRef {
        id: 57,
        class_descriptor: std::rc::Rc::from("Landroid/view/View;"),
    });
    assert_eq!(
        program.invoke_method(
            &show_soft_input,
            Some(&test_invocation(vec![
                manager.clone(),
                view,
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &restart_input,
            Some(&test_invocation(vec![manager.clone(), DexValue::Null]))
        ),
        None
    );
    assert_eq!(
        program.invoke_method(
            &show_soft_input,
            Some(&test_invocation(vec![
                manager,
                DexValue::Null,
                DexValue::Int(0)
            ]))
        ),
        None
    );
}

#[test]
fn builtin_sparse_long_array_stores_long_values_by_int_key() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let put = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIJ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "J".to_owned()],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JI".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_with_default = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JIJ".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["I".to_owned(), "J".to_owned()],
        },
    };
    let value_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "valueAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "JI".to_owned(),
            return_type: "J".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let key_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "keyAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let index_of_key = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "indexOfKey".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let remove = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "delete".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Landroid/util/SparseLongArray;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let array = DexValue::Reference(std::rc::Rc::from("sparse-long-array"));

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_with_default,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(7),
                DexValue::Long(99),
                DexValue::Long(99),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(99)))
    );
    assert_eq!(
        program.invoke_method(
            &put,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(42),
                DexValue::Long(123),
                DexValue::Long(123),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&size, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(42)])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
    assert_eq!(
        program.invoke_method(
            &key_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        program.invoke_method(
            &index_of_key,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(42)])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &index_of_key,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(7)])),
        ),
        Some(DexExecutionResult::Int(-1))
    );
    assert_eq!(
        program.invoke_method(
            &value_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(123)))
    );
    assert_eq!(
        program.invoke_method(
            &remove,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(42)])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&size, Some(&test_invocation(vec![array]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_sparse_boolean_array_stores_boolean_values_by_int_key() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let put = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "put".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIZ".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Z".to_owned()],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_with_default = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZIZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned(), "Z".to_owned()],
        },
    };
    let value_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "valueAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let key_at = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "keyAt".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "II".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let remove = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "delete".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let size = DexMethodId {
        class_descriptor: "Landroid/util/SparseBooleanArray;".to_owned(),
        name: "size".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let array = DexValue::Reference(std::rc::Rc::from("sparse-boolean-array"));

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_with_default,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(7),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &put,
            Some(&test_invocation(vec![
                array.clone(),
                DexValue::Int(42),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&size, Some(&test_invocation(vec![array.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(42)])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &key_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Int(42))
    );
    assert_eq!(
        program.invoke_method(
            &value_at,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &remove,
            Some(&test_invocation(vec![array.clone(), DexValue::Int(42)])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&size, Some(&test_invocation(vec![array]))),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base Vibrator.java#areAllPrimitivesSupported, getInfo
// cite: frameworks-base VibratorInfo.java#EMPTY_VIBRATOR_INFO, isPrimitiveSupported
#[test]
fn vibrator_are_all_primitives_supported_follows_empty_vibrator_info() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/os/Vibrator;".to_owned(),
        name: "areAllPrimitivesSupported".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["[I".to_owned()],
        },
    };
    let vibrator = DexValue::Reference(std::rc::Rc::from("Landroid/os/Vibrator;:vibrator"));
    let empty = program.allocate_filled_array("[I".to_owned(), Vec::new());
    let single = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(1)]);

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![vibrator.clone(), empty]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![vibrator, single]))),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base Bundle.java#putCharSequence, getCharSequence
#[test]
fn bundle_char_sequence_round_trips() {
    let program = DexProgram::new(Vec::new());
    let bundle = program.allocate_object("Landroid/os/Bundle;".to_owned());
    let put = DexMethodId {
        class_descriptor: "Landroid/os/Bundle;".to_owned(),
        name: "putCharSequence".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "Ljava/lang/CharSequence;".to_owned(),
            ],
        },
    };
    let get = DexMethodId {
        class_descriptor: "Landroid/os/Bundle;".to_owned(),
        name: "getCharSequence".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/CharSequence;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![
                bundle.clone(),
                DexValue::String(std::rc::Rc::from("title")),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.invoke_method(
            &put,
            Some(&test_invocation(vec![
                bundle.clone(),
                DexValue::String(std::rc::Rc::from("title")),
                DexValue::String(std::rc::Rc::from("Candle")),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get,
            Some(&test_invocation(vec![
                bundle,
                DexValue::String(std::rc::Rc::from("title")),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("Candle")
        )))
    );
}

// cite: frameworks-base AccessibilityManager.java#getEnabledAccessibilityServiceList
#[test]
fn accessibility_manager_enabled_service_list_is_empty_without_service() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/view/accessibility/AccessibilityManager;".to_owned(),
        name: "getEnabledAccessibilityServiceList".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/util/List;".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let manager = DexValue::Reference(std::rc::Rc::from(
        "Landroid/view/accessibility/AccessibilityManager;:accessibility",
    ));

    let Some(DexExecutionResult::Value(services)) = program.invoke_method(
        &method,
        Some(&test_invocation(vec![manager, DexValue::Int(-1)])),
    ) else {
        panic!("expected a list");
    };
    assert!(contents(&program, &services).is_empty());
}

// cite: frameworks-base MimeTypeMap.java#getSingleton, getMimeTypeFromExtension
#[test]
fn mime_type_map_singleton_resolves_known_and_unknown_extensions() {
    let program = DexProgram::new(Vec::new());
    let get_singleton = DexMethodId {
        class_descriptor: "Landroid/webkit/MimeTypeMap;".to_owned(),
        name: "getSingleton".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/webkit/MimeTypeMap;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_mime_type = DexMethodId {
        class_descriptor: "Landroid/webkit/MimeTypeMap;".to_owned(),
        name: "getMimeTypeFromExtension".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let Some(DexExecutionResult::Value(singleton)) =
        program.invoke_method(&get_singleton, Some(&test_invocation(Vec::new())))
    else {
        panic!("MimeTypeMap.getSingleton should return a value");
    };

    assert_eq!(
        program.invoke_method(
            &get_mime_type,
            Some(&test_invocation(vec![
                singleton.clone(),
                DexValue::String(std::rc::Rc::from("TXT")),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("text/plain")
        )))
    );
    assert_eq!(
        program.invoke_method(
            &get_mime_type,
            Some(&test_invocation(vec![
                singleton,
                DexValue::String(std::rc::Rc::from("not-a-real-extension")),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

// cite: frameworks-base MimeTypeMap.java#hasMimeType, hasExtension, getExtensionFromMimeType
#[test]
fn mime_type_map_has_mime_type_extension_and_reverse_lookup_round_trip() {
    let program = DexProgram::new(Vec::new());
    let has_mime_type = DexMethodId {
        class_descriptor: "Landroid/webkit/MimeTypeMap;".to_owned(),
        name: "hasMimeType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let has_extension = DexMethodId {
        class_descriptor: "Landroid/webkit/MimeTypeMap;".to_owned(),
        name: "hasExtension".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let get_extension = DexMethodId {
        class_descriptor: "Landroid/webkit/MimeTypeMap;".to_owned(),
        name: "getExtensionFromMimeType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };

    let singleton =
        DexValue::Reference(std::rc::Rc::from("Landroid/webkit/MimeTypeMap;.singleton"));

    assert_eq!(
        program.invoke_method(
            &has_mime_type,
            Some(&test_invocation(vec![
                singleton.clone(),
                DexValue::String(std::rc::Rc::from("image/png")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &has_mime_type,
            Some(&test_invocation(vec![
                singleton.clone(),
                DexValue::String(std::rc::Rc::from("application/not-a-real-type")),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &has_extension,
            Some(&test_invocation(vec![
                singleton.clone(),
                DexValue::String(std::rc::Rc::from("png")),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_extension,
            Some(&test_invocation(vec![
                singleton,
                DexValue::String(std::rc::Rc::from("image/png")),
            ]))
        ),
        Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from("png")
        )))
    );
}

fn lru_value(text: &str) -> DexValue {
    DexValue::String(std::rc::Rc::from(text))
}

fn lru_call(
    program: &DexProgram,
    owner: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    let method = test_method(owner, name, return_type, parameters);
    program.invoke_method(&method, Some(&test_invocation(arguments)))
}

fn lru_new(program: &DexProgram, class: &str, max_size: i32) -> DexValue {
    let cache = program.allocate_object_descriptor(class);
    assert_eq!(
        lru_call(
            program,
            "Landroid/util/LruCache;",
            "<init>",
            "V",
            &["I"],
            vec![cache.clone(), DexValue::Int(max_size)]
        ),
        Some(DexExecutionResult::Void)
    );
    cache
}

fn lru_op(
    program: &DexProgram,
    cache: &DexValue,
    name: &str,
    arguments: &[&str],
) -> Option<DexExecutionResult> {
    let parameters = vec!["Ljava/lang/Object;"; arguments.len()];
    let mut all = vec![cache.clone()];
    all.extend(arguments.iter().map(|text| lru_value(text)));
    lru_call(
        program,
        "Landroid/util/LruCache;",
        name,
        "Ljava/lang/Object;",
        &parameters,
        all,
    )
}

fn lru_int(program: &DexProgram, cache: &DexValue, name: &str) -> Option<DexExecutionResult> {
    lru_call(
        program,
        "Landroid/util/LruCache;",
        name,
        "I",
        &[],
        vec![cache.clone()],
    )
}

fn lru_is_null(result: Option<DexExecutionResult>) -> bool {
    matches!(
        result,
        Some(DexExecutionResult::Value(DexValue::Null | DexValue::Int(0)))
    )
}

// cite: frameworks-base LruCache.java#get, put, trimToSize, eldest
// cite: libcore LinkedHashMap.java#afterNodeAccess
#[test]
fn builtin_lru_cache_evicts_the_least_recently_accessed_entry() {
    let program = DexProgram::new(Vec::new());
    let cache = lru_new(&program, "Landroid/util/LruCache;", 2);

    assert!(lru_is_null(lru_op(&program, &cache, "put", &["a", "1"])));
    assert!(lru_is_null(lru_op(&program, &cache, "put", &["b", "2"])));
    assert_eq!(
        lru_op(&program, &cache, "get", &["a"]),
        Some(DexExecutionResult::Value(lru_value("1")))
    );
    assert!(lru_is_null(lru_op(&program, &cache, "put", &["c", "3"])));

    assert!(lru_is_null(lru_op(&program, &cache, "get", &["b"])));
    assert_eq!(
        lru_op(&program, &cache, "get", &["c"]),
        Some(DexExecutionResult::Value(lru_value("3")))
    );
    assert_eq!(
        lru_int(&program, &cache, "size"),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        lru_int(&program, &cache, "evictionCount"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        lru_int(&program, &cache, "hitCount"),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        lru_int(&program, &cache, "missCount"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        lru_int(&program, &cache, "putCount"),
        Some(DexExecutionResult::Int(3))
    );
}

// cite: frameworks-base LruCache.java#put, remove
#[test]
fn builtin_lru_cache_put_returns_the_previous_value_and_remove_frees_its_size() {
    let program = DexProgram::new(Vec::new());
    let cache = lru_new(&program, "Landroid/util/LruCache;", 4);

    assert!(lru_is_null(lru_op(&program, &cache, "put", &["a", "1"])));
    assert_eq!(
        lru_op(&program, &cache, "put", &["a", "2"]),
        Some(DexExecutionResult::Value(lru_value("1")))
    );
    assert_eq!(
        lru_int(&program, &cache, "size"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        lru_op(&program, &cache, "remove", &["a"]),
        Some(DexExecutionResult::Value(lru_value("2")))
    );
    assert_eq!(
        lru_int(&program, &cache, "size"),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base LruCache.java#LruCache, put, get
#[test]
fn builtin_lru_cache_rejects_a_non_positive_size_and_null_arguments() {
    let program = DexProgram::new(Vec::new());
    let rejected = program.allocate_object_descriptor("Landroid/util/LruCache;");
    let init = lru_call(
        &program,
        "Landroid/util/LruCache;",
        "<init>",
        "V",
        &["I"],
        vec![rejected, DexValue::Int(0)],
    );
    let Some(DexExecutionResult::Throw(DexValue::Object(exception))) = init else {
        panic!("maxSize 0 should throw, got {init:?}");
    };
    assert_eq!(
        exception.class_descriptor.to_string(),
        "Ljava/lang/IllegalArgumentException;"
    );

    let cache = lru_new(&program, "Landroid/util/LruCache;", 2);
    let put = lru_call(
        &program,
        "Landroid/util/LruCache;",
        "put",
        "Ljava/lang/Object;",
        &["Ljava/lang/Object;", "Ljava/lang/Object;"],
        vec![cache, lru_value("k"), DexValue::Null],
    );
    let Some(DexExecutionResult::Throw(DexValue::Object(exception))) = put else {
        panic!("a null value should throw, got {put:?}");
    };
    assert_eq!(
        exception.class_descriptor.to_string(),
        "Ljava/lang/NullPointerException;"
    );
}

const SIZED_CACHE: &str = "Lwinedroid/tests/SizedCache;";

fn sized_cache_program() -> DexProgram {
    use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
    const OBJECT: &str = "Ljava/lang/Object;";
    let bytes = build_dex(&TestClass {
        descriptor: SIZED_CACHE,
        superclass: "Landroid/util/LruCache;",
        static_fields: &[("evicted", "I"), ("removedKey", OBJECT)],
        methods: vec![
            TestMethod {
                name: "sizeOf",
                return_type: "I",
                parameters: &[OBJECT, OBJECT],
                constructor: false,
                registers: 4,
                code: vec![Op::Const4(0, 2), Op::Return(0)],
            },
            TestMethod {
                name: "create",
                return_type: OBJECT,
                parameters: &[OBJECT],
                constructor: false,
                registers: 3,
                code: vec![Op::ConstString(0, "made"), Op::ReturnObject(0)],
            },
            TestMethod {
                name: "entryRemoved",
                return_type: "V",
                parameters: &["Z", OBJECT, OBJECT, OBJECT],
                constructor: false,
                registers: 6,
                code: vec![
                    Op::Sput(2, "evicted"),
                    Op::SputObject(3, "removedKey"),
                    Op::ReturnVoid,
                ],
            },
        ],
    });
    DexProgram::new(vec![
        crate::dex::parse_dex_file("sized.dex", bytes).expect("dex")
    ])
}

// cite: frameworks-base LruCache.java#put, trimToSize, safeSizeOf, entryRemoved, sizeOf
#[test]
fn builtin_lru_cache_uses_the_overriding_size_of_and_reports_evictions_to_entry_removed() {
    let program = sized_cache_program();
    let cache = lru_new(&program, SIZED_CACHE, 5);

    lru_op(&program, &cache, "put", &["a", "1"]);
    lru_op(&program, &cache, "put", &["b", "2"]);
    lru_op(&program, &cache, "put", &["c", "3"]);

    assert_eq!(
        lru_int(&program, &cache, "size"),
        Some(DexExecutionResult::Int(4))
    );
    let read = |name: &str, ty: &str| {
        program.fw().read_static_field(&DexFieldId {
            class_descriptor: SIZED_CACHE.to_owned(),
            type_descriptor: ty.to_owned(),
            name: name.to_owned(),
        })
    };
    assert_eq!(read("evicted", "I"), Some(DexValue::Int(1)));
    assert_eq!(
        read("removedKey", "Ljava/lang/Object;"),
        Some(lru_value("a"))
    );
}

// cite: frameworks-base LruCache.java#get, create
#[test]
fn builtin_lru_cache_get_stores_the_value_returned_by_an_overriding_create() {
    let program = sized_cache_program();
    let cache = lru_new(&program, SIZED_CACHE, 5);

    assert_eq!(
        lru_op(&program, &cache, "get", &["k"]),
        Some(DexExecutionResult::Value(lru_value("made")))
    );
    assert_eq!(
        lru_int(&program, &cache, "createCount"),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        lru_int(&program, &cache, "size"),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        lru_op(&program, &cache, "get", &["k"]),
        Some(DexExecutionResult::Value(lru_value("made")))
    );
    assert_eq!(
        lru_int(&program, &cache, "hitCount"),
        Some(DexExecutionResult::Int(1))
    );
}
