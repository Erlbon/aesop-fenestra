use super::super::*;
use super::helpers::*;

fn graphics_method(
    class_descriptor: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
) -> DexMethodId {
    DexMethodId {
        class_descriptor: class_descriptor.to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: String::new(),
            return_type: return_type.to_owned(),
            parameters: parameters
                .iter()
                .map(|parameter| (*parameter).to_owned())
                .collect(),
        },
    }
}

#[test]
fn builtin_android_color_argb_packs_channels() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Color;".to_owned(),
        name: "argb".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IIIII".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                DexValue::Int(230),
                DexValue::Int(255),
                DexValue::Int(255),
                DexValue::Int(255),
            ])),
        ),
        Some(DexExecutionResult::Int(0xe6ff_ffffu32 as i32))
    );
}

#[test]
fn builtin_android_color_space_get_returns_named_color_space() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/ColorSpace;".to_owned(),
        name: "get".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LL".to_owned(),
            return_type: "Landroid/graphics/ColorSpace;".to_owned(),
            parameters: vec!["Landroid/graphics/ColorSpace$Named;".to_owned()],
        },
    };
    let named = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/ColorSpace$Named;.SRGB",
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![named]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from(
                "Landroid/graphics/ColorSpace;:reference:Landroid/graphics/ColorSpace$Named;.SRGB"
                    .to_owned()
            )
        )))
    );
}

#[test]
fn builtin_paint_style_values_returns_android_enum_order() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint$Style;".to_owned(),
        name: "values".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "[Landroid/graphics/Paint$Style;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ordinal = DexMethodId {
        class_descriptor: "Ljava/lang/Enum;".to_owned(),
        name: "ordinal".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(array)) = program.invoke_method(&method, None) else {
        panic!("Paint.Style.values should return an array");
    };
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&map_identity_key(&array)),
        Some(vec![
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Style;.FILL")),
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Style;.STROKE")),
            DexValue::Reference(std::rc::Rc::from(
                "Landroid/graphics/Paint$Style;.FILL_AND_STROKE"
            )),
        ])
    );
    assert_eq!(
        program.invoke_method(
            &ordinal,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Landroid/graphics/Paint$Style;.FILL_AND_STROKE")
            )]))
        ),
        Some(DexExecutionResult::Int(2))
    );
}

#[test]
fn builtin_paint_cap_values_returns_android_enum_order() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint$Cap;".to_owned(),
        name: "values".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "[Landroid/graphics/Paint$Cap;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ordinal = DexMethodId {
        class_descriptor: "Ljava/lang/Enum;".to_owned(),
        name: "ordinal".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(array)) = program.invoke_method(&method, None) else {
        panic!("Paint.Cap.values should return an array");
    };
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&map_identity_key(&array)),
        Some(vec![
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Cap;.BUTT")),
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Cap;.ROUND")),
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Cap;.SQUARE")),
        ])
    );
    assert_eq!(
        program.invoke_method(
            &ordinal,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Landroid/graphics/Paint$Cap;.SQUARE")
            )]))
        ),
        Some(DexExecutionResult::Int(2))
    );
}

// cite: frameworks-base GradientDrawable.java#Orientation
#[test]
fn gradient_drawable_orientation_constants_keep_android_enum_order() {
    let program = DexProgram::new(Vec::new());
    let ordinal = test_method("Ljava/lang/Enum;", "ordinal", "I", &[]);
    let bottom_top = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/GradientDrawable$Orientation;.BOTTOM_TOP",
    ));
    assert_eq!(
        program.invoke_method(&ordinal, Some(&test_invocation(vec![bottom_top]))),
        Some(DexExecutionResult::Int(4))
    );
}

#[test]
fn builtin_paint_join_values_returns_android_enum_order() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint$Join;".to_owned(),
        name: "values".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "[Landroid/graphics/Paint$Join;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let ordinal = DexMethodId {
        class_descriptor: "Ljava/lang/Enum;".to_owned(),
        name: "ordinal".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    let Some(DexExecutionResult::Value(array)) = program.invoke_method(&method, None) else {
        panic!("Paint.Join.values should return an array");
    };
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&map_identity_key(&array)),
        Some(vec![
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Join;.MITER")),
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Join;.ROUND")),
            DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Join;.BEVEL")),
        ])
    );
    assert_eq!(
        program.invoke_method(
            &ordinal,
            Some(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from("Landroid/graphics/Paint$Join;.BEVEL")
            )]))
        ),
        Some(DexExecutionResult::Int(2))
    );
}

#[test]
fn builtin_paint_stroke_properties_default_and_track_setters() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VI".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned()],
        },
    };
    let get_stroke_width = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getStrokeWidth".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_stroke_miter = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getStrokeMiter".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "F".to_owned(),
            return_type: "F".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_stroke_cap = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getStrokeCap".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/Paint$Cap;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_stroke_join = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getStrokeJoin".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/Paint$Join;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_stroke_width = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "setStrokeWidth".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_stroke_miter = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "setStrokeMiter".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_stroke_cap = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "setStrokeCap".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Paint$Cap;".to_owned()],
        },
    };
    let set_stroke_join = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "setStrokeJoin".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Paint$Join;".to_owned()],
        },
    };
    let paint = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let default_cap = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Cap;.BUTT"));
    let round_cap = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Cap;.ROUND"));
    let default_join =
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Join;.MITER"));
    let bevel_join = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Join;.BEVEL"));

    assert_eq!(
        program.invoke_method(
            &get_stroke_width,
            Some(&test_invocation(vec![paint.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(0.0)))
    );
    assert_eq!(
        program.invoke_method(
            &get_stroke_miter,
            Some(&test_invocation(vec![paint.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(4.0)))
    );
    assert_eq!(
        program.invoke_method(&get_stroke_cap, Some(&test_invocation(vec![paint.clone()]))),
        Some(DexExecutionResult::Value(default_cap.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &get_stroke_join,
            Some(&test_invocation(vec![paint.clone()]))
        ),
        Some(DexExecutionResult::Value(default_join.clone()))
    );
    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![paint.clone(), DexValue::Int(3)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&paint, &paint_stroke_width_field()),
        Some(DexValue::Float(0.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&paint, &paint_stroke_miter_field()),
        Some(DexValue::Float(4.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&paint, &paint_stroke_cap_field()),
        Some(default_cap)
    );
    assert_eq!(
        program.read_stored_instance_field(&paint, &paint_stroke_join_field()),
        Some(default_join)
    );
    assert_eq!(
        program.invoke_method(
            &set_stroke_width,
            Some(&test_invocation(vec![paint.clone(), DexValue::Float(2.5)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_stroke_width, Some(&test_invocation(vec![paint]))),
        Some(DexExecutionResult::Value(DexValue::Float(2.5)))
    );
    let paint = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    assert_eq!(
        program.invoke_method(
            &set_stroke_miter,
            Some(&test_invocation(vec![paint.clone(), DexValue::Float(8.0)]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_stroke_miter, Some(&test_invocation(vec![paint]))),
        Some(DexExecutionResult::Value(DexValue::Float(8.0)))
    );
    let paint = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    assert_eq!(
        program.invoke_method(
            &set_stroke_cap,
            Some(&test_invocation(vec![paint.clone(), round_cap.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_stroke_cap, Some(&test_invocation(vec![paint]))),
        Some(DexExecutionResult::Value(round_cap))
    );
    let paint = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    assert_eq!(
        program.invoke_method(
            &set_stroke_join,
            Some(&test_invocation(vec![paint.clone(), bevel_join.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_stroke_join, Some(&test_invocation(vec![paint]))),
        Some(DexExecutionResult::Value(bevel_join))
    );
}

#[test]
fn builtin_paint_get_text_locale_returns_stored_or_default_locale() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getTextLocale".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/util/Locale;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let paint = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![paint.clone()]))),
        Some(DexExecutionResult::Value(
            program.fw().default_locale(0).unwrap()
        ))
    );

    let locale = locale_value(&program, "en-US");
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_text_locale_field(),
        locale.clone()
    ));

    assert_eq!(
        program.invoke_method(&method, Some(&test_invocation(vec![paint]))),
        Some(DexExecutionResult::Value(locale))
    );
}

#[test]
fn builtin_android_bitmap_create_bitmap_allocates_bitmap_metadata() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        name: "createBitmap".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LLIILZL".to_owned(),
            return_type: "Landroid/graphics/Bitmap;".to_owned(),
            parameters: vec![
                "Landroid/util/DisplayMetrics;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "Landroid/graphics/Bitmap$Config;".to_owned(),
                "Z".to_owned(),
                "Landroid/graphics/ColorSpace;".to_owned(),
            ],
        },
    };
    let prepare_to_draw = DexMethodId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        name: "prepareToDraw".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_config = DexMethodId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        name: "getConfig".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/Bitmap$Config;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_width = DexMethodId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        name: "getWidth".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_height = DexMethodId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        name: "getHeight".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let display_metrics =
        DexValue::Reference(std::rc::Rc::from("Landroid/util/DisplayMetrics;.bootstrap"));
    let config = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Bitmap$Config;.ALPHA_8",
    ));
    let color_space = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/ColorSpace;:reference:Landroid/graphics/ColorSpace$Named;.SRGB"
            .to_owned(),
    ));

    let Some(DexExecutionResult::Value(bitmap)) = program.invoke_method(
        &method,
        Some(&test_invocation(vec![
            display_metrics.clone(),
            DexValue::Int(24),
            DexValue::Int(32),
            config.clone(),
            DexValue::Int(1),
            color_space.clone(),
        ])),
    ) else {
        panic!("Bitmap.createBitmap should allocate a bitmap");
    };

    assert_eq!(
        value_class_descriptor(&bitmap),
        Some("Landroid/graphics/Bitmap;")
    );
    assert_eq!(
        program.read_stored_instance_field(&bitmap, &bitmap_int_field("width")),
        Some(DexValue::Int(24))
    );
    assert_eq!(
        program.read_stored_instance_field(&bitmap, &bitmap_int_field("height")),
        Some(DexValue::Int(32))
    );
    assert_eq!(
        program.invoke_method(&get_width, Some(&test_invocation(vec![bitmap.clone()]))),
        Some(DexExecutionResult::Int(24))
    );
    assert_eq!(
        program.invoke_method(&get_height, Some(&test_invocation(vec![bitmap.clone()]))),
        Some(DexExecutionResult::Int(32))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &bitmap,
            &bitmap_object_field("displayMetrics", "Landroid/util/DisplayMetrics;")
        ),
        Some(display_metrics)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &bitmap,
            &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;")
        ),
        Some(config.clone())
    );
    assert_eq!(
        program.read_stored_instance_field(&bitmap, &bitmap_bool_field("mutable")),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &bitmap,
            &bitmap_object_field("colorSpace", "Landroid/graphics/ColorSpace;")
        ),
        Some(color_space)
    );
    assert_eq!(
        program.invoke_method(&get_config, Some(&test_invocation(vec![bitmap.clone()]))),
        Some(DexExecutionResult::Value(config))
    );
    assert_eq!(
        program.invoke_method(
            &prepare_to_draw,
            Some(&test_invocation(vec![bitmap.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    let unknown_bitmap = DexValue::Object(DexObjectRef {
        id: 13,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    assert_eq!(
        program.invoke_method(
            &get_width,
            Some(&test_invocation(vec![unknown_bitmap.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(&get_config, Some(&test_invocation(vec![unknown_bitmap]))),
        Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Landroid/graphics/Bitmap$Config;.ARGB_8888")
        )))
    );
}

#[test]
fn builtin_canvas_bitmap_constructor_stores_bitmap_and_clip_bounds() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Bitmap;".to_owned()],
        },
    };
    let get_clip_bounds = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "getClipBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned()],
        },
    };
    let canvas = DexValue::Object(DexObjectRef {
        id: 20,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 21,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    let clip_rect = DexValue::Object(DexObjectRef {
        id: 22,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(48),
    ));
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(24),
    ));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![canvas.clone(), bitmap.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_bitmap_field()),
        Some(bitmap)
    );
    assert_eq!(
        program.invoke_method(
            &get_clip_bounds,
            Some(&test_invocation(vec![canvas, clip_rect.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&clip_rect, &rect_int_field("right")),
        Some(DexValue::Int(48))
    );
    assert_eq!(
        program.read_stored_instance_field(&clip_rect, &rect_int_field("bottom")),
        Some(DexValue::Int(24))
    );
}

#[test]
fn builtin_canvas_draw_bitmap_at_records_full_bitmap_destination() {
    let program = DexProgram::new(Vec::new());
    let draw_bitmap_at = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawBitmap".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLFFL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/graphics/Bitmap;".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let canvas = DexValue::Object(DexObjectRef {
        id: 23,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 24,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(40),
    ));
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(20),
    ));

    assert_eq!(
        program.invoke_method(
            &draw_bitmap_at,
            Some(&test_invocation(vec![
                canvas.clone(),
                bitmap.clone(),
                DexValue::Float(12.0),
                DexValue::Float(16.0),
                DexValue::Null,
            ]))
        ),
        Some(DexExecutionResult::Void)
    );

    let ops = program.runtime.framework.graphics.borrow().canvas_draw_ops
        [&map_identity_key(&canvas)]
        .clone();
    assert_eq!(ops.len(), 1);
    let CanvasDrawOp::Bitmap {
        bitmap: recorded_bitmap,
        source,
        destination,
        paint,
    } = &ops[0]
    else {
        panic!("drawBitmap(Bitmap, float, float, Paint) should record a bitmap op");
    };
    assert_eq!(recorded_bitmap, &bitmap);
    assert_eq!(source, &None);
    assert_eq!(paint, &DexValue::Null);
    assert_eq!(destination, &[12.0, 16.0, 52.0, 36.0]);
}

#[test]
fn builtin_android_graphics_insets_of_stores_edges() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Insets;".to_owned(),
        name: "of".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "LIIII".to_owned(),
            return_type: "Landroid/graphics/Insets;".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let Some(DexExecutionResult::Value(insets)) = program.invoke_method(
        &method,
        Some(&test_invocation(vec![
            DexValue::Int(1),
            DexValue::Int(2),
            DexValue::Int(3),
            DexValue::Int(4),
        ])),
    ) else {
        panic!("Insets.of should return an Insets value");
    };

    assert_eq!(
        program.read_stored_instance_field(&insets, &insets_int_field("left")),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&insets, &insets_int_field("top")),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(&insets, &insets_int_field("right")),
        Some(DexValue::Int(3))
    );
    assert_eq!(
        program.read_stored_instance_field(&insets, &insets_int_field("bottom")),
        Some(DexValue::Int(4))
    );
}

#[test]
fn builtin_canvas_no_arg_constructor_is_noop() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let translate = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "translate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let scale = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "scale".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let rotate = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "rotate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let save = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "save".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let save_layer = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "saveLayer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "IFFFFL".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let restore = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "restore".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let enable_z = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "enableZ".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let disable_z = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "disableZ".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let concat = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "concat".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Matrix;".to_owned()],
        },
    };
    let clip_rect_with_op = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "clipRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZFFFFL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Region$Op;".to_owned(),
            ],
        },
    };
    let clip_path = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "clipPath".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/graphics/Path;".to_owned(),
                "Landroid/graphics/Region$Op;".to_owned(),
            ],
        },
    };
    let is_hardware_accelerated = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "isHardwareAccelerated".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_clip_bounds = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "getClipBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned()],
        },
    };
    let draw_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFFL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let draw_line = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawLine".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFFL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let draw_circle = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawCircle".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let draw_round_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawRoundRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFFFFL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let draw_path = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawPath".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/graphics/Path;".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let draw_bitmap = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawBitmap".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/graphics/Bitmap;".to_owned(),
                "Landroid/graphics/Rect;".to_owned(),
                "Landroid/graphics/Rect;".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let draw_render_node = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawRenderNode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/RenderNode;".to_owned()],
        },
    };
    let canvas = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let clip_rect = DexValue::Object(DexObjectRef {
        id: 3,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });
    let render_node = DexValue::Object(DexObjectRef {
        id: 4,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let path = DexValue::Object(DexObjectRef {
        id: 5,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Path;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 6,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    let source_rect = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });
    let destination_rect = DexValue::Object(DexObjectRef {
        id: 8,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });
    let matrix = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Matrix;"),
    });
    let region_op =
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Region$Op;.INTERSECT"));

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![canvas.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &translate,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(4.0),
                DexValue::Float(8.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &scale,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(2.0),
                DexValue::Float(3.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_float_field("scaleX")),
        Some(DexValue::Float(2.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_float_field("scaleY")),
        Some(DexValue::Float(3.0))
    );
    assert_eq!(
        program.invoke_method(
            &scale,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(0.5),
                DexValue::Float(0.25),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_float_field("scaleX")),
        Some(DexValue::Float(1.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_float_field("scaleY")),
        Some(DexValue::Float(0.75))
    );
    assert_eq!(
        program.invoke_method(
            &rotate,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(45.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&save, Some(&test_invocation(vec![canvas.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&save, Some(&test_invocation(vec![canvas.clone()]))),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_save_count_field()),
        Some(DexValue::Int(3))
    );
    assert_eq!(
        program.invoke_method(&restore, Some(&test_invocation(vec![canvas.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_save_count_field()),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.invoke_method(
            &save_layer,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(0.0),
                DexValue::Float(1.0),
                DexValue::Float(20.0),
                DexValue::Float(30.0),
                paint.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_save_count_field()),
        Some(DexValue::Int(3))
    );
    assert_eq!(
        program.invoke_method(&enable_z, Some(&test_invocation(vec![canvas.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_bool_field("zEnabled")),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(&disable_z, Some(&test_invocation(vec![canvas.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&canvas, &canvas_bool_field("zEnabled")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &is_hardware_accelerated,
            Some(&test_invocation(vec![canvas.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    // cite: frameworks-base Canvas.java#Canvas, getWidth, getHeight, getClipBounds
    assert_eq!(
        program.invoke_method(
            &get_clip_bounds,
            Some(&test_invocation(vec![canvas.clone(), clip_rect.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&clip_rect, &rect_int_field("right")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&clip_rect, &rect_int_field("bottom")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &concat,
            Some(&test_invocation(vec![canvas.clone(), matrix.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &clip_rect_with_op,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(0.0),
                DexValue::Float(1.0),
                DexValue::Float(20.0),
                DexValue::Float(30.0),
                region_op.clone(),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &clip_path,
            Some(&test_invocation(vec![
                canvas.clone(),
                path.clone(),
                region_op.clone(),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &draw_line,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(11.0),
                DexValue::Float(12.0),
                DexValue::Float(13.0),
                DexValue::Float(14.0),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_circle,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(21.0),
                DexValue::Float(22.0),
                DexValue::Float(23.0),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_rect,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(1.0),
                DexValue::Float(2.0),
                DexValue::Float(3.0),
                DexValue::Float(4.0),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_round_rect,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(5.0),
                DexValue::Float(6.0),
                DexValue::Float(7.0),
                DexValue::Float(8.0),
                DexValue::Float(9.0),
                DexValue::Float(10.0),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_path,
            Some(&test_invocation(vec![
                canvas.clone(),
                path.clone(),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_bitmap,
            Some(&test_invocation(vec![
                canvas.clone(),
                bitmap.clone(),
                source_rect.clone(),
                destination_rect.clone(),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_render_node,
            Some(&test_invocation(vec![canvas.clone(), render_node.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .canvas_draw_ops
            .get(&map_identity_key(&canvas))
            .cloned(),
        Some(vec![
            CanvasDrawOp::Translate { dx: 4.0, dy: 8.0 },
            CanvasDrawOp::Scale { sx: 2.0, sy: 3.0 },
            CanvasDrawOp::Scale { sx: 0.5, sy: 0.25 },
            CanvasDrawOp::Rotate { degrees: 45.0 },
            CanvasDrawOp::Save,
            CanvasDrawOp::Save,
            CanvasDrawOp::Restore,
            CanvasDrawOp::SaveLayer {
                bounds: Some([0.0, 1.0, 20.0, 30.0]),
                paint: paint.clone(),
            },
            CanvasDrawOp::ConcatMatrix {
                values: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            CanvasDrawOp::ClipRect {
                left: 0.0,
                top: 1.0,
                right: 20.0,
                bottom: 30.0,
                op: region_op,
            },
            CanvasDrawOp::ClipPath {
                ops: Vec::new(),
                op: DexValue::Reference(std::rc::Rc::from(
                    "Landroid/graphics/Region$Op;.INTERSECT"
                )),
            },
            CanvasDrawOp::Line {
                x1: 11.0,
                y1: 12.0,
                x2: 13.0,
                y2: 14.0,
                paint: paint.clone(),
            },
            CanvasDrawOp::Circle {
                cx: 21.0,
                cy: 22.0,
                radius: 23.0,
                paint: paint.clone(),
            },
            CanvasDrawOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 3.0,
                bottom: 4.0,
                paint: paint.clone(),
            },
            CanvasDrawOp::RoundRect {
                left: 5.0,
                top: 6.0,
                right: 7.0,
                bottom: 8.0,
                rx: 9.0,
                ry: 10.0,
                paint: paint.clone(),
            },
            CanvasDrawOp::Path {
                ops: Vec::new(),
                paint: paint.clone(),
            },
            CanvasDrawOp::Bitmap {
                bitmap,
                source: Some([0.0; 4]),
                destination: [0.0; 4],
                paint,
            },
            CanvasDrawOp::RenderNode { render_node },
        ])
    );
}

#[test]
fn view_snapshot_replays_bitmap_backing_canvas_ops() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 300,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap_canvas = DexValue::Object(DexObjectRef {
        id: 301,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 302,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 304,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });

    {
        let mut runtime = program.runtime.heap.borrow_mut();
        for (id, descriptor) in [
            (300, "Landroid/graphics/Canvas;"),
            (301, "Landroid/graphics/Canvas;"),
            (302, "Landroid/graphics/Bitmap;"),
            (304, "Landroid/graphics/Paint;"),
        ] {
            runtime.instance_fields.register_object_id(id, descriptor);
        }
    }

    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(40),
    ));
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(20),
    ));
    assert!(program
        .fw()
        .canvas_init_with_bitmap(&test_invocation(vec![
            bitmap_canvas.clone(),
            bitmap.clone(),
        ]))
        .is_some());
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_color_field(),
        DexValue::Int(0xff11_2233u32 as i32),
    ));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.canvas_draw_ops.insert(
            map_identity_key(&bitmap_canvas),
            vec![CanvasDrawOp::Rect {
                left: 0.0,
                top: 0.0,
                right: 40.0,
                bottom: 20.0,
                paint: paint.clone(),
            }],
        );
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![CanvasDrawOp::Bitmap {
                bitmap: bitmap.clone(),
                source: None,
                destination: [10.0, 12.0, 90.0, 52.0],
                paint,
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 100,
            height: 80,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    // cite: frameworks-base BaseCanvas.java#drawBitmap
    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::Bitmap {
            left: 10.0,
            top: 12.0,
            right: 90.0,
            bottom: 52.0,
            source_left: 0.0,
            source_top: 0.0,
            source_right: 40.0,
            source_bottom: 20.0,
            bitmap_width: 40,
            bitmap_height: 20,
            color: 0xff11_2233,
            blend_mode: DexRuntimeCanvasBlendMode::SrcOver,
            color_filter: None,
            alpha_mask: false,
            encoded_image: None,
            ops: vec![DexRuntimeCanvasOp::Rect {
                left: 0.0,
                top: 0.0,
                right: 40.0,
                bottom: 20.0,
                paint: DexRuntimeCanvasPaint::fill(0xff11_2233),
            }],
        }]
    );
}

#[test]
fn view_snapshot_bitmap_op_carries_blend_mode_color_filter_and_alpha_mask() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 310,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 311,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 313,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let color_filter = DexValue::Object(DexObjectRef {
        id: 314,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/BlendModeColorFilter;"),
    });

    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(24),
    ));
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(24),
    ));
    // cite: frameworks-base Bitmap.java#ALPHA_8
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
        DexValue::Reference(std::rc::Rc::from(
            "Landroid/graphics/Bitmap$Config;.ALPHA_8"
        )),
    ));
    // cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
    assert!(program.write_stored_instance_field(
        &color_filter,
        &blend_mode_color_filter_color_field(),
        DexValue::Int(0xff40_5060u32 as i32),
    ));
    assert!(program.write_stored_instance_field(
        &color_filter,
        &blend_mode_color_filter_mode_field(),
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/BlendMode;.SRC_IN")),
    ));
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_color_field(),
        DexValue::Int(0xffff_ffffu32 as i32),
    ));
    assert!(program.write_stored_instance_field(&paint, &paint_color_filter_field(), color_filter,));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![CanvasDrawOp::Bitmap {
                bitmap,
                source: None,
                destination: [0.0, 0.0, 48.0, 48.0],
                paint,
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 100,
            height: 100,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::Bitmap {
            left: 0.0,
            top: 0.0,
            right: 48.0,
            bottom: 48.0,
            source_left: 0.0,
            source_top: 0.0,
            source_right: 24.0,
            source_bottom: 24.0,
            bitmap_width: 24,
            bitmap_height: 24,
            color: 0xffff_ffff,
            blend_mode: DexRuntimeCanvasBlendMode::SrcOver,
            color_filter: Some(DexRuntimeCanvasColorFilter {
                color: 0xff40_5060,
                blend_mode: DexRuntimeCanvasBlendMode::SrcIn,
            }),
            alpha_mask: true,
            encoded_image: None,
            ops: Vec::new(),
        }]
    );
}

#[test]
fn view_snapshot_bitmap_op_null_paint_uses_draw_bitmap_defaults() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 320,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 321,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });

    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(8),
    ));
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(8),
    ));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![CanvasDrawOp::Bitmap {
                bitmap,
                source: None,
                destination: [0.0, 0.0, 8.0, 8.0],
                paint: DexValue::Null,
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 100,
            height: 100,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    // cite: frameworks-base BaseCanvas.java#drawBitmap
    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::Bitmap {
            left: 0.0,
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            source_left: 0.0,
            source_top: 0.0,
            source_right: 8.0,
            source_bottom: 8.0,
            bitmap_width: 8,
            bitmap_height: 8,
            color: 0xff00_0000,
            blend_mode: DexRuntimeCanvasBlendMode::SrcOver,
            color_filter: None,
            alpha_mask: false,
            encoded_image: None,
            ops: Vec::new(),
        }]
    );
}

#[test]
fn view_snapshot_bitmap_op_carries_bitmapfactory_decoded_resource_bytes() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 323,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let bitmap = DexValue::Object(DexObjectRef {
        id: 324,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Bitmap;"),
    });
    let encoded = vec![0x89, b'P', b'N', b'G'];

    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("width"),
        DexValue::Int(1),
    ));
    assert!(program.write_stored_instance_field(
        &bitmap,
        &bitmap_int_field("height"),
        DexValue::Int(1),
    ));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime
            .bitmap_encoded_images
            .insert(map_identity_key(&bitmap), encoded.clone());
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![CanvasDrawOp::Bitmap {
                bitmap,
                source: None,
                destination: [4.0, 6.0, 12.0, 14.0],
                paint: DexValue::Null,
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 20,
            height: 20,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    // cite: frameworks-base BitmapFactory.java#decodeResource, decodeResourceStream
    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::Bitmap {
            left: 4.0,
            top: 6.0,
            right: 12.0,
            bottom: 14.0,
            source_left: 0.0,
            source_top: 0.0,
            source_right: 1.0,
            source_bottom: 1.0,
            bitmap_width: 1,
            bitmap_height: 1,
            color: 0xff00_0000,
            blend_mode: DexRuntimeCanvasBlendMode::SrcOver,
            color_filter: None,
            alpha_mask: false,
            encoded_image: Some(encoded),
            ops: Vec::new(),
        }]
    );
}

#[test]
fn view_snapshot_replays_line_with_paint_stroke_state() {
    let program = DexProgram::new(Vec::new());
    let canvas = DexValue::Object(DexObjectRef {
        id: 325,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 326,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });

    assert!(program.write_stored_instance_field(
        &paint,
        &paint_color_field(),
        DexValue::Int(0xff44_5566u32 as i32),
    ));
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_stroke_width_field(),
        DexValue::Float(3.5),
    ));
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_stroke_cap_field(),
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Cap;.ROUND")),
    ));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.canvas_draw_ops.insert(
            map_identity_key(&canvas),
            vec![CanvasDrawOp::Line {
                x1: 1.0,
                y1: 2.0,
                x2: 30.0,
                y2: 40.0,
                paint,
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 48,
            height: 48,
            canvas_key: map_identity_key(&canvas),
        });
    }

    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::Line {
            x1: 1.0,
            y1: 2.0,
            x2: 30.0,
            y2: 40.0,
            paint: DexRuntimeCanvasPaint {
                stroke_width: 3.5,
                stroke_cap: DexRuntimeCanvasStrokeCap::Round,
                ..DexRuntimeCanvasPaint::fill(0xff44_5566)
            },
        }]
    );
}

#[test]
fn aosp_render_node_snapshot_carries_position_alpha_scale_and_clip_properties() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 430,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let render_node = DexValue::Object(DexObjectRef {
        id: 431,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 432,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });

    for (name, value) in [
        ("positionLeft", 3),
        ("positionTop", 4),
        ("positionRight", 43),
        ("positionBottom", 24),
    ] {
        assert!(program.write_stored_instance_field(
            &render_node,
            &render_node_position_field(name),
            DexValue::Int(value),
        ));
    }
    assert!(program.write_stored_instance_field(
        &render_node,
        &render_node_alpha_field(),
        DexValue::Float(0.5),
    ));
    assert!(program.write_stored_instance_field(
        &render_node,
        &render_node_scale_x_field(),
        DexValue::Float(2.0),
    ));
    assert!(program.write_stored_instance_field(
        &render_node,
        &render_node_scale_y_field(),
        DexValue::Float(0.25),
    ));
    assert!(program.write_stored_instance_field(
        &render_node,
        &render_node_clip_to_bounds_field(),
        DexValue::Int(0),
    ));
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_color_field(),
        DexValue::Int(0xff44_5566u32 as i32),
    ));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.render_node_draw_ops.insert(
            map_identity_key(&render_node),
            vec![CanvasDrawOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 10.0,
                bottom: 12.0,
                paint,
            }],
        );
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![CanvasDrawOp::RenderNode {
                render_node: render_node.clone(),
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 100,
            height: 80,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::RenderNode {
            left: 3.0,
            top: 4.0,
            right: 43.0,
            bottom: 24.0,
            alpha: 0.5,
            scale_x: 2.0,
            scale_y: 0.25,
            clip_to_bounds: false,
            ops: vec![DexRuntimeCanvasOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 10.0,
                bottom: 12.0,
                paint: DexRuntimeCanvasPaint::fill(0xff44_5566),
            }],
        }]
    );
}

#[test]
fn view_snapshot_freezes_mutable_paint_at_draw_time() {
    let program = DexProgram::new(Vec::new());
    let draw_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "drawRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFFL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "Landroid/graphics/Paint;".to_owned(),
            ],
        },
    };
    let canvas = DexValue::Object(DexObjectRef {
        id: 330,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 331,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });

    assert!(program.write_stored_instance_field(
        &paint,
        &paint_blend_mode_field(),
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/BlendMode;.CLEAR")),
    ));
    assert_eq!(
        program.invoke_method(
            &draw_rect,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(0.0),
                DexValue::Float(0.0),
                DexValue::Float(24.0),
                DexValue::Float(24.0),
                paint.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_blend_mode_field(),
        DexValue::Reference(std::rc::Rc::from("Landroid/graphics/BlendMode;.SRC_OVER")),
    ));
    program
        .runtime
        .framework
        .graphics
        .borrow_mut()
        .runtime_canvas_frames
        .push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 24,
            height: 24,
            canvas_key: map_identity_key(&canvas),
        });

    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![DexRuntimeCanvasOp::Rect {
            left: 0.0,
            top: 0.0,
            right: 24.0,
            bottom: 24.0,
            paint: DexRuntimeCanvasPaint {
                blend_mode: DexRuntimeCanvasBlendMode::Clear,
                ..DexRuntimeCanvasPaint::fill(0xff00_0000)
            },
        }]
    );
}

#[test]
fn view_snapshot_replays_path_ops() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 320,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 323,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let clip_op = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Region$Op;.INTERSECT"));

    assert!(program.write_stored_instance_field(
        &paint,
        &paint_color_field(),
        DexValue::Int(0xff44_5566u32 as i32),
    ));

    let path_ops = vec![
        PathOp::MoveTo { x: 3.0, y: 4.0 },
        PathOp::LineTo { x: 13.0, y: 14.0 },
        PathOp::RLineTo { dx: 2.0, dy: 3.0 },
        PathOp::QuadTo {
            x1: 5.0,
            y1: 6.0,
            x2: 15.0,
            y2: 16.0,
        },
        PathOp::BooleanOp {
            left: vec![PathOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 31.0,
                bottom: 42.0,
                clockwise: true,
            }],
            right: vec![PathOp::MoveTo { x: 17.0, y: 18.0 }],
            op: PathBooleanOp::Intersect,
        },
        PathOp::Rect {
            left: 1.0,
            top: 2.0,
            right: 31.0,
            bottom: 42.0,
            clockwise: true,
        },
        PathOp::RoundRect {
            left: 1.0,
            top: 2.0,
            right: 31.0,
            bottom: 42.0,
            radii: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
            clockwise: true,
        },
        PathOp::Close,
    ];

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![
                CanvasDrawOp::ClipRect {
                    left: 0.0,
                    top: 0.0,
                    right: 50.0,
                    bottom: 60.0,
                    op: clip_op.clone(),
                },
                CanvasDrawOp::ClipPath {
                    ops: path_ops.clone(),
                    op: clip_op,
                },
                CanvasDrawOp::Path {
                    ops: path_ops,
                    paint,
                },
            ],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 100,
            height: 80,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    let snapshot = program.fw().view_snapshot();
    assert_eq!(
        snapshot.runtime_canvas_frames[0].ops,
        vec![
            DexRuntimeCanvasOp::ClipRect {
                left: 0.0,
                top: 0.0,
                right: 50.0,
                bottom: 60.0,
                op: DexRuntimeCanvasClipOp::Intersect,
            },
            DexRuntimeCanvasOp::ClipPath {
                ops: expected_runtime_canvas_path_ops(),
                op: DexRuntimeCanvasClipOp::Intersect,
            },
            DexRuntimeCanvasOp::Path {
                paint: DexRuntimeCanvasPaint::fill(0xff44_5566),
                ops: expected_runtime_canvas_path_ops(),
            },
        ]
    );
}

fn expected_runtime_canvas_path_ops() -> Vec<DexRuntimeCanvasPathOp> {
    vec![
        DexRuntimeCanvasPathOp::MoveTo { x: 3.0, y: 4.0 },
        DexRuntimeCanvasPathOp::LineTo { x: 13.0, y: 14.0 },
        DexRuntimeCanvasPathOp::RLineTo { dx: 2.0, dy: 3.0 },
        DexRuntimeCanvasPathOp::QuadTo {
            x1: 5.0,
            y1: 6.0,
            x2: 15.0,
            y2: 16.0,
        },
        DexRuntimeCanvasPathOp::BooleanOp {
            left: vec![DexRuntimeCanvasPathOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 31.0,
                bottom: 42.0,
                clockwise: true,
            }],
            right: vec![DexRuntimeCanvasPathOp::MoveTo { x: 17.0, y: 18.0 }],
            op: DexRuntimeCanvasPathBooleanOp::Intersect,
        },
        DexRuntimeCanvasPathOp::Rect {
            left: 1.0,
            top: 2.0,
            right: 31.0,
            bottom: 42.0,
            clockwise: true,
        },
        DexRuntimeCanvasPathOp::RoundRect {
            left: 1.0,
            top: 2.0,
            right: 31.0,
            bottom: 42.0,
            radii: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
            clockwise: true,
        },
        DexRuntimeCanvasPathOp::Close,
    ]
}

#[test]
fn builtin_outline_no_arg_constructor_is_noop() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Outline;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_round_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Outline;".to_owned(),
        name: "setRoundRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIIIF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "F".to_owned(),
            ],
        },
    };
    let set_alpha = DexMethodId {
        class_descriptor: "Landroid/graphics/Outline;".to_owned(),
        name: "setAlpha".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let outline = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Outline;"),
    });

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![outline]))),
        Some(DexExecutionResult::Void)
    );
    let outline = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Outline;"),
    });
    assert_eq!(
        program.invoke_method(
            &set_round_rect,
            Some(&test_invocation(vec![
                outline.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
                DexValue::Float(5.5),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(
            &outline,
            &outline_field("roundRectLeft", &DexValue::Int(0))
        ),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &outline,
            &outline_field("roundRectBottom", &DexValue::Int(0))
        ),
        Some(DexValue::Int(4))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &outline,
            &outline_field("roundRectRadius", &DexValue::Float(0.0))
        ),
        Some(DexValue::Float(5.5))
    );
    assert_eq!(
        program.invoke_method(
            &set_alpha,
            Some(&test_invocation(vec![
                outline.clone(),
                DexValue::Float(0.75),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .read_stored_instance_field(&outline, &outline_field("alpha", &DexValue::Float(0.0))),
        Some(DexValue::Float(0.75))
    );
}

#[test]
fn aosp_render_node_api29_layer_primitives_share_retained_display_list() {
    let program = DexProgram::new(Vec::new());
    let constructor = graphics_method(
        "Landroid/graphics/RenderNode;",
        "<init>",
        "V",
        &["Ljava/lang/String;"],
    );
    let set_position = graphics_method(
        "Landroid/graphics/RenderNode;",
        "setPosition",
        "Z",
        &["I", "I", "I", "I"],
    );
    let offset_left_and_right = graphics_method(
        "Landroid/graphics/RenderNode;",
        "offsetLeftAndRight",
        "Z",
        &["I"],
    );
    let offset_top_and_bottom = graphics_method(
        "Landroid/graphics/RenderNode;",
        "offsetTopAndBottom",
        "Z",
        &["I"],
    );
    let get_left = graphics_method("Landroid/graphics/RenderNode;", "getLeft", "I", &[]);
    let get_top = graphics_method("Landroid/graphics/RenderNode;", "getTop", "I", &[]);
    let get_right = graphics_method("Landroid/graphics/RenderNode;", "getRight", "I", &[]);
    let get_bottom = graphics_method("Landroid/graphics/RenderNode;", "getBottom", "I", &[]);
    let get_width = graphics_method("Landroid/graphics/RenderNode;", "getWidth", "I", &[]);
    let get_height = graphics_method("Landroid/graphics/RenderNode;", "getHeight", "I", &[]);
    let get_unique_id = graphics_method("Landroid/graphics/RenderNode;", "getUniqueId", "J", &[]);
    let get_clip_to_bounds =
        graphics_method("Landroid/graphics/RenderNode;", "getClipToBounds", "Z", &[]);
    let set_clip_to_bounds = graphics_method(
        "Landroid/graphics/RenderNode;",
        "setClipToBounds",
        "Z",
        &["Z"],
    );
    let get_translation_x =
        graphics_method("Landroid/graphics/RenderNode;", "getTranslationX", "F", &[]);
    let set_translation_x = graphics_method(
        "Landroid/graphics/RenderNode;",
        "setTranslationX",
        "Z",
        &["F"],
    );
    let get_rotation_z = graphics_method("Landroid/graphics/RenderNode;", "getRotationZ", "F", &[]);
    let set_rotation_z =
        graphics_method("Landroid/graphics/RenderNode;", "setRotationZ", "Z", &["F"]);
    let get_ambient_shadow_color = graphics_method(
        "Landroid/graphics/RenderNode;",
        "getAmbientShadowColor",
        "I",
        &[],
    );
    let set_ambient_shadow_color = graphics_method(
        "Landroid/graphics/RenderNode;",
        "setAmbientShadowColor",
        "Z",
        &["I"],
    );
    let begin_recording = graphics_method(
        "Landroid/graphics/RenderNode;",
        "beginRecording",
        "Landroid/graphics/RecordingCanvas;",
        &["I", "I"],
    );
    let end_recording = graphics_method("Landroid/graphics/RenderNode;", "endRecording", "V", &[]);
    let has_display_list =
        graphics_method("Landroid/graphics/RenderNode;", "hasDisplayList", "Z", &[]);
    let get_clip_bounds = graphics_method(
        "Landroid/graphics/Canvas;",
        "getClipBounds",
        "Z",
        &["Landroid/graphics/Rect;"],
    );
    let draw_rect = graphics_method(
        "Landroid/graphics/Canvas;",
        "drawRect",
        "V",
        &["F", "F", "F", "F", "Landroid/graphics/Paint;"],
    );
    let draw_render_node = graphics_method(
        "Landroid/graphics/Canvas;",
        "drawRenderNode",
        "V",
        &["Landroid/graphics/RenderNode;"],
    );
    let render_node = DexValue::Object(DexObjectRef {
        id: 80,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 81,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let rect = DexValue::Object(DexObjectRef {
        id: 82,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Rect;"),
    });
    let target_canvas = DexValue::Object(DexObjectRef {
        id: 83,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::String(std::rc::Rc::from("Compose"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &get_clip_to_bounds,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_bounds,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_clip_to_bounds,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_position,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(10),
                DexValue::Int(20),
                DexValue::Int(110),
                DexValue::Int(70)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get_left, Some(&test_invocation(vec![render_node.clone()]))),
        Some(DexExecutionResult::Int(10))
    );
    assert_eq!(
        program.invoke_method(&get_top, Some(&test_invocation(vec![render_node.clone()]))),
        Some(DexExecutionResult::Int(20))
    );
    assert_eq!(
        program.invoke_method(
            &get_right,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(110))
    );
    assert_eq!(
        program.invoke_method(
            &get_bottom,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(70))
    );
    assert_eq!(
        program.invoke_method(
            &get_width,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(100))
    );
    assert_eq!(
        program.invoke_method(
            &get_height,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(50))
    );
    assert_eq!(
        program.invoke_method(
            &offset_left_and_right,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(5)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &offset_top_and_bottom,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(-10)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(&get_left, Some(&test_invocation(vec![render_node.clone()]))),
        Some(DexExecutionResult::Int(15))
    );
    assert_eq!(
        program.invoke_method(&get_top, Some(&test_invocation(vec![render_node.clone()]))),
        Some(DexExecutionResult::Int(10))
    );
    let Some(DexExecutionResult::Value(first_unique_id)) = program.invoke_method(
        &get_unique_id,
        Some(&test_invocation(vec![render_node.clone()])),
    ) else {
        panic!("AOSP RenderNode.getUniqueId should return a long value");
    };
    assert_ne!(first_unique_id, DexValue::Long(0));
    assert_eq!(
        program.invoke_method(
            &get_unique_id,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Value(first_unique_id))
    );
    assert_eq!(
        program.invoke_method(
            &set_translation_x,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(3.5)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_translation_x,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(3.5)))
    );
    assert_eq!(
        program.invoke_method(
            &set_rotation_z,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(45.0)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_rotation_z,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Value(DexValue::Float(45.0)))
    );
    assert_eq!(
        program.invoke_method(
            &set_ambient_shadow_color,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(0xff12_3456u32 as i32)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &get_ambient_shadow_color,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(0xff12_3456u32 as i32))
    );
    let Some(DexExecutionResult::Value(recording_canvas)) = program.invoke_method(
        &begin_recording,
        Some(&test_invocation(vec![
            render_node.clone(),
            DexValue::Int(32),
            DexValue::Int(24),
        ])),
    ) else {
        panic!("AOSP RenderNode.beginRecording(width,height) should return a RecordingCanvas");
    };
    assert_eq!(
        program.invoke_method(
            &get_clip_bounds,
            Some(&test_invocation(vec![
                recording_canvas.clone(),
                rect.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("right")),
        Some(DexValue::Int(32))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("bottom")),
        Some(DexValue::Int(24))
    );
    assert_eq!(
        program.invoke_method(
            &draw_rect,
            Some(&test_invocation(vec![
                recording_canvas.clone(),
                DexValue::Float(1.0),
                DexValue::Float(2.0),
                DexValue::Float(3.0),
                DexValue::Float(4.0),
                paint.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &end_recording,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &has_display_list,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &draw_render_node,
            Some(&test_invocation(vec![
                target_canvas.clone(),
                render_node.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .canvas_draw_ops
            .get(&map_identity_key(&target_canvas)),
        Some(&vec![CanvasDrawOp::RenderNode {
            render_node: render_node.clone()
        }])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_draw_ops
            .get(&map_identity_key(&render_node)),
        Some(&vec![CanvasDrawOp::Rect {
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
            paint
        }])
    );
}

#[test]
fn androidx_graphics_layer_update_display_list_records_only_dirty_render_node() {
    let program = DexProgram::new(Vec::new());
    let begin_recording = graphics_method(
        "Landroid/graphics/RenderNode;",
        "beginRecording",
        "Landroid/graphics/RecordingCanvas;",
        &["I", "I"],
    );
    let end_recording = graphics_method("Landroid/graphics/RenderNode;", "endRecording", "V", &[]);
    let has_display_list =
        graphics_method("Landroid/graphics/RenderNode;", "hasDisplayList", "Z", &[]);
    let discard_display_list = graphics_method(
        "Landroid/graphics/RenderNode;",
        "discardDisplayList",
        "V",
        &[],
    );
    let set_translation_x = graphics_method(
        "Landroid/graphics/RenderNode;",
        "setTranslationX",
        "Z",
        &["F"],
    );
    let draw_rect = graphics_method(
        "Landroid/graphics/Canvas;",
        "drawRect",
        "V",
        &["F", "F", "F", "F", "Landroid/graphics/Paint;"],
    );
    let draw_render_node = graphics_method(
        "Landroid/graphics/Canvas;",
        "drawRenderNode",
        "V",
        &["Landroid/graphics/RenderNode;"],
    );
    let first = DexValue::Object(DexObjectRef {
        id: 91,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let second = DexValue::Object(DexObjectRef {
        id: 92,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 93,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let target_canvas = DexValue::Object(DexObjectRef {
        id: 94,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });

    let Some(DexExecutionResult::Value(first_canvas)) = program.invoke_method(
        &begin_recording,
        Some(&test_invocation(vec![
            first.clone(),
            DexValue::Int(40),
            DexValue::Int(40),
        ])),
    ) else {
        panic!("AndroidX GraphicsLayerV29.record should begin first layer recording");
    };
    assert_eq!(
        program.invoke_method(
            &draw_rect,
            Some(&test_invocation(vec![
                first_canvas,
                DexValue::Float(1.0),
                DexValue::Float(2.0),
                DexValue::Float(3.0),
                DexValue::Float(4.0),
                paint.clone(),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&end_recording, Some(&test_invocation(vec![first.clone()]))),
        Some(DexExecutionResult::Void)
    );

    let Some(DexExecutionResult::Value(second_canvas)) = program.invoke_method(
        &begin_recording,
        Some(&test_invocation(vec![
            second.clone(),
            DexValue::Int(40),
            DexValue::Int(40),
        ])),
    ) else {
        panic!("AndroidX GraphicsLayerV29.record should begin second layer recording");
    };
    assert_eq!(
        program.invoke_method(
            &draw_rect,
            Some(&test_invocation(vec![
                second_canvas,
                DexValue::Float(10.0),
                DexValue::Float(20.0),
                DexValue::Float(30.0),
                DexValue::Float(40.0),
                paint.clone(),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&end_recording, Some(&test_invocation(vec![second.clone()]))),
        Some(DexExecutionResult::Void)
    );

    let first_key = map_identity_key(&first);
    let second_key = map_identity_key(&second);
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&first_key),
        Some(&1)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&second_key),
        Some(&1)
    );

    assert_eq!(
        program.invoke_method(
            &draw_render_node,
            Some(&test_invocation(vec![target_canvas.clone(), first.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &draw_render_node,
            Some(&test_invocation(vec![
                target_canvas.clone(),
                second.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .canvas_draw_ops
            .get(&map_identity_key(&target_canvas)),
        Some(&vec![
            CanvasDrawOp::RenderNode {
                render_node: first.clone(),
            },
            CanvasDrawOp::RenderNode {
                render_node: second.clone(),
            },
        ])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&first_key),
        Some(&1)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&second_key),
        Some(&1)
    );

    assert_eq!(
        program.invoke_method(
            &set_translation_x,
            Some(&test_invocation(vec![first.clone(), DexValue::Float(8.0)]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&first_key),
        Some(&1)
    );

    let Some(DexExecutionResult::Value(first_redraw_canvas)) = program.invoke_method(
        &begin_recording,
        Some(&test_invocation(vec![
            first.clone(),
            DexValue::Int(40),
            DexValue::Int(40),
        ])),
    ) else {
        panic!("AndroidX GraphicsLayerOwnerLayer.updateDisplayList should rerecord dirty layer");
    };
    assert_eq!(
        program.invoke_method(
            &draw_rect,
            Some(&test_invocation(vec![
                first_redraw_canvas,
                DexValue::Float(5.0),
                DexValue::Float(6.0),
                DexValue::Float(7.0),
                DexValue::Float(8.0),
                paint.clone(),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&end_recording, Some(&test_invocation(vec![first.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&first_key),
        Some(&2)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_generations
            .get(&second_key),
        Some(&1)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_draw_ops
            .get(&first_key),
        Some(&vec![CanvasDrawOp::Rect {
            left: 5.0,
            top: 6.0,
            right: 7.0,
            bottom: 8.0,
            paint: paint.clone(),
        }])
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_draw_ops
            .get(&second_key),
        Some(&vec![CanvasDrawOp::Rect {
            left: 10.0,
            top: 20.0,
            right: 30.0,
            bottom: 40.0,
            paint,
        }])
    );
    assert_eq!(
        program.invoke_method(
            &discard_display_list,
            Some(&test_invocation(vec![second.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&has_display_list, Some(&test_invocation(vec![second]))),
        Some(DexExecutionResult::Int(0))
    );
    assert!(!program
        .runtime
        .framework
        .graphics
        .borrow()
        .render_node_generations
        .contains_key(&second_key));
}

#[test]
fn builtin_render_node_constructor_stores_name() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Ljava/lang/String;".to_owned()],
        },
    };
    let set_clip_to_bounds = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setClipToBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let begin_recording = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "beginRecording".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/RecordingCanvas;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let end_recording = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "endRecording".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let has_display_list = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "hasDisplayList".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let discard_display_list = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "discardDisplayList".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_matrix = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "getMatrix".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Matrix;".to_owned()],
        },
    };
    let is_hardware_accelerated = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "isHardwareAccelerated".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_use_compositing_layer = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setUseCompositingLayer".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned(), "Landroid/graphics/Paint;".to_owned()],
        },
    };
    let set_clip_to_outline = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setClipToOutline".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_elevation = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setElevation".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_alpha = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setAlpha".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_scale_x = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setScaleX".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_scale_y = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setScaleY".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_position = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setPosition".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZIIII".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let set_pivot_x = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setPivotX".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_pivot_y = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setPivotY".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned()],
        },
    };
    let set_has_overlapping_rendering = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setHasOverlappingRendering".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZZ".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Z".to_owned()],
        },
    };
    let set_outline = DexMethodId {
        class_descriptor: "Landroid/graphics/RenderNode;".to_owned(),
        name: "setOutline".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["Landroid/graphics/Outline;".to_owned()],
        },
    };
    let render_node = DexValue::Object(DexObjectRef {
        id: 9,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let paint = DexValue::Object(DexObjectRef {
        id: 10,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Paint;"),
    });
    let outline = DexValue::Object(DexObjectRef {
        id: 11,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Outline;"),
    });
    let matrix = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Matrix;"),
    });

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::String(std::rc::Rc::from("Compose"))
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_name_field()),
        Some(DexValue::String(std::rc::Rc::from("Compose")))
    );
    assert_eq!(
        program.invoke_method(
            &has_display_list,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    let Some(DexExecutionResult::Value(recording_canvas)) = program.invoke_method(
        &begin_recording,
        Some(&test_invocation(vec![render_node.clone()])),
    ) else {
        panic!("beginRecording should return a RecordingCanvas");
    };
    assert_eq!(
        value_class_descriptor(&recording_canvas),
        Some("Landroid/graphics/RecordingCanvas;")
    );
    assert_eq!(
        program
            .read_stored_instance_field(&recording_canvas, &recording_canvas_render_node_field()),
        Some(render_node.clone())
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_recording_canvas_field()),
        Some(recording_canvas.clone())
    );
    assert_eq!(
        program.invoke_method(
            &is_hardware_accelerated,
            Some(&test_invocation(vec![recording_canvas.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    let recorded_ops = vec![CanvasDrawOp::Rect {
        left: 1.0,
        top: 2.0,
        right: 3.0,
        bottom: 4.0,
        paint: paint.clone(),
    }];
    program
        .runtime
        .framework
        .graphics
        .borrow_mut()
        .canvas_draw_ops
        .insert(map_identity_key(&recording_canvas), recorded_ops.clone());
    assert_eq!(
        program.invoke_method(
            &end_recording,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .render_node_draw_ops
            .get(&map_identity_key(&render_node))
            .cloned(),
        Some(recorded_ops)
    );
    assert_eq!(
        program.invoke_method(
            &has_display_list,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &discard_display_list,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .graphics
        .borrow()
        .render_node_draw_ops
        .contains_key(&map_identity_key(&render_node)));
    assert_eq!(
        program.invoke_method(
            &has_display_list,
            Some(&test_invocation(vec![render_node.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &get_matrix,
            Some(&test_invocation(vec![render_node.clone(), matrix.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&AndroidMatrixState::identity())
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_recording_canvas_field()),
        Some(DexValue::Null)
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_bounds,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_bounds,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_clip_to_bounds_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_bounds,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_use_compositing_layer,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(0),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_use_compositing_layer,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1),
                paint.clone()
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .read_stored_instance_field(&render_node, &render_node_use_compositing_layer_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program
            .read_stored_instance_field(&render_node, &render_node_compositing_layer_paint_field()),
        Some(paint)
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_outline,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_clip_to_outline_field()),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &set_clip_to_outline,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_elevation,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(4.5)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_elevation_field()),
        Some(DexValue::Float(4.5))
    );
    assert_eq!(
        program.invoke_method(
            &set_elevation,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(4.5)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_alpha,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(1.0)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_alpha,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(0.5)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_alpha_field()),
        Some(DexValue::Float(0.5))
    );
    assert_eq!(
        program.invoke_method(
            &set_alpha,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(0.5)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_scale_x,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(1.0)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_scale_x,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(0.8)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_scale_x_field()),
        Some(DexValue::Float(0.8))
    );
    assert_eq!(
        program.invoke_method(
            &set_scale_y,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(1.0)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_scale_y,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(0.8)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_scale_y_field()),
        Some(DexValue::Float(0.8))
    );
    assert_eq!(
        program.invoke_method(
            &set_position,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program
            .read_stored_instance_field(&render_node, &render_node_position_field("positionRight")),
        Some(DexValue::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &set_position,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_pivot_x,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(5.5)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_pivot_x_field()),
        Some(DexValue::Float(5.5))
    );
    assert_eq!(
        program.invoke_method(
            &set_pivot_x,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(5.5)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_pivot_y,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(6.5)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_pivot_y_field()),
        Some(DexValue::Float(6.5))
    );
    assert_eq!(
        program.invoke_method(
            &set_pivot_y,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Float(6.5)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_has_overlapping_rendering,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(1)
            ]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_has_overlapping_rendering,
            Some(&test_invocation(vec![
                render_node.clone(),
                DexValue::Int(0)
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(
            &render_node,
            &render_node_has_overlapping_rendering_field()
        ),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &set_outline,
            Some(&test_invocation(vec![render_node.clone(), outline.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&render_node, &render_node_outline_field()),
        Some(outline)
    );
}

#[test]
fn builtin_path_no_arg_constructor_is_noop() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set_fill_type = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "setFillType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Path$FillType;".to_owned()],
        },
    };
    let get_fill_type = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "getFillType".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/Path$FillType;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let rewind = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "rewind".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let move_to = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "moveTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let line_to = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "lineTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let r_line_to = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "rLineTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let quad_to = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "quadTo".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
            ],
        },
    };
    let add_round_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "addRoundRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/graphics/RectF;".to_owned(),
                "[F".to_owned(),
                "Landroid/graphics/Path$Direction;".to_owned(),
            ],
        },
    };
    let add_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "addRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Landroid/graphics/RectF;".to_owned(),
                "Landroid/graphics/Path$Direction;".to_owned(),
            ],
        },
    };
    let close = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "close".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let path = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Path;"),
    });
    let rectf = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RectF;"),
    });
    for (name, value) in [
        ("left", 1.0),
        ("top", 2.0),
        ("right", 31.0),
        ("bottom", 42.0),
    ] {
        assert!(program.write_stored_instance_field(
            &rectf,
            &rectf_float_field(name),
            DexValue::Float(value),
        ));
    }
    let radii = program
        .allocate_array("[F".to_owned(), 8)
        .expect("radii array should allocate");
    for index in 0..8 {
        program
            .fw()
            .write_array_value(&radii, index, DexValue::Float(index as f32 + 0.5))
            .expect("radii array write should succeed");
    }
    let direction = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Path$Direction;.CW"));
    let default_fill_type = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Path$FillType;.WINDING",
    ));
    let fill_type = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/Path$FillType;.EVEN_ODD",
    ));

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_fill_type, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Value(default_fill_type))
    );
    assert_eq!(
        program.invoke_method(
            &set_fill_type,
            Some(&test_invocation(vec![path.clone(), fill_type.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&path, &path_fill_type_field()),
        Some(fill_type.clone())
    );
    assert_eq!(
        program.invoke_method(&get_fill_type, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Value(fill_type))
    );
    assert_eq!(
        program.invoke_method(
            &move_to,
            Some(&test_invocation(vec![
                path.clone(),
                DexValue::Float(12.0),
                DexValue::Float(24.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &line_to,
            Some(&test_invocation(vec![
                path.clone(),
                DexValue::Float(36.0),
                DexValue::Float(48.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &r_line_to,
            Some(&test_invocation(vec![
                path.clone(),
                DexValue::Float(5.0),
                DexValue::Float(6.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &quad_to,
            Some(&test_invocation(vec![
                path.clone(),
                DexValue::Float(1.0),
                DexValue::Float(2.0),
                DexValue::Float(3.0),
                DexValue::Float(4.0),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_rect,
            Some(&test_invocation(vec![
                path.clone(),
                rectf.clone(),
                direction.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &add_round_rect,
            Some(&test_invocation(vec![
                path.clone(),
                rectf.clone(),
                radii.clone(),
                direction.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&close, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .path_ops
            .get(&map_identity_key(&path)),
        Some(&vec![
            PathOp::MoveTo { x: 12.0, y: 24.0 },
            PathOp::LineTo { x: 36.0, y: 48.0 },
            PathOp::RLineTo { dx: 5.0, dy: 6.0 },
            PathOp::QuadTo {
                x1: 1.0,
                y1: 2.0,
                x2: 3.0,
                y2: 4.0,
            },
            PathOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 31.0,
                bottom: 42.0,
                clockwise: true,
            },
            PathOp::RoundRect {
                left: 1.0,
                top: 2.0,
                right: 31.0,
                bottom: 42.0,
                radii: vec![0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5],
                clockwise: true,
            },
            PathOp::Close,
        ])
    );
    assert_eq!(
        program.invoke_method(&rewind, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert!(!program
        .runtime
        .framework
        .graphics
        .borrow()
        .path_ops
        .contains_key(&map_identity_key(&path)));
    assert_eq!(
        program.read_stored_instance_field(&path, &path_fill_type_field()),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Landroid/graphics/Path$FillType;.EVEN_ODD"
        )))
    );
}

#[test]
fn builtin_path_op_clones_source_ops_into_receiver() {
    let program = DexProgram::new(Vec::new());
    let method = DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: "op".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZLLL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "Landroid/graphics/Path;".to_owned(),
                "Landroid/graphics/Path;".to_owned(),
                "Landroid/graphics/Path$Op;".to_owned(),
            ],
        },
    };
    let receiver = DexValue::Object(DexObjectRef {
        id: 10,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Path;"),
    });
    let left = DexValue::Object(DexObjectRef {
        id: 11,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Path;"),
    });
    let right = DexValue::Object(DexObjectRef {
        id: 12,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Path;"),
    });
    let op = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Path$Op;.INTERSECT"));

    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime.path_ops.insert(
            map_identity_key(&left),
            vec![PathOp::MoveTo { x: 1.0, y: 2.0 }],
        );
        runtime.path_ops.insert(
            map_identity_key(&right),
            vec![PathOp::LineTo { x: 3.0, y: 4.0 }],
        );
    }

    assert_eq!(
        program.invoke_method(
            &method,
            Some(&test_invocation(vec![
                receiver.clone(),
                left.clone(),
                right.clone(),
                op,
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );

    program
        .runtime
        .framework
        .graphics
        .borrow_mut()
        .path_ops
        .get_mut(&map_identity_key(&left))
        .expect("left path ops should remain available")
        .push(PathOp::LineTo { x: 9.0, y: 10.0 });

    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .path_ops
            .get(&map_identity_key(&receiver)),
        Some(&vec![PathOp::BooleanOp {
            left: vec![PathOp::MoveTo { x: 1.0, y: 2.0 }],
            right: vec![PathOp::LineTo { x: 3.0, y: 4.0 }],
            op: PathBooleanOp::Intersect,
        }])
    );
}

#[test]
fn builtin_blend_mode_color_filter_constructor_stores_color_and_mode() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/BlendModeColorFilter;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["I".to_owned(), "Landroid/graphics/BlendMode;".to_owned()],
        },
    };
    let filter = DexValue::Object(DexObjectRef {
        id: 2,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/BlendModeColorFilter;"),
    });
    let mode = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/BlendMode;.SRC_IN"));

    assert_eq!(
        program.invoke_method(
            &constructor,
            Some(&test_invocation(vec![
                filter.clone(),
                DexValue::Int(0xff00_ff00u32 as i32),
                mode.clone()
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&filter, &blend_mode_color_filter_color_field()),
        Some(DexValue::Int(0xff00_ff00u32 as i32))
    );
    assert_eq!(
        program.read_stored_instance_field(&filter, &blend_mode_color_filter_mode_field()),
        Some(mode)
    );
}

#[test]
fn builtin_matrix_no_arg_constructor_stores_identity_state() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Matrix;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let translate = DexMethodId {
        class_descriptor: "Landroid/graphics/Matrix;".to_owned(),
        name: "preTranslate".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZFF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let post_translate = DexMethodId {
        name: "postTranslate".to_owned(),
        ..translate.clone()
    };
    let reset = DexMethodId {
        class_descriptor: "Landroid/graphics/Matrix;".to_owned(),
        name: "reset".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_values = DexMethodId {
        class_descriptor: "Landroid/graphics/Matrix;".to_owned(),
        name: "getValues".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V[".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["[F".to_owned()],
        },
    };
    let matrix = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Matrix;"),
    });
    let values = program
        .allocate_array("[F".to_owned(), 9)
        .expect("float array should allocate");

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![matrix.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&AndroidMatrixState::identity())
    );
    assert_eq!(
        program.invoke_method(
            &translate,
            Some(&test_invocation(vec![
                matrix.clone(),
                DexValue::Float(7.0),
                DexValue::Float(11.0),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    let mut translated = AndroidMatrixState::identity();
    translated.values[2] = 7.0;
    translated.values[5] = 11.0;
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&translated)
    );
    assert_eq!(
        program.invoke_method(
            &post_translate,
            Some(&test_invocation(vec![
                matrix.clone(),
                DexValue::Float(2.0),
                DexValue::Float(3.0),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    translated.values[2] = 9.0;
    translated.values[5] = 14.0;
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&translated)
    );
    assert_eq!(
        program.invoke_method(
            &get_values,
            Some(&test_invocation(vec![matrix.clone(), values.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&map_identity_key(&values)),
        Some(translated.values.map(DexValue::Float).to_vec())
    );
    assert_eq!(
        program.invoke_method(&reset, Some(&test_invocation(vec![matrix.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&AndroidMatrixState::identity())
    );
}

#[test]
fn builtin_view_transform_matrix_translates_by_view_global_offset() {
    let program = DexProgram::new(Vec::new());
    let transform_global = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "transformMatrixToGlobal".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Matrix;".to_owned()],
        },
    };
    let transform_local = DexMethodId {
        class_descriptor: "Landroid/view/View;".to_owned(),
        name: "transformMatrixToLocal".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Matrix;".to_owned()],
        },
    };
    let parent = DexValue::Reference(std::rc::Rc::from("Landroid/view/ViewGroup;:parent"));
    let child = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:child"));
    let matrix = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Matrix;"),
    });

    for (name, value) in [("left", 10), ("top", 20), ("right", 210), ("bottom", 220)] {
        assert!(program.write_stored_instance_field(
            &parent,
            &view_bounds_int_field(name),
            DexValue::Int(value),
        ));
    }
    for (name, value) in [("left", 3), ("top", 4), ("right", 103), ("bottom", 104)] {
        assert!(program.write_stored_instance_field(
            &child,
            &view_bounds_int_field(name),
            DexValue::Int(value),
        ));
    }
    program
        .runtime
        .framework
        .view
        .borrow_mut()
        .view_parents
        .insert(map_identity_key(&child), parent);

    assert_eq!(
        program.invoke_method(
            &transform_global,
            Some(&test_invocation(vec![child.clone(), matrix.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    let mut translated = AndroidMatrixState::identity();
    translated.values[2] = 13.0;
    translated.values[5] = 24.0;
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&translated)
    );
    assert_eq!(
        program.invoke_method(
            &transform_local,
            Some(&test_invocation(vec![child, matrix.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program
            .runtime
            .framework
            .graphics
            .borrow()
            .matrix_values
            .get(&map_identity_key(&matrix)),
        Some(&AndroidMatrixState::identity())
    );
}

#[test]
fn builtin_rectf_no_arg_constructor_stores_zero_edges() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/RectF;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let set = DexMethodId {
        class_descriptor: "Landroid/graphics/RectF;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFFFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
                "F".to_owned(),
            ],
        },
    };
    let rect = DexValue::Object(DexObjectRef {
        id: 19,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RectF;"),
    });

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Void)
    );
    for name in ["left", "top", "right", "bottom"] {
        assert_eq!(
            program.read_stored_instance_field(&rect, &rectf_float_field(name)),
            Some(DexValue::Float(0.0))
        );
    }
    assert_eq!(
        program.invoke_method(
            &set,
            Some(&test_invocation(vec![
                rect.clone(),
                DexValue::Float(1.5),
                DexValue::Float(2.5),
                DexValue::Float(3.5),
                DexValue::Float(4.5),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    for (name, value) in [("left", 1.5), ("top", 2.5), ("right", 3.5), ("bottom", 4.5)] {
        assert_eq!(
            program.read_stored_instance_field(&rect, &rectf_float_field(name)),
            Some(DexValue::Float(value))
        );
    }
}

#[test]
fn builtin_rect_set_stores_edges() {
    let program = DexProgram::new(Vec::new());
    let constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let edge_constructor = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let set = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let set_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned()],
        },
    };
    let set_empty = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "setEmpty".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "V".to_owned(),
            return_type: "V".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_text_bounds = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getTextBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLIIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/String;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "Landroid/graphics/Rect;".to_owned(),
            ],
        },
    };
    let get_char_sequence_bounds = DexMethodId {
        class_descriptor: "Landroid/graphics/Paint;".to_owned(),
        name: "getTextBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLIIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "Ljava/lang/CharSequence;".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "Landroid/graphics/Rect;".to_owned(),
            ],
        },
    };
    let width = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "width".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let height = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "height".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let rect = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Rect;:content"));
    let source_rect = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Rect;:source"));
    let paint = DexValue::Reference(std::rc::Rc::from("Landroid/text/TextPaint;:content"));
    let zero_size_view = DexValue::Reference(std::rc::Rc::from("Landroid/view/View;:id/1"));
    let zero_size_paint = DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/text/TextPaint;:{}",
        map_identity_key(&zero_size_view)
    )));
    let spannable = DexValue::Object(DexObjectRef {
        id: 18,
        class_descriptor: std::rc::Rc::from("Landroid/text/SpannableString;"),
    });
    let invocation = test_invocation(vec![
        rect.clone(),
        DexValue::Int(1),
        DexValue::Int(2),
        DexValue::Int(3),
        DexValue::Int(4),
    ]);
    let source_invocation = test_invocation(vec![
        source_rect.clone(),
        DexValue::Int(10),
        DexValue::Int(20),
        DexValue::Int(30),
        DexValue::Int(40),
    ]);
    let text_bounds_invocation = test_invocation(vec![
        paint.clone(),
        DexValue::String(std::rc::Rc::from(String::new())),
        DexValue::Int(0),
        DexValue::Int(0),
        rect.clone(),
    ]);
    let sized_text_bounds_invocation = test_invocation(vec![
        paint.clone(),
        DexValue::String(std::rc::Rc::from("test")),
        DexValue::Int(0),
        DexValue::Int(4),
        rect.clone(),
    ]);
    let nonempty_text_bounds_invocation = test_invocation(vec![
        zero_size_paint.clone(),
        DexValue::String(std::rc::Rc::from("7")),
        DexValue::Int(0),
        DexValue::Int(1),
        rect.clone(),
    ]);
    program
        .runtime
        .framework
        .text
        .borrow_mut()
        .string_values
        .insert(map_identity_key(&spannable), "7".to_owned());
    let char_sequence_bounds_invocation = test_invocation(vec![
        zero_size_paint,
        spannable,
        DexValue::Int(0),
        DexValue::Int(1),
        rect.clone(),
    ]);

    assert_eq!(
        program.invoke_method(&constructor, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("left")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(&edge_constructor, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("left")),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("bottom")),
        Some(DexValue::Int(4))
    );
    assert_eq!(
        program.invoke_method(&set, Some(&invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("left")),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("top")),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("right")),
        Some(DexValue::Int(3))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("bottom")),
        Some(DexValue::Int(4))
    );
    assert_eq!(
        program.invoke_method(&width, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(&height, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Int(2))
    );
    assert_eq!(
        program.invoke_method(&edge_constructor, Some(&source_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_rect,
            Some(&test_invocation(vec![rect.clone(), source_rect.clone()]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("left")),
        Some(DexValue::Int(10))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("bottom")),
        Some(DexValue::Int(40))
    );
    assert_eq!(
        program.invoke_method(&set_empty, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("left")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("right")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(&get_text_bounds, Some(&text_bounds_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("left")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("bottom")),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        program.invoke_method(&width, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert!(program.write_stored_instance_field(
        &paint,
        &paint_text_size_field(),
        DexValue::Float(20.0),
    ));
    assert_eq!(
        program.invoke_method(&get_text_bounds, Some(&sized_text_bounds_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&rect, &rect_int_field("top")),
        Some(DexValue::Int(-20))
    );
    assert_eq!(
        program.invoke_method(&width, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Int(40))
    );
    assert!(program.write_stored_instance_field(
        &zero_size_view,
        &text_view_text_size_field(),
        DexValue::Float(0.0),
    ));
    assert_eq!(
        program.invoke_method(&get_text_bounds, Some(&nonempty_text_bounds_invocation)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&width, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.invoke_method(
            &get_char_sequence_bounds,
            Some(&char_sequence_bounds_invocation)
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&width, Some(&test_invocation(vec![rect.clone()]))),
        Some(DexExecutionResult::Int(0))
    );
}

#[test]
fn builtin_drawable_set_bounds_copies_rect_edges() {
    let program = DexProgram::new(Vec::new());
    let set_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Rect;".to_owned(),
        name: "set".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIIII".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let set_bounds = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "setBounds".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/graphics/Rect;".to_owned()],
        },
    };
    let set_hotspot = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "setHotspot".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VFF".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["F".to_owned(), "F".to_owned()],
        },
    };
    let set_state = DexMethodId {
        class_descriptor: "Landroid/graphics/drawable/Drawable;".to_owned(),
        name: "setState".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z[".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["[I".to_owned()],
        },
    };
    let rect = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Rect;:drawable-bounds"));
    let drawable = DexValue::Object(DexObjectRef {
        id: 91,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/drawable/RippleDrawable;"),
    });
    let state = program
        .allocate_array("[I".to_owned(), 2)
        .expect("state array should allocate");
    assert_eq!(
        program
            .fw()
            .write_array_value(&state, 0, DexValue::Int(16842919)),
        Some(())
    );
    assert_eq!(
        program
            .fw()
            .write_array_value(&state, 1, DexValue::Int(16842910)),
        Some(())
    );

    assert_eq!(
        program.invoke_method(
            &set_rect,
            Some(&test_invocation(vec![
                rect.clone(),
                DexValue::Int(4),
                DexValue::Int(5),
                DexValue::Int(40),
                DexValue::Int(50),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &set_bounds,
            Some(&test_invocation(vec![drawable.clone(), rect]))
        ),
        Some(DexExecutionResult::Void)
    );
    for (name, value) in [("left", 4), ("top", 5), ("right", 40), ("bottom", 50)] {
        assert_eq!(
            program.read_stored_instance_field(&drawable, &drawable_bounds_int_field(name)),
            Some(DexValue::Int(value))
        );
    }
    assert_eq!(
        program.invoke_method(
            &set_hotspot,
            Some(&test_invocation(vec![
                drawable.clone(),
                DexValue::Float(8.5),
                DexValue::Float(9.5)
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.read_stored_instance_field(&drawable, &drawable_hotspot_float_field("x")),
        Some(DexValue::Float(8.5))
    );
    assert_eq!(
        program.read_stored_instance_field(&drawable, &drawable_hotspot_float_field("y")),
        Some(DexValue::Float(9.5))
    );
    assert_eq!(
        program.invoke_method(
            &set_state,
            Some(&test_invocation(vec![drawable.clone(), state.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    let stored_state = program
        .read_stored_instance_field(&drawable, &drawable_state_field())
        .expect("drawable state should be stored");
    assert_eq!(
        program.invoke_method(
            &set_state,
            Some(&test_invocation(vec![drawable.clone(), state.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        program.fw().write_array_value(&state, 0, DexValue::Int(0)),
        Some(())
    );
    assert_eq!(
        program.fw().read_array_value(&stored_state, 0),
        Some(DexValue::Int(16842919))
    );
}

// cite: frameworks-base Path.java#isEmpty, computeBounds, cubicTo
#[test]
fn path_is_empty_and_compute_bounds_track_recorded_ops() {
    let program = DexProgram::new(Vec::new());
    let path = program.allocate_object("Landroid/graphics/Path;".to_owned());
    let bounds = program.allocate_object("Landroid/graphics/RectF;".to_owned());
    let build = |name: &str, parameters: Vec<String>, return_type: &str| DexMethodId {
        class_descriptor: "Landroid/graphics/Path;".to_owned(),
        name: name.to_owned(),
        proto: crate::dex::DexProto {
            shorty: String::new(),
            return_type: return_type.to_owned(),
            parameters,
        },
    };
    let is_empty = build("isEmpty", Vec::new(), "Z");

    assert_eq!(
        program.invoke_method(&is_empty, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Int(1))
    );

    let move_to = build("moveTo", vec!["F".to_owned(), "F".to_owned()], "V");
    program.invoke_method(
        &move_to,
        Some(&test_invocation(vec![
            path.clone(),
            DexValue::Float(10.0),
            DexValue::Float(20.0),
        ])),
    );
    let cubic_to = build("cubicTo", vec!["F".to_owned(); 6], "V");
    program.invoke_method(
        &cubic_to,
        Some(&test_invocation(vec![
            path.clone(),
            DexValue::Float(30.0),
            DexValue::Float(5.0),
            DexValue::Float(50.0),
            DexValue::Float(40.0),
            DexValue::Float(60.0),
            DexValue::Float(25.0),
        ])),
    );

    assert_eq!(
        program.invoke_method(&is_empty, Some(&test_invocation(vec![path.clone()]))),
        Some(DexExecutionResult::Int(0))
    );

    let compute_bounds = build(
        "computeBounds",
        vec!["Landroid/graphics/RectF;".to_owned(), "Z".to_owned()],
        "V",
    );
    assert_eq!(
        program.invoke_method(
            &compute_bounds,
            Some(&test_invocation(vec![
                path.clone(),
                bounds.clone(),
                DexValue::Int(1),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    let field = |name: &str| crate::dex::DexFieldId {
        class_descriptor: "Landroid/graphics/RectF;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: name.to_owned(),
    };

    assert_eq!(
        program.read_stored_instance_field(&bounds, &field("left")),
        Some(DexValue::Float(10.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&bounds, &field("top")),
        Some(DexValue::Float(5.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&bounds, &field("right")),
        Some(DexValue::Float(60.0))
    );
    assert_eq!(
        program.read_stored_instance_field(&bounds, &field("bottom")),
        Some(DexValue::Float(40.0))
    );

    let reset = build("reset", Vec::new(), "V");
    program.invoke_method(&reset, Some(&test_invocation(vec![path.clone()])));
    assert_eq!(
        program.invoke_method(&is_empty, Some(&test_invocation(vec![path]))),
        Some(DexExecutionResult::Int(1))
    );
}

// cite: frameworks-base Canvas.java#Canvas, getWidth, getHeight, getClipBounds
#[test]
fn unbacked_canvas_has_empty_native_drawing_layer_for_non_default_display() {
    let program = DexProgram::with_config(Vec::new(), FenestraConfig::with_display_size(1000, 600));
    let canvas = program.allocate_object("Landroid/graphics/Canvas;".to_owned());

    assert_eq!(program.fw().canvas_clip_size(&canvas), (0, 0));
}

// cite: frameworks-base ColorStateList.java#ColorStateList, getColorForState, isStateful, withAlpha
// cite: frameworks-base StateSet.java#stateSetMatches
#[test]
fn frameworks_color_state_list_matches_states_and_returns_default_color() {
    let program = DexProgram::new(Vec::new());
    let init = DexMethodId {
        class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VLL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["[[I".to_owned(), "[I".to_owned()],
        },
    };
    let get_color_for_state = DexMethodId {
        class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        name: "getColorForState".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ILI".to_owned(),
            return_type: "I".to_owned(),
            parameters: vec!["[I".to_owned(), "I".to_owned()],
        },
    };
    let is_stateful = DexMethodId {
        class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        name: "isStateful".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "Z".to_owned(),
            return_type: "Z".to_owned(),
            parameters: Vec::new(),
        },
    };

    let disabled_spec =
        program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(-16842910)]);
    let default_spec = program.allocate_filled_array("[I".to_owned(), Vec::new());
    let specs = program.allocate_filled_array("[[I".to_owned(), vec![disabled_spec, default_spec]);
    let colors = program.allocate_filled_array(
        "[I".to_owned(),
        vec![
            DexValue::Int(0xff88_8888u32 as i32),
            DexValue::Int(0xff11_2233u32 as i32),
        ],
    );
    let csl = program.allocate_object("Landroid/content/res/ColorStateList;".to_owned());
    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![csl.clone(), specs, colors]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&is_stateful, Some(&test_invocation(vec![csl.clone()]))),
        Some(DexExecutionResult::Int(1))
    );
    let enabled_state =
        program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(16842910)]);
    assert_eq!(
        program.invoke_method(
            &get_color_for_state,
            Some(&test_invocation(vec![
                csl.clone(),
                enabled_state,
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Int(0xff11_2233u32 as i32))
    );
    let disabled_state = program.allocate_filled_array("[I".to_owned(), Vec::new());
    assert_eq!(
        program.invoke_method(
            &get_color_for_state,
            Some(&test_invocation(vec![
                csl,
                disabled_state,
                DexValue::Int(0),
            ]))
        ),
        Some(DexExecutionResult::Int(0xff88_8888u32 as i32))
    );
}

// cite: frameworks-base PorterDuffColorFilter.java#PorterDuffColorFilter, getColor, getMode
#[test]
fn frameworks_porter_duff_color_filter_stores_color_and_mode_and_rejects_null_mode() {
    let program = DexProgram::new(Vec::new());
    let init = DexMethodId {
        class_descriptor: "Landroid/graphics/PorterDuffColorFilter;".to_owned(),
        name: "<init>".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "VIL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Landroid/graphics/PorterDuff$Mode;".to_owned(),
            ],
        },
    };
    let get_color = DexMethodId {
        class_descriptor: "Landroid/graphics/PorterDuffColorFilter;".to_owned(),
        name: "getColor".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };
    let get_mode = DexMethodId {
        class_descriptor: "Landroid/graphics/PorterDuffColorFilter;".to_owned(),
        name: "getMode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Landroid/graphics/PorterDuff$Mode;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let filter = program.allocate_object("Landroid/graphics/PorterDuffColorFilter;".to_owned());
    let mode = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/PorterDuff$Mode;.SRC_IN",
    ));

    assert_eq!(
        program.invoke_method(
            &init,
            Some(&test_invocation(vec![
                filter.clone(),
                DexValue::Int(0xff1a_73e8u32 as i32),
                mode.clone(),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(&get_color, Some(&test_invocation(vec![filter.clone()]))),
        Some(DexExecutionResult::Int(0xff1a_73e8u32 as i32))
    );
    assert_eq!(
        program.invoke_method(&get_mode, Some(&test_invocation(vec![filter.clone()]))),
        Some(DexExecutionResult::Value(mode))
    );
    let null_res = program.invoke_method(
        &init,
        Some(&test_invocation(vec![
            filter.clone(),
            DexValue::Int(0),
            DexValue::Null,
        ])),
    );
    assert_eq!(null_res, Some(DexExecutionResult::Void));
    assert_eq!(
        program.invoke_method(&get_mode, Some(&test_invocation(vec![filter]))),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
}

#[test]
fn aosp_porter_duff_multiply_and_color_state_list_default_color_and_inset_drawable() {
    // cite: frameworks-base PorterDuff.java#modeToInt, MULTIPLY, ADD
    // cite: frameworks-base PorterDuffColorFilter.java#equals, hashCode
    // cite: frameworks-base ColorStateList.java#ColorStateList, onColorsChanged, isStateful
    // cite: frameworks-base InsetDrawable.java#InsetDrawable
    // cite: frameworks-base TypedValue.java#complexToFloat, getDimension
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

    let f1 = program.allocate_object("Landroid/graphics/PorterDuffColorFilter;".to_owned());
    let f2 = program.allocate_object("Landroid/graphics/PorterDuffColorFilter;".to_owned());
    let multiply = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/PorterDuff$Mode;.MULTIPLY",
    ));
    assert_eq!(
        invoke(
            "Landroid/graphics/PorterDuffColorFilter;",
            "<init>",
            "V",
            vec!["I", "Landroid/graphics/PorterDuff$Mode;"],
            vec![
                f1.clone(),
                DexValue::Int(0xff11_2233u32 as i32),
                multiply.clone()
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/graphics/PorterDuffColorFilter;",
            "<init>",
            "V",
            vec!["I", "Landroid/graphics/PorterDuff$Mode;"],
            vec![f2.clone(), DexValue::Int(0xff11_2233u32 as i32), multiply]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Ljava/lang/Object;",
            "equals",
            "Z",
            vec!["Ljava/lang/Object;"],
            vec![f1.clone(), f2.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Ljava/lang/Object;",
            "hashCode",
            "I",
            vec![],
            vec![f1.clone()]
        ),
        invoke("Ljava/lang/Object;", "hashCode", "I", vec![], vec![f2])
    );
    let paint = program.allocate_object("Landroid/graphics/Paint;".to_owned());
    let _ = invoke(
        "Landroid/graphics/Paint;",
        "<init>",
        "V",
        vec![],
        vec![paint.clone()],
    );
    let _ = invoke(
        "Landroid/graphics/Paint;",
        "setColorFilter",
        "Landroid/graphics/ColorFilter;",
        vec!["Landroid/graphics/ColorFilter;"],
        vec![paint.clone(), f1],
    );
    let canvas = program.allocate_object("Landroid/graphics/Canvas;".to_owned());
    let _ = invoke(
        "Landroid/graphics/Canvas;",
        "<init>",
        "V",
        vec![],
        vec![canvas.clone()],
    );
    let bitmap = program.allocate_object("Landroid/graphics/Bitmap;".to_owned());
    program.write_stored_instance_field(&bitmap, &bitmap_int_field("width"), DexValue::Int(10));
    program.write_stored_instance_field(&bitmap, &bitmap_int_field("height"), DexValue::Int(10));
    {
        let mut graphics = program.runtime.framework.graphics.borrow_mut();
        graphics.canvas_draw_ops.insert(
            map_identity_key(&canvas),
            vec![CanvasDrawOp::Bitmap {
                bitmap,
                source: None,
                destination: [0.0, 0.0, 10.0, 10.0],
                paint,
            }],
        );
        graphics.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "test:porterduff".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 100,
            height: 100,
            canvas_key: map_identity_key(&canvas),
        });
    }
    let snapshot = program.fw().view_snapshot();
    let Some(DexRuntimeCanvasOp::Bitmap { color_filter, .. }) =
        snapshot.runtime_canvas_frames[0].ops.first()
    else {
        panic!("expected recorded DexRuntimeCanvasOp::Bitmap");
    };
    assert_eq!(
        color_filter.as_ref().map(|cf| cf.blend_mode),
        Some(DexRuntimeCanvasBlendMode::Modulate)
    );

    let state_empty = program.allocate_filled_array("[I".to_owned(), Vec::new());
    let state_pressed =
        program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(0x0101_00a7)]);
    let states =
        program.allocate_filled_array("[[I".to_owned(), vec![state_pressed, state_empty.clone()]);
    let colors = program.allocate_filled_array(
        "[I".to_owned(),
        vec![
            DexValue::Int(0xffff_0000u32 as i32),
            DexValue::Int(0xff00_ff00u32 as i32),
        ],
    );
    let csl = program.allocate_object("Landroid/content/res/ColorStateList;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/content/res/ColorStateList;",
            "<init>",
            "V",
            vec!["[[I", "[I"],
            vec![csl.clone(), states, colors]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/content/res/ColorStateList;",
            "isStateful",
            "Z",
            vec![],
            vec![csl.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        invoke(
            "Landroid/content/res/ColorStateList;",
            "getDefaultColor",
            "I",
            vec![],
            vec![csl]
        ),
        Some(DexExecutionResult::Int(0xff00_ff00u32 as i32))
    );

    let inner = program.allocate_object("Landroid/graphics/drawable/ColorDrawable;".to_owned());
    let inset = program.allocate_object("Landroid/graphics/drawable/InsetDrawable;".to_owned());
    assert_eq!(
        invoke(
            "Landroid/graphics/drawable/InsetDrawable;",
            "<init>",
            "V",
            vec!["Landroid/graphics/drawable/Drawable;", "I", "I", "I", "I"],
            vec![
                inset.clone(),
                inner.clone(),
                DexValue::Int(4),
                DexValue::Int(8),
                DexValue::Int(4),
                DexValue::Int(8),
            ]
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        invoke(
            "Landroid/graphics/drawable/InsetDrawable;",
            "getDrawable",
            "Landroid/graphics/drawable/Drawable;",
            vec![],
            vec![inset]
        ),
        Some(DexExecutionResult::Value(inner))
    );

    let tv = program.allocate_object("Landroid/util/TypedValue;".to_owned());
    let data_field = DexFieldId {
        class_descriptor: "Landroid/util/TypedValue;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "data".to_owned(),
    };
    program.write_stored_instance_field(&tv, &data_field, DexValue::Int((16 << 8) | 1));
    let dm = program.allocate_object("Landroid/util/DisplayMetrics;".to_owned());
    program.write_stored_instance_field(
        &dm,
        &DexFieldId {
            class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
            type_descriptor: "F".to_owned(),
            name: "density".to_owned(),
        },
        DexValue::Float(2.0),
    );
    assert_eq!(
        invoke(
            "Landroid/util/TypedValue;",
            "getDimension",
            "F",
            vec!["Landroid/util/DisplayMetrics;"],
            vec![tv, dm]
        ),
        Some(DexExecutionResult::Value(DexValue::Float(32.0)))
    );
}

fn float_array_values(program: &DexProgram, array: &DexValue) -> Vec<f32> {
    program
        .array_to_vec(array)
        .expect("float array should exist")
        .into_iter()
        .map(|value| match value {
            DexValue::Float(value) => value,
            other => panic!("expected float element, got {other:?}"),
        })
        .collect()
}

#[test]
fn builtin_color_to_hsv_follows_skia_rgb_to_hsv() {
    // cite: skia SkColor.cpp#SkRGBToHSV
    // cite: frameworks-base Color.java#colorToHSV
    let program = DexProgram::new(Vec::new());
    let color_to_hsv = graphics_method("Landroid/graphics/Color;", "colorToHSV", "V", &["I", "[F"]);

    for (color, expected) in [
        (
            0xff33_6699_u32 as i32,
            [210.0_f32, 102.0_f32 / 153.0_f32, 153.0_f32 / 255.0_f32],
        ),
        (0xffff_0000_u32 as i32, [0.0, 1.0, 1.0]),
        (0xff80_8080_u32 as i32, [0.0, 0.0, 128.0_f32 / 255.0_f32]),
        (
            0xffff_0080_u32 as i32,
            [(-128.0_f32 / 255.0_f32 * 60.0_f32) + 360.0_f32, 1.0, 1.0],
        ),
    ] {
        let hsv = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(9.0); 3]);
        assert_eq!(
            program.invoke_method(
                &color_to_hsv,
                Some(&test_invocation(vec![DexValue::Int(color), hsv.clone()]))
            ),
            Some(DexExecutionResult::Void)
        );
        assert_eq!(float_array_values(&program, &hsv), expected);
    }
}

#[test]
fn builtin_color_to_hsv_rejects_short_and_null_arrays() {
    // cite: frameworks-base Color.java#RGBToHSV
    let program = DexProgram::new(Vec::new());
    let color_to_hsv = graphics_method("Landroid/graphics/Color;", "colorToHSV", "V", &["I", "[F"]);
    let short = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(0.0); 2]);

    let Some(DexExecutionResult::Throw(exception)) = program.invoke_method(
        &color_to_hsv,
        Some(&test_invocation(vec![DexValue::Int(-1), short])),
    ) else {
        panic!("short hsv array should throw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/RuntimeException;")
    );
    assert_eq!(
        program.read_stored_instance_field(
            &exception,
            &DexFieldId {
                class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
                name: "detailMessage".to_owned(),
            }
        ),
        Some(DexValue::String(std::rc::Rc::from(
            "3 components required for hsv"
        )))
    );
    let Some(DexExecutionResult::Throw(exception)) = program.invoke_method(
        &color_to_hsv,
        Some(&test_invocation(vec![DexValue::Int(-1), DexValue::Null])),
    ) else {
        panic!("null hsv array should throw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/NullPointerException;")
    );
}

fn drawable_get_padding_method(class_descriptor: &str) -> DexMethodId {
    graphics_method(
        class_descriptor,
        "getPadding",
        "Z",
        &["Landroid/graphics/Rect;"],
    )
}

fn rect_with_marker(program: &DexProgram) -> DexValue {
    let rect = program.allocate_object("Landroid/graphics/Rect;".to_owned());
    for name in ["left", "top", "right", "bottom"] {
        assert!(program.write_stored_instance_field(
            &rect,
            &rect_int_field(name),
            DexValue::Int(7)
        ));
    }
    rect
}

fn rect_edges(program: &DexProgram, rect: &DexValue) -> [Option<DexValue>; 4] {
    ["left", "top", "right", "bottom"]
        .map(|name| program.read_stored_instance_field(rect, &rect_int_field(name)))
}

#[test]
fn builtin_drawable_get_padding_base_class_zeroes_rect_and_returns_false() {
    // cite: frameworks-base Drawable.java#getPadding
    // cite: frameworks-base ColorDrawable.java#ColorDrawable
    let program = DexProgram::new(Vec::new());
    for class_descriptor in [
        "Landroid/graphics/drawable/ColorDrawable;",
        "Landroid/graphics/drawable/VectorDrawable;",
        "Landroid/graphics/drawable/GradientDrawable;",
    ] {
        let drawable = program.allocate_object(class_descriptor.to_owned());
        let rect = rect_with_marker(&program);
        let method = if class_descriptor.ends_with("GradientDrawable;") {
            drawable_get_padding_method(class_descriptor)
        } else {
            drawable_get_padding_method("Landroid/graphics/drawable/Drawable;")
        };
        assert_eq!(
            program.invoke_method(
                &method,
                Some(&test_invocation(vec![drawable, rect.clone()]))
            ),
            Some(DexExecutionResult::Int(0))
        );
        assert_eq!(
            rect_edges(&program, &rect),
            [0, 0, 0, 0].map(|v| Some(DexValue::Int(v)))
        );
    }
}

#[test]
fn builtin_drawable_get_padding_leaves_unresolved_and_layered_drawables_missing() {
    // cite: frameworks-base LayerDrawable.java#getPadding
    // cite: frameworks-base DrawableContainer.java#getPadding
    let program = DexProgram::new(Vec::new());
    let rect = rect_with_marker(&program);
    let unresolved = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/drawable/Drawable;:resource:2131230888",
    ));
    assert_eq!(
        program.invoke_method(
            &drawable_get_padding_method("Landroid/graphics/drawable/Drawable;"),
            Some(&test_invocation(vec![unresolved, rect.clone()]))
        ),
        None
    );
    for class_descriptor in [
        "Landroid/graphics/drawable/LayerDrawable;",
        "Landroid/graphics/drawable/StateListDrawable;",
    ] {
        let drawable = program.allocate_object(class_descriptor.to_owned());
        assert_eq!(
            program.invoke_method(
                &drawable_get_padding_method(class_descriptor),
                Some(&test_invocation(vec![drawable, rect.clone()]))
            ),
            None
        );
    }
    assert_eq!(
        rect_edges(&program, &rect),
        [7, 7, 7, 7].map(|v| Some(DexValue::Int(v)))
    );
}

#[test]
fn builtin_inset_drawable_get_padding_adds_insets_to_wrapped_padding() {
    // cite: frameworks-base InsetDrawable.java#getPadding
    // cite: frameworks-base DrawableWrapper.java#getPadding
    let program = DexProgram::new(Vec::new());
    let inner = program.allocate_object("Landroid/graphics/drawable/ColorDrawable;".to_owned());
    let inset = program.allocate_object("Landroid/graphics/drawable/InsetDrawable;".to_owned());
    assert_eq!(
        program.invoke_method(
            &graphics_method(
                "Landroid/graphics/drawable/InsetDrawable;",
                "<init>",
                "V",
                &["Landroid/graphics/drawable/Drawable;", "I", "I", "I", "I"],
            ),
            Some(&test_invocation(vec![
                inset.clone(),
                inner.clone(),
                DexValue::Int(1),
                DexValue::Int(2),
                DexValue::Int(3),
                DexValue::Int(4),
            ]))
        ),
        Some(DexExecutionResult::Void)
    );
    let rect = rect_with_marker(&program);
    assert_eq!(
        program.invoke_method(
            &drawable_get_padding_method("Landroid/graphics/drawable/InsetDrawable;"),
            Some(&test_invocation(vec![inset, rect.clone()]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        rect_edges(&program, &rect),
        [1, 2, 3, 4].map(|v| Some(DexValue::Int(v)))
    );

    let zero_inset =
        program.allocate_object("Landroid/graphics/drawable/InsetDrawable;".to_owned());
    program.invoke_method(
        &graphics_method(
            "Landroid/graphics/drawable/InsetDrawable;",
            "<init>",
            "V",
            &["Landroid/graphics/drawable/Drawable;", "I"],
        ),
        Some(&test_invocation(vec![
            zero_inset.clone(),
            inner,
            DexValue::Int(0),
        ])),
    );
    let rect = rect_with_marker(&program);
    assert_eq!(
        program.invoke_method(
            &drawable_get_padding_method("Landroid/graphics/drawable/InsetDrawable;"),
            Some(&test_invocation(vec![zero_inset, rect.clone()]))
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        rect_edges(&program, &rect),
        [0, 0, 0, 0].map(|v| Some(DexValue::Int(v)))
    );
}

#[test]
fn builtin_inset_drawable_get_padding_with_fractions_is_missing() {
    // cite: frameworks-base InsetDrawable.java#getInsets, InsetValue
    let program = DexProgram::new(Vec::new());
    let inner = program.allocate_object("Landroid/graphics/drawable/ColorDrawable;".to_owned());
    let inset = program.allocate_object("Landroid/graphics/drawable/InsetDrawable;".to_owned());
    program.invoke_method(
        &graphics_method(
            "Landroid/graphics/drawable/InsetDrawable;",
            "<init>",
            "V",
            &["Landroid/graphics/drawable/Drawable;", "F"],
        ),
        Some(&test_invocation(vec![
            inset.clone(),
            inner,
            DexValue::Float(0.25),
        ])),
    );
    let rect = rect_with_marker(&program);
    assert_eq!(
        program.invoke_method(
            &drawable_get_padding_method("Landroid/graphics/drawable/InsetDrawable;"),
            Some(&test_invocation(vec![inset, rect]))
        ),
        None
    );
}

#[test]
fn builtin_bitmap_drawable_get_padding_is_missing_for_nine_patch_chunks() {
    // cite: frameworks-base NinePatchDrawable.java#getPadding
    // cite: frameworks-base BitmapDrawable.java#BitmapDrawable
    let program = DexProgram::new(Vec::new());
    for (encoded, expected) in [
        (b"\x89PNG....npTc....".to_vec(), None),
        (
            b"\x89PNG....IDAT....".to_vec(),
            Some(DexExecutionResult::Int(0)),
        ),
    ] {
        let drawable =
            program.allocate_object("Landroid/graphics/drawable/BitmapDrawable;".to_owned());
        let bitmap = program.allocate_object("Landroid/graphics/Bitmap;".to_owned());
        assert!(program.write_stored_instance_field(
            &drawable,
            &bitmap_drawable_bitmap_field(),
            bitmap.clone()
        ));
        program
            .runtime
            .framework
            .graphics
            .borrow_mut()
            .bitmap_encoded_images
            .insert(map_identity_key(&bitmap), encoded);
        let rect = rect_with_marker(&program);
        assert_eq!(
            program.invoke_method(
                &drawable_get_padding_method("Landroid/graphics/drawable/BitmapDrawable;"),
                Some(&test_invocation(vec![drawable, rect]))
            ),
            expected
        );
    }
}

// cite: frameworks-base Canvas.java#clipRect
#[test]
fn builtin_canvas_clip_rect_without_op_records_an_intersect_clip() {
    let program = DexProgram::new(Vec::new());
    let canvas = DexValue::Object(DexObjectRef {
        id: 401,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Canvas;"),
    });
    let clip_rect = DexMethodId {
        class_descriptor: "Landroid/graphics/Canvas;".to_owned(),
        name: "clipRect".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "ZFFFF".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec!["F".to_owned(); 4],
        },
    };

    assert_eq!(
        program.invoke_method(
            &clip_rect,
            Some(&test_invocation(vec![
                canvas.clone(),
                DexValue::Float(0.0),
                DexValue::Float(10.0),
                DexValue::Float(20.0),
                DexValue::Float(30.0),
            ]))
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.runtime.framework.graphics.borrow().canvas_draw_ops[&map_identity_key(&canvas)],
        vec![CanvasDrawOp::ClipRect {
            left: 0.0,
            top: 10.0,
            right: 20.0,
            bottom: 30.0,
            op: DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Region$Op;.INTERSECT")),
        }]
    );
}

// cite: frameworks-base RenderNode.java#setClipToOutline, setOutline
// cite: frameworks-base Outline.java#setRoundRect
#[test]
fn view_snapshot_clips_a_render_node_to_its_round_rect_outline() {
    let program = DexProgram::new(Vec::new());
    let root_canvas = DexValue::Object(DexObjectRef {
        id: 501,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RecordingCanvas;"),
    });
    let render_node = DexValue::Object(DexObjectRef {
        id: 502,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/RenderNode;"),
    });
    let outline = DexValue::Object(DexObjectRef {
        id: 503,
        class_descriptor: std::rc::Rc::from("Landroid/graphics/Outline;"),
    });
    for (name, value) in [
        ("roundRectLeft", 0),
        ("roundRectTop", 0),
        ("roundRectRight", 420),
        ("roundRectBottom", 0),
    ] {
        assert!(program.write_stored_instance_field(
            &outline,
            &outline_field(name, &DexValue::Int(value)),
            DexValue::Int(value),
        ));
    }
    assert!(program.write_stored_instance_field(
        &render_node,
        &render_node_outline_field(),
        outline,
    ));
    assert!(program.write_stored_instance_field(
        &render_node,
        &render_node_clip_to_outline_field(),
        DexValue::Int(1),
    ));
    {
        let mut runtime = program.runtime.framework.graphics.borrow_mut();
        runtime
            .render_node_draw_ops
            .insert(map_identity_key(&render_node), Vec::new());
        runtime.canvas_draw_ops.insert(
            map_identity_key(&root_canvas),
            vec![CanvasDrawOp::RenderNode {
                render_node: render_node.clone(),
            }],
        );
        runtime.runtime_canvas_frames.push(RuntimeCanvasFrame {
            x: 0,
            y: 0,
            root_view_key: "object:root".to_owned(),
            class_descriptor: "Landroid/view/View;".to_owned(),
            width: 420,
            height: 760,
            canvas_key: map_identity_key(&root_canvas),
        });
    }

    let snapshot = program.fw().view_snapshot();
    let DexRuntimeCanvasOp::RenderNode { ops, .. } = &snapshot.runtime_canvas_frames[0].ops[0]
    else {
        panic!("the frame should start with the render node");
    };
    assert_eq!(
        ops,
        &vec![DexRuntimeCanvasOp::ClipRect {
            left: 0.0,
            top: 0.0,
            right: 420.0,
            bottom: 0.0,
            op: DexRuntimeCanvasClipOp::Intersect,
        }]
    );
}

// cite: frameworks-base Path.java#addRect, transform
#[test]
fn path_transform_turns_an_added_rect_into_transformed_lines() {
    let program = DexProgram::new(Vec::new());
    let path = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Path;:t"));
    let matrix = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Matrix;:t"));
    program
        .fw()
        .framework()
        .graphics
        .borrow_mut()
        .path_ops
        .insert(
            map_identity_key(&path),
            vec![PathOp::Rect {
                left: 1.0,
                top: 2.0,
                right: 3.0,
                bottom: 4.0,
                clockwise: true,
            }],
        );

    assert!(program
        .fw()
        .path_transform(&test_invocation(vec![path.clone(), matrix]))
        .is_some());

    assert_eq!(
        program.fw().framework().graphics.borrow().path_ops[&map_identity_key(&path)],
        vec![
            PathOp::MoveTo { x: 1.0, y: 2.0 },
            PathOp::LineTo { x: 3.0, y: 2.0 },
            PathOp::LineTo { x: 3.0, y: 4.0 },
            PathOp::LineTo { x: 1.0, y: 4.0 },
            PathOp::Close,
        ]
    );
}

// cite: frameworks-base Path.java#addPath, offset
#[test]
fn a_path_can_be_added_to_another_and_moved() {
    const PATH: &str = "Landroid/graphics/Path;";
    let program = DexProgram::new(Vec::new());
    let square = construct(&program, PATH, &[], &[]);
    let copy = construct(&program, PATH, &[], &[]);
    let add_square = "addRect(Landroid/graphics/RectF;Landroid/graphics/Path$Direction;)V";
    let square_arguments = [
        rectf(&program, [1.0, 2.0, 3.0, 4.0]),
        DexValue::Reference("Landroid/graphics/Path$Direction;.CW".into()),
    ];
    returned_void(on(&program, &square, add_square, &square_arguments));

    let mut added = vec![square.clone()];
    added.extend(floats(&[10.0, 20.0]));
    let add_path = "addPath(Landroid/graphics/Path;FF)V";
    returned_void(on(&program, &copy, add_path, &added));
    returned_void(on(&program, &copy, "offset(FF)V", &floats(&[0.5, 0.0])));

    let rect_of = |path: &DexValue| {
        let ops = &program.fw().framework().graphics.borrow().path_ops;
        match ops[&map_identity_key(path)][..] {
            [PathOp::Rect {
                left,
                top,
                right,
                bottom,
                ..
            }] => [left, top, right, bottom],
            ref other => panic!("unexpected path: {other:?}"),
        }
    };
    assert_eq!(rect_of(&copy), [11.5, 22.0, 13.5, 24.0]);
    assert_eq!(rect_of(&square), [1.0, 2.0, 3.0, 4.0]);
}

fn returned_void(result: Option<DexExecutionResult>) {
    assert_eq!(result, Some(DexExecutionResult::Void));
}

const MATRIX: &str = "Landroid/graphics/Matrix;";
const CANVAS: &str = "Landroid/graphics/Canvas;";
const PAINT: &str = "Landroid/graphics/Paint;";
const RECTF: &str = "Landroid/graphics/RectF;";

fn floats(values: &[f32]) -> Vec<DexValue> {
    values.iter().copied().map(DexValue::Float).collect()
}

fn float_array(program: &DexProgram, values: &[f32]) -> DexValue {
    program
        .fw()
        .allocate_filled_array("[F".to_owned(), floats(values))
}

fn rectf(program: &DexProgram, edges: [f32; 4]) -> DexValue {
    construct(program, RECTF, &["F"; 4], &floats(&edges))
}

fn canvas_on_bitmap(program: &DexProgram, width: i32, height: i32) -> DexValue {
    let bitmap = program.allocate_object("Landroid/graphics/Bitmap;".to_owned());
    for (name, value) in [("width", width), ("height", height)] {
        program.write_stored_instance_field(&bitmap, &bitmap_int_field(name), DexValue::Int(value));
    }
    construct(program, CANVAS, &["Landroid/graphics/Bitmap;"], &[bitmap])
}

fn projected_ops(program: &DexProgram, canvas: &DexValue) -> Vec<DexRuntimeCanvasOp> {
    let mut graphics = program.runtime.framework.graphics.borrow_mut();
    graphics.runtime_canvas_frames = vec![RuntimeCanvasFrame {
        x: 0,
        y: 0,
        root_view_key: "object:root".to_owned(),
        class_descriptor: "Landroid/view/View;".to_owned(),
        width: 100,
        height: 100,
        canvas_key: map_identity_key(canvas),
    }];
    drop(graphics);
    program.fw().view_snapshot().runtime_canvas_frames[0]
        .ops
        .clone()
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (actual_value, expected_value) in actual.iter().zip(expected) {
        assert!(
            (actual_value - expected_value).abs() < 0.001,
            "{actual:?} is not {expected:?}"
        );
    }
}

// cite: frameworks-base Matrix.java#preTranslate, postTranslate, postScale, setScale, setRotate, preConcat, invert
#[test]
fn matrix_operations_multiply_in_the_documented_order() {
    let program = DexProgram::new(Vec::new());
    let matrix = construct(&program, MATRIX, &[], &[]);
    let values = |matrix: &DexValue| program.fw().matrix_values(matrix);
    let truth = Some(DexExecutionResult::Int(1));

    on(&program, &matrix, "setScale(FF)V", &floats(&[2.0, 3.0]));
    assert_eq!(
        on(&program, &matrix, "preTranslate(FF)Z", &floats(&[5.0, 7.0])),
        truth
    );
    assert_close(
        &values(&matrix),
        &[2.0, 0.0, 10.0, 0.0, 3.0, 21.0, 0.0, 0.0, 1.0],
    );
    on(
        &program,
        &matrix,
        "postTranslate(FF)Z",
        &floats(&[1.0, 1.0]),
    );
    on(&program, &matrix, "postScale(FF)Z", &floats(&[2.0, 2.0]));
    assert_close(
        &values(&matrix),
        &[4.0, 0.0, 22.0, 0.0, 6.0, 44.0, 0.0, 0.0, 1.0],
    );

    let copy = construct(&program, MATRIX, &[MATRIX], &[matrix.clone()]);
    let inverse = construct(&program, MATRIX, &[], &[]);
    let invert = "invert(Landroid/graphics/Matrix;)Z";
    assert_eq!(on(&program, &matrix, invert, &[inverse.clone()]), truth);
    on(
        &program,
        &copy,
        "preConcat(Landroid/graphics/Matrix;)Z",
        &[inverse.clone()],
    );
    assert_eq!(on(&program, &copy, "isIdentity()Z", &[]), truth);

    let kept = values(&inverse);
    on(&program, &matrix, "setScale(FF)V", &floats(&[0.0, 0.0]));
    assert_eq!(
        on(&program, &matrix, invert, &[inverse.clone()]),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(values(&inverse), kept);

    let around = floats(&[2.0, 2.0, 10.0, 20.0]);
    on(&program, &matrix, "setScale(FFFF)V", &around);
    let points = float_array(&program, &[10.0, 20.0, 11.0, 21.0]);
    on(&program, &matrix, "mapPoints([F)V", &[points.clone()]);
    assert_eq!(
        program.fw().array_to_vec(&points),
        Some(floats(&[10.0, 20.0, 12.0, 22.0]))
    );
    let vector = float_array(&program, &[1.0, 1.0]);
    on(&program, &matrix, "mapVectors([F)V", &[vector.clone()]);
    assert_eq!(
        program.fw().array_to_vec(&vector),
        Some(floats(&[2.0, 2.0]))
    );
}

// cite: frameworks-base Matrix.java#mapRect
#[test]
fn matrix_map_rect_reports_whether_the_result_is_still_a_rect() {
    let program = DexProgram::new(Vec::new());
    let matrix = construct(&program, MATRIX, &[], &[]);
    let rect = rectf(&program, [0.0, 0.0, 10.0, 20.0]);
    let map_rect = "mapRect(Landroid/graphics/RectF;)Z";

    on(&program, &matrix, "setRotate(F)V", &floats(&[90.0]));
    assert_eq!(
        on(&program, &matrix, map_rect, &[rect.clone()]),
        Some(DexExecutionResult::Int(1))
    );
    assert_close(
        &program.fw().rect_edges(&rect).unwrap(),
        &[-20.0, 0.0, 0.0, 10.0],
    );
    on(&program, &matrix, "postRotate(F)Z", &floats(&[45.0]));
    assert_eq!(
        on(&program, &matrix, map_rect, &[rect]),
        Some(DexExecutionResult::Int(0))
    );
}

// cite: frameworks-base Canvas.java#getMatrix, setMatrix, scale, skew, save, restore
#[test]
fn canvas_matrix_follows_the_recorded_transforms_and_can_be_replaced() {
    let program = DexProgram::new(Vec::new());
    let canvas = canvas_on_bitmap(&program, 100, 50);
    let current = || {
        let matrix = construct(&program, MATRIX, &[], &[]);
        on(
            &program,
            &canvas,
            "getMatrix(Landroid/graphics/Matrix;)V",
            &[matrix.clone()],
        );
        program.fw().matrix_values(&matrix)
    };

    on(&program, &canvas, "translate(FF)V", &floats(&[10.0, 20.0]));
    on(&program, &canvas, "save()I", &[]);
    let around = floats(&[2.0, 2.0, 5.0, 5.0]);
    on(&program, &canvas, "scale(FFFF)V", &around);
    assert_close(&current(), &[2.0, 0.0, 5.0, 0.0, 2.0, 15.0, 0.0, 0.0, 1.0]);
    let replacement = construct(&program, MATRIX, &[], &[]);
    on(
        &program,
        &replacement,
        "setTranslate(FF)V",
        &floats(&[3.0, 4.0]),
    );
    let set_matrix = "setMatrix(Landroid/graphics/Matrix;)V";
    on(&program, &canvas, set_matrix, &[replacement]);
    assert_close(&current(), &[1.0, 0.0, 3.0, 0.0, 1.0, 4.0, 0.0, 0.0, 1.0]);
    on(&program, &canvas, "skew(FF)V", &floats(&[0.5, 0.0]));
    assert_close(&current(), &[1.0, 0.5, 3.0, 0.0, 1.0, 4.0, 0.0, 0.0, 1.0]);
    on(&program, &canvas, "restore()V", &[]);
    on(&program, &canvas, set_matrix, &[DexValue::Null]);
    assert_close(&current(), &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
}

// cite: frameworks-base Canvas.java#clipRect, clipOutRect, quickReject
#[test]
fn canvas_quick_reject_and_clip_out_use_the_current_clip_and_matrix() {
    let program = DexProgram::new(Vec::new());
    let canvas = canvas_on_bitmap(&program, 100, 50);
    let quick_reject =
        |edges: [f32; 4]| on(&program, &canvas, "quickReject(FFFF)Z", &floats(&edges));
    let (yes, no) = (
        Some(DexExecutionResult::Int(1)),
        Some(DexExecutionResult::Int(0)),
    );

    assert_eq!(quick_reject([90.0, 0.0, 120.0, 10.0]), no);
    assert_eq!(quick_reject([110.0, 0.0, 120.0, 10.0]), yes);
    let half = [0, 0, 50, 50].map(DexValue::Int);
    assert_eq!(on(&program, &canvas, "clipRect(IIII)Z", &half), yes);
    assert_eq!(quick_reject([90.0, 0.0, 120.0, 10.0]), yes);
    on(&program, &canvas, "translate(FF)V", &floats(&[-80.0, 0.0]));
    assert_eq!(quick_reject([90.0, 0.0, 120.0, 10.0]), no);

    let clip_out = "clipOutRect(Landroid/graphics/RectF;)Z";
    let part = rectf(&program, [80.0, 0.0, 100.0, 50.0]);
    assert_eq!(on(&program, &canvas, clip_out, &[part]), yes);
    let everything = rectf(&program, [0.0, -10.0, 200.0, 200.0]);
    assert_eq!(on(&program, &canvas, clip_out, &[everything]), no);
}

// cite: frameworks-base BaseCanvas.java#drawArc, drawOval, drawLines, drawPoint, drawRect, drawColor, drawDoubleRoundRect
// cite: frameworks-base Paint.java#setShadowLayer, setStrokeWidth
#[test]
fn canvas_shapes_reach_the_surface_with_the_outline_and_shadow_of_their_paint() {
    let program = DexProgram::new(Vec::new());
    let canvas = canvas_on_bitmap(&program, 100, 100);
    let paint = construct(&program, PAINT, &[], &[]);
    let stroke = DexValue::Reference(std::rc::Rc::from("Landroid/graphics/Paint$Style;.STROKE"));
    on(
        &program,
        &paint,
        "setStyle(Landroid/graphics/Paint$Style;)V",
        &[stroke],
    );
    on(&program, &paint, "setStrokeWidth(F)V", &floats(&[4.0]));
    let mut shadow = floats(&[2.0, 1.0, 3.0]);
    shadow.push(DexValue::Int(0x8000_00ffu32 as i32));
    on(&program, &paint, "setShadowLayer(FFFI)V", &shadow);

    let oval = rectf(&program, [10.0, 20.0, 30.0, 40.0]);
    let draw = |signature: &str, arguments: Vec<DexValue>| {
        assert_eq!(
            on(&program, &canvas, signature, &arguments),
            Some(DexExecutionResult::Void),
            "{signature}"
        );
    };
    draw(
        "drawArc(Landroid/graphics/RectF;FFZLandroid/graphics/Paint;)V",
        vec![
            oval.clone(),
            DexValue::Float(90.0),
            DexValue::Float(180.0),
            DexValue::Int(1),
            paint.clone(),
        ],
    );
    draw(
        "drawOval(Landroid/graphics/RectF;Landroid/graphics/Paint;)V",
        vec![oval.clone(), paint.clone()],
    );
    draw(
        "drawRect(Landroid/graphics/RectF;Landroid/graphics/Paint;)V",
        vec![oval.clone(), paint.clone()],
    );
    draw(
        "drawLines([FIILandroid/graphics/Paint;)V",
        vec![
            float_array(&program, &[9.0, 9.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
            DexValue::Int(2),
            DexValue::Int(6),
            paint.clone(),
        ],
    );
    draw(
        "drawPoint(FFLandroid/graphics/Paint;)V",
        vec![DexValue::Float(1.0), DexValue::Float(2.0), paint.clone()],
    );

    let expected_paint = DexRuntimeCanvasPaint {
        style: DexRuntimeCanvasPaintStyle::Stroke,
        stroke_width: 4.0,
        shadow: Some(DexRuntimeCanvasShadow {
            radius: 2.0,
            dx: 1.0,
            dy: 3.0,
            color: 0x8000_00ff,
        }),
        ..DexRuntimeCanvasPaint::fill(0xff00_0000)
    };
    let arc = |start_angle, sweep_angle, use_center| DexRuntimeCanvasOp::Arc {
        left: 10.0,
        top: 20.0,
        right: 30.0,
        bottom: 40.0,
        start_angle,
        sweep_angle,
        use_center,
        paint: expected_paint,
    };
    assert_eq!(
        projected_ops(&program, &canvas),
        vec![
            arc(90.0, 180.0, true),
            arc(0.0, 360.0, false),
            DexRuntimeCanvasOp::Rect {
                left: 10.0,
                top: 20.0,
                right: 30.0,
                bottom: 40.0,
                paint: expected_paint,
            },
            DexRuntimeCanvasOp::Line {
                x1: 1.0,
                y1: 2.0,
                x2: 3.0,
                y2: 4.0,
                paint: expected_paint,
            },
            DexRuntimeCanvasOp::Points {
                points: vec![(1.0, 2.0)],
                paint: expected_paint,
            },
        ]
    );
}

// cite: frameworks-base BaseCanvas.java#drawColor, drawRGB, drawDoubleRoundRect
// cite: frameworks-base Canvas.java#saveLayerAlpha, checkValidSaveFlags
// cite: frameworks-base BlendMode.java#fromValue
#[test]
fn canvas_fills_layers_and_rings_reach_the_surface() {
    let program = DexProgram::new(Vec::new());
    let canvas = canvas_on_bitmap(&program, 100, 100);
    let paint = construct(&program, PAINT, &[], &[]);
    let multiply = DexValue::Reference(std::rc::Rc::from(
        "Landroid/graphics/PorterDuff$Mode;.MULTIPLY",
    ));

    on(
        &program,
        &canvas,
        "drawColor(ILandroid/graphics/PorterDuff$Mode;)V",
        &[DexValue::Int(0x1122_3344), multiply],
    );
    on(
        &program,
        &canvas,
        "drawRGB(III)V",
        &[1, 2, 3].map(DexValue::Int),
    );
    assert_eq!(
        on(
            &program,
            &canvas,
            "saveLayerAlpha(Landroid/graphics/RectF;I)I",
            &[DexValue::Null, DexValue::Int(400)],
        ),
        Some(DexExecutionResult::Int(1))
    );
    let ring = [
        rectf(&program, [0.0, 0.0, 50.0, 50.0]),
        DexValue::Float(8.0),
        DexValue::Float(8.0),
        rectf(&program, [10.0, 10.0, 40.0, 40.0]),
        DexValue::Float(2.0),
        DexValue::Float(2.0),
        paint,
    ];
    on(
        &program,
        &canvas,
        "drawDoubleRoundRect(Landroid/graphics/RectF;FFLandroid/graphics/RectF;FFLandroid/graphics/Paint;)V",
        &ring,
    );

    let ops = projected_ops(&program, &canvas);
    assert_eq!(
        ops[..3],
        [
            DexRuntimeCanvasOp::FillClip {
                paint: DexRuntimeCanvasPaint {
                    blend_mode: DexRuntimeCanvasBlendMode::Modulate,
                    ..DexRuntimeCanvasPaint::fill(0x1122_3344)
                },
            },
            DexRuntimeCanvasOp::FillClip {
                paint: DexRuntimeCanvasPaint::fill(0xff01_0203),
            },
            DexRuntimeCanvasOp::SaveLayer {
                bounds: None,
                paint: DexRuntimeCanvasPaint::fill(0xff00_0000),
            },
        ]
    );
    let DexRuntimeCanvasOp::Path { ops: ring, .. } = &ops[3] else {
        panic!("the double round rect should be a path");
    };
    let turns = ring
        .iter()
        .map(|op| match op {
            DexRuntimeCanvasPathOp::RoundRect {
                left, clockwise, ..
            } => (*left, *clockwise),
            other => panic!("unexpected {other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(turns, [(0.0, true), (10.0, false)]);
}

// cite: frameworks-base BaseCanvas.java#drawBitmap
#[test]
fn canvas_keeps_the_rect_and_matrix_of_a_bitmap_as_they_were_when_it_was_drawn() {
    let program = DexProgram::new(Vec::new());
    let canvas = canvas_on_bitmap(&program, 100, 100);
    let bitmap = program.allocate_object("Landroid/graphics/Bitmap;".to_owned());
    for name in ["width", "height"] {
        program.write_stored_instance_field(&bitmap, &bitmap_int_field(name), DexValue::Int(8));
    }
    let destination = rectf(&program, [1.0, 2.0, 3.0, 4.0]);
    let matrix = construct(&program, MATRIX, &[], &[]);
    on(&program, &matrix, "setTranslate(FF)V", &floats(&[6.0, 7.0]));

    on(
        &program,
        &canvas,
        "drawBitmap(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/RectF;Landroid/graphics/Paint;)V",
        &[bitmap.clone(), DexValue::Null, destination.clone(), DexValue::Null],
    );
    on(
        &program,
        &canvas,
        "drawBitmap(Landroid/graphics/Bitmap;Landroid/graphics/Matrix;Landroid/graphics/Paint;)V",
        &[bitmap.clone(), matrix.clone(), DexValue::Null],
    );
    on(&program, &destination, "set(FFFF)V", &floats(&[9.0; 4]));
    on(&program, &matrix, "reset()V", &[]);

    let drawn_at = |destination| CanvasDrawOp::Bitmap {
        bitmap: bitmap.clone(),
        source: None,
        destination,
        paint: DexValue::Null,
    };
    assert_eq!(
        program.runtime.framework.graphics.borrow().canvas_draw_ops[&map_identity_key(&canvas)],
        vec![
            drawn_at([1.0, 2.0, 3.0, 4.0]),
            CanvasDrawOp::Save,
            CanvasDrawOp::ConcatMatrix {
                values: [1.0, 0.0, 6.0, 0.0, 1.0, 7.0, 0.0, 0.0, 1.0],
            },
            drawn_at([0.0, 0.0, 8.0, 8.0]),
            CanvasDrawOp::Restore,
        ]
    );
}

// cite: frameworks-base Canvas.java#Canvas
#[test]
fn drawing_on_a_bitmaps_canvas_reaches_its_pixels() {
    let program = DexProgram::new(Vec::new());
    let bitmap = program.allocate_object("Landroid/graphics/Bitmap;".to_owned());
    for name in ["width", "height"] {
        program.write_stored_instance_field(&bitmap, &bitmap_int_field(name), DexValue::Int(8));
    }
    let new_canvas = || {
        construct(
            &program,
            CANVAS,
            &["Landroid/graphics/Bitmap;"],
            std::slice::from_ref(&bitmap),
        )
    };
    let paint = construct(&program, PAINT, &[], &[]);
    let blue = 0xff33_6699_u32 as i32;
    on(&program, &paint, "setColor(I)V", &[DexValue::Int(blue)]);
    let fill = |canvas: &DexValue, left: f32, right: f32| {
        let mut arguments = floats(&[left, 0.0, right, 8.0]);
        arguments.push(paint.clone());
        on(
            &program,
            canvas,
            "drawRect(FFFFLandroid/graphics/Paint;)V",
            &arguments,
        )
    };
    let pixel = |x: i32| {
        on(
            &program,
            &bitmap,
            "getPixel(II)I",
            &[DexValue::Int(x), DexValue::Int(4)],
        )
    };
    let color = |value: i32| Some(DexExecutionResult::Int(value));

    let first = new_canvas();
    fill(&first, 0.0, 2.0);
    assert_eq!(pixel(1), color(blue));
    assert_eq!(pixel(5), color(0));

    let red = 0xffff_0000_u32 as i32;
    on(
        &program,
        &bitmap,
        "setPixel(III)V",
        &[DexValue::Int(1), DexValue::Int(4), DexValue::Int(red)],
    );
    fill(&first, 4.0, 6.0);
    assert_eq!(pixel(1), color(red));
    assert_eq!(pixel(5), color(blue));

    fill(&first, 2.0, 4.0);
    let second = new_canvas();
    fill(&second, 6.0, 8.0);
    assert_eq!(pixel(3), color(blue));
    assert_eq!(pixel(7), color(blue));
}

// cite: frameworks-base BaseCanvas.java#drawText, drawTextRun, drawPosText
#[test]
fn canvas_text_ranges_draw_the_named_characters_and_reject_ranges_outside_the_text() {
    let program = DexProgram::new(Vec::new());
    let canvas = canvas_on_bitmap(&program, 100, 100);
    let paint = construct(&program, PAINT, &[], &[]);
    on(
        &program,
        &paint,
        "setUnderlineText(Z)V",
        &[DexValue::Int(1)],
    );
    let chars = program.fw().allocate_filled_array(
        "[C".to_owned(),
        "abcdef".chars().map(|c| DexValue::Int(c as i32)).collect(),
    );
    let of_chars = |start: i32, count: i32| {
        let mut arguments = vec![chars.clone(), DexValue::Int(start), DexValue::Int(count)];
        arguments.extend(floats(&[5.0, 6.0]));
        arguments.push(paint.clone());
        let signature = "drawText([CIIFFLandroid/graphics/Paint;)V";
        on(&program, &canvas, signature, &arguments)
    };
    assert_eq!(of_chars(1, 3), Some(DexExecutionResult::Void));
    assert_eq!(
        thrown_class(of_chars(4, 3)),
        "Ljava/lang/IndexOutOfBoundsException;"
    );
    let run = |is_rtl: i32| {
        let mut arguments = vec![string_value("abcdef")];
        arguments.extend([2, 4, 0, 6].map(DexValue::Int));
        arguments.extend(floats(&[7.0, 8.0]));
        arguments.extend([DexValue::Int(is_rtl), paint.clone()]);
        let signature = "drawTextRun(Ljava/lang/CharSequence;IIIIFFZLandroid/graphics/Paint;)V";
        on(&program, &canvas, signature, &arguments)
    };
    assert_eq!(run(0), Some(DexExecutionResult::Void));
    assert_eq!(run(1), None);
    on(
        &program,
        &canvas,
        "drawPosText(Ljava/lang/String;[FLandroid/graphics/Paint;)V",
        &[
            string_value("hi"),
            float_array(&program, &[1.0, 2.0, 3.0, 4.0]),
            paint.clone(),
        ],
    );

    let drawn = projected_ops(&program, &canvas)
        .into_iter()
        .map(|op| match op {
            DexRuntimeCanvasOp::Text {
                text,
                x,
                y,
                underline,
                ..
            } => (text, x, y, underline),
            other => panic!("unexpected {other:?}"),
        })
        .collect::<Vec<_>>();
    let expected = [
        ("bcd", 5.0, 6.0),
        ("cd", 7.0, 8.0),
        ("h", 1.0, 2.0),
        ("i", 3.0, 4.0),
    ]
    .map(|(text, x, y)| (text.to_owned(), x, y, true));
    assert_eq!(drawn, expected);
}

// cite: frameworks-base Paint.java#set, reset, setUnderlineText, setFontFeatureSettings, setTextLocales, setXfermode
#[test]
fn paint_set_and_reset_replace_every_setting() {
    let program = DexProgram::new(Vec::new());
    let source = construct(&program, PAINT, &[], &[]);
    let target = construct(&program, PAINT, &[], &[]);
    let flags = |paint: &DexValue| on(&program, paint, "getFlags()I", &[]);
    let default_flags = flags(&source);
    assert_eq!(default_flags, Some(DexExecutionResult::Int(0x503)));

    on(
        &program,
        &source,
        "setStrikeThruText(Z)V",
        &[DexValue::Int(1)],
    );
    on(&program, &source, "setAntiAlias(Z)V", &[DexValue::Int(0)]);
    let set_features = "setFontFeatureSettings(Ljava/lang/String;)V";
    on(&program, &source, set_features, &[string_value("tnum")]);
    let locales = call_static(
        &program,
        "Landroid/os/LocaleList;",
        "forLanguageTags",
        &["Ljava/lang/String;"],
        "Landroid/os/LocaleList;",
        &[string_value("nb-NO,en-US")],
    );
    let set_locales = "setTextLocales(Landroid/os/LocaleList;)V";
    on(&program, &source, set_locales, &[locales.clone()]);
    let clear = construct(
        &program,
        "Landroid/graphics/PorterDuffXfermode;",
        &["Landroid/graphics/PorterDuff$Mode;"],
        &[DexValue::Reference(std::rc::Rc::from(
            "Landroid/graphics/PorterDuff$Mode;.CLEAR",
        ))],
    );
    on(
        &program,
        &source,
        "setXfermode(Landroid/graphics/Xfermode;)Landroid/graphics/Xfermode;",
        &[clear],
    );
    on(
        &program,
        &target,
        "set(Landroid/graphics/Paint;)V",
        &[source.clone()],
    );

    assert_eq!(flags(&target), Some(DexExecutionResult::Int(0x512)));
    let features = |paint: &DexValue| {
        on(
            &program,
            paint,
            "getFontFeatureSettings()Ljava/lang/String;",
            &[],
        )
    };
    assert_eq!(features(&target), string_outcome("tnum"));
    let get_locales = "getTextLocales()Landroid/os/LocaleList;";
    assert_eq!(
        on(&program, &target, get_locales, &[]),
        Some(DexExecutionResult::Value(locales))
    );
    let language = call(
        &program,
        &call(
            &program,
            &target,
            "getTextLocale",
            &[],
            "Ljava/util/Locale;",
            &[],
        ),
        "toLanguageTag",
        &[],
        "Ljava/lang/String;",
        &[],
    );
    assert_eq!(language, string_value("nb-NO"));
    let canvas = canvas_on_bitmap(&program, 10, 10);
    let draw_paint = "drawPaint(Landroid/graphics/Paint;)V";
    on(&program, &canvas, draw_paint, &[target.clone()]);

    on(&program, &target, "reset()V", &[]);
    assert_eq!(flags(&target), default_flags);
    assert_eq!(
        features(&target),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    on(&program, &canvas, draw_paint, &[target.clone()]);
    assert_eq!(
        projected_ops(&program, &canvas),
        [
            DexRuntimeCanvasBlendMode::Clear,
            DexRuntimeCanvasBlendMode::SrcOver
        ]
        .map(|blend_mode| DexRuntimeCanvasOp::FillClip {
            paint: DexRuntimeCanvasPaint {
                blend_mode,
                ..DexRuntimeCanvasPaint::fill(0xff00_0000)
            },
        })
    );
    assert_eq!(
        thrown_class(on(&program, &target, set_locales, &[DexValue::Null])),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: frameworks-base Paint.java#getFontMetricsInt, ascent, FontMetricsInt
#[test]
fn paint_font_metrics_int_agrees_with_the_float_metrics() {
    let program = DexProgram::new(Vec::new());
    let paint = construct(&program, PAINT, &[], &[]);
    on(&program, &paint, "setTextSize(F)V", &floats(&[40.0]));
    let metrics = call(
        &program,
        &paint,
        "getFontMetricsInt",
        &[],
        "Landroid/graphics/Paint$FontMetricsInt;",
        &[],
    );
    let read = |name: &str| match program
        .read_stored_instance_field(&metrics, &paint_font_metrics_int_field(name))
    {
        Some(DexValue::Int(value)) => value,
        other => panic!("{name} is {other:?}"),
    };
    let Some(DexExecutionResult::Value(DexValue::Float(ascent))) =
        on(&program, &paint, "ascent()F", &[])
    else {
        panic!("ascent should be a number");
    };
    assert!((ascent - read("ascent") as f32).abs() <= 0.5);
    assert!(read("top") <= read("ascent") && read("bottom") >= read("descent"));
    assert_eq!(
        on(
            &program,
            &paint,
            "getFontMetricsInt(Landroid/graphics/Paint$FontMetricsInt;)I",
            &[DexValue::Null],
        ),
        Some(DexExecutionResult::Int(
            read("descent") - read("ascent") + read("leading")
        ))
    );
}
