use std::rc::Rc;

use super::super::*;
use super::helpers::*;

fn contract_method(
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
            parameters: parameters.iter().map(|p| (*p).to_owned()).collect(),
        },
    }
}

#[test]
fn vector_linked_list_and_byte_array_input_stream_follow_libcore_contracts() {
    // cite: libcore Vector.java#Vector, add, size, copyInto, elementAt
    // cite: libcore LinkedList.java#LinkedList, add, addFirst, removeFirst, clear, size
    // cite: libcore ByteArrayInputStream.java#ByteArrayInputStream, read, available, mark, reset
    let program = DexProgram::new(Vec::new());

    let vec_obj = program.allocate_object("Ljava/util/Vector;".to_owned());
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/Vector;", "<init>", "V", &[]),
            Some(&test_invocation(vec![vec_obj.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/Vector;", "add", "Z", &["Ljava/lang/Object;"]),
            Some(&test_invocation(vec![
                vec_obj.clone(),
                DexValue::String(Rc::from("alpha")),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/Vector;", "add", "Z", &["Ljava/lang/Object;"]),
            Some(&test_invocation(vec![
                vec_obj.clone(),
                DexValue::String(Rc::from("beta")),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/Vector;", "size", "I", &[]),
            Some(&test_invocation(vec![vec_obj.clone()])),
        ),
        Some(DexExecutionResult::Int(2))
    );
    let dst = program.allocate_filled_array(
        "[Ljava/lang/Object;".to_owned(),
        vec![DexValue::Null, DexValue::Null],
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/util/Vector;",
                "copyInto",
                "V",
                &["[Ljava/lang/Object;"],
            ),
            Some(&test_invocation(vec![vec_obj.clone(), dst.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        program.fw().array_get(&dst, 0),
        Some(DexValue::String(Rc::from("alpha")))
    );
    assert_eq!(
        program.fw().array_get(&dst, 1),
        Some(DexValue::String(Rc::from("beta")))
    );

    let list_obj = program.allocate_object("Ljava/util/LinkedList;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/util/LinkedList;", "<init>", "V", &[]),
        Some(&test_invocation(vec![list_obj.clone()])),
    );
    program.invoke_method(
        &contract_method(
            "Ljava/util/LinkedList;",
            "add",
            "Z",
            &["Ljava/lang/Object;"],
        ),
        Some(&test_invocation(vec![
            list_obj.clone(),
            DexValue::String(Rc::from("second")),
        ])),
    );
    program.invoke_method(
        &contract_method(
            "Ljava/util/LinkedList;",
            "addFirst",
            "V",
            &["Ljava/lang/Object;"],
        ),
        Some(&test_invocation(vec![
            list_obj.clone(),
            DexValue::String(Rc::from("first")),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/util/LinkedList;",
                "removeFirst",
                "Ljava/lang/Object;",
                &[]
            ),
            Some(&test_invocation(vec![list_obj.clone()])),
        ),
        Some(DexExecutionResult::Value(DexValue::String(Rc::from(
            "first"
        ))))
    );
    program.invoke_method(
        &contract_method("Ljava/util/LinkedList;", "clear", "V", &[]),
        Some(&test_invocation(vec![list_obj.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/LinkedList;", "size", "I", &[]),
            Some(&test_invocation(vec![list_obj])),
        ),
        Some(DexExecutionResult::Int(0))
    );

    let raw_bytes = program.allocate_filled_array(
        "[B".to_owned(),
        vec![DexValue::Int(10), DexValue::Int(20), DexValue::Int(30)],
    );
    let bais = program.allocate_object("Ljava/io/ByteArrayInputStream;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/io/ByteArrayInputStream;", "<init>", "V", &["[B"]),
        Some(&test_invocation(vec![bais.clone(), raw_bytes])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/io/ByteArrayInputStream;", "available", "I", &[]),
            Some(&test_invocation(vec![bais.clone()])),
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/io/ByteArrayInputStream;", "read", "I", &[]),
            Some(&test_invocation(vec![bais.clone()])),
        ),
        Some(DexExecutionResult::Int(10))
    );
    program.invoke_method(
        &contract_method("Ljava/io/ByteArrayInputStream;", "mark", "V", &["I"]),
        Some(&test_invocation(vec![bais.clone(), DexValue::Int(0)])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/io/ByteArrayInputStream;", "read", "I", &[]),
            Some(&test_invocation(vec![bais.clone()])),
        ),
        Some(DexExecutionResult::Int(20))
    );
    program.invoke_method(
        &contract_method("Ljava/io/ByteArrayInputStream;", "reset", "V", &[]),
        Some(&test_invocation(vec![bais.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/io/ByteArrayInputStream;", "read", "I", &[]),
            Some(&test_invocation(vec![bais])),
        ),
        Some(DexExecutionResult::Int(20))
    );
}

#[test]
fn nio_byte_buffer_and_typed_views_share_backing_memory_with_endianness() {
    // cite: libcore ByteBuffer.java#allocateDirect, order, asFloatBuffer, asIntBuffer, asShortBuffer
    // cite: libcore ByteOrder.java#nativeOrder, LITTLE_ENDIAN, BIG_ENDIAN
    let program = DexProgram::new(Vec::new());

    let Some(DexExecutionResult::Value(bb)) = program.invoke_method(
        &contract_method(
            "Ljava/nio/ByteBuffer;",
            "allocateDirect",
            "Ljava/nio/ByteBuffer;",
            &["I"],
        ),
        Some(&test_invocation(vec![DexValue::Int(16)])),
    ) else {
        panic!("ByteBuffer.allocateDirect failed");
    };
    let Some(DexExecutionResult::Value(native_order)) = program.invoke_method(
        &contract_method(
            "Ljava/nio/ByteOrder;",
            "nativeOrder",
            "Ljava/nio/ByteOrder;",
            &[],
        ),
        Some(&test_invocation(Vec::new())),
    ) else {
        panic!("ByteOrder.nativeOrder failed");
    };
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/nio/ByteBuffer;",
                "order",
                "Ljava/nio/ByteBuffer;",
                &["Ljava/nio/ByteOrder;"],
            ),
            Some(&test_invocation(vec![bb.clone(), native_order])),
        ),
        Some(DexExecutionResult::Value(bb.clone()))
    );

    let Some(DexExecutionResult::Value(fb)) = program.invoke_method(
        &contract_method(
            "Ljava/nio/ByteBuffer;",
            "asFloatBuffer",
            "Ljava/nio/FloatBuffer;",
            &[],
        ),
        Some(&test_invocation(vec![bb.clone()])),
    ) else {
        panic!("ByteBuffer.asFloatBuffer failed");
    };
    let Some(DexExecutionResult::Value(ib)) = program.invoke_method(
        &contract_method(
            "Ljava/nio/ByteBuffer;",
            "asIntBuffer",
            "Ljava/nio/IntBuffer;",
            &[],
        ),
        Some(&test_invocation(vec![bb.clone()])),
    ) else {
        panic!("ByteBuffer.asIntBuffer failed");
    };

    program.invoke_method(
        &contract_method(
            "Ljava/nio/FloatBuffer;",
            "put",
            "Ljava/nio/FloatBuffer;",
            &["I", "F"],
        ),
        Some(&test_invocation(vec![
            fb.clone(),
            DexValue::Int(0),
            DexValue::Float(1.5),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/nio/FloatBuffer;", "get", "F", &["I"]),
            Some(&test_invocation(vec![fb, DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Value(DexValue::Float(1.5)))
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/nio/IntBuffer;", "get", "I", &["I"]),
            Some(&test_invocation(vec![ib, DexValue::Int(0)])),
        ),
        Some(DexExecutionResult::Int(1.5f32.to_bits() as i32))
    );
}

fn nio_call(
    program: &DexProgram,
    class_descriptor: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    program.invoke_method(
        &contract_method(class_descriptor, name, return_type, parameters),
        Some(&test_invocation(arguments)),
    )
}

fn nio_value(outcome: Option<DexExecutionResult>) -> DexValue {
    match outcome {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("expected a value, got {other:?}"),
    }
}

#[test]
fn nio_long_and_double_views_share_bytes_with_the_byte_order_of_their_byte_buffer() {
    // cite: libcore ByteBuffer.java#asLongBuffer, asDoubleBuffer, order
    // cite: libcore ByteBufferAsLongBuffer.java#put, order
    let program = DexProgram::new(Vec::new());
    let bb_class = "Ljava/nio/ByteBuffer;";
    for (order, first_byte) in [("LITTLE_ENDIAN", 0x08), ("BIG_ENDIAN", 0x01)] {
        let bb = nio_value(nio_call(
            &program,
            bb_class,
            "allocate",
            bb_class,
            &["I"],
            vec![DexValue::Int(16)],
        ));
        nio_call(
            &program,
            bb_class,
            "order",
            bb_class,
            &["Ljava/nio/ByteOrder;"],
            vec![
                bb.clone(),
                DexValue::Reference(Rc::from(format!("Ljava/nio/ByteOrder;:{order}"))),
            ],
        );
        let longs = nio_value(nio_call(
            &program,
            bb_class,
            "asLongBuffer",
            "Ljava/nio/LongBuffer;",
            &[],
            vec![bb.clone()],
        ));
        let doubles = nio_value(nio_call(
            &program,
            bb_class,
            "asDoubleBuffer",
            "Ljava/nio/DoubleBuffer;",
            &[],
            vec![bb.clone()],
        ));
        let value = 0x0102_0304_0506_0708_i64;
        nio_call(
            &program,
            "Ljava/nio/LongBuffer;",
            "put",
            "Ljava/nio/LongBuffer;",
            &["I", "J"],
            vec![
                longs.clone(),
                DexValue::Int(0),
                DexValue::Long(value),
                DexValue::Long(value),
            ],
        );
        let bits = 2.5f64.to_bits() as i64;
        nio_call(
            &program,
            "Ljava/nio/DoubleBuffer;",
            "put",
            "Ljava/nio/DoubleBuffer;",
            &["I", "D"],
            vec![
                doubles.clone(),
                DexValue::Int(1),
                DexValue::Long(bits),
                DexValue::Long(bits),
            ],
        );
        assert_eq!(
            nio_call(
                &program,
                bb_class,
                "get",
                "B",
                &["I"],
                vec![bb.clone(), DexValue::Int(0)]
            ),
            Some(DexExecutionResult::Int(first_byte))
        );
        assert_eq!(
            nio_call(
                &program,
                "Ljava/nio/DoubleBuffer;",
                "get",
                "D",
                &["I"],
                vec![doubles, DexValue::Int(1)]
            ),
            Some(DexExecutionResult::Value(DexValue::Long(bits)))
        );
        assert_eq!(
            nio_call(
                &program,
                bb_class,
                "getLong",
                "J",
                &["I"],
                vec![bb, DexValue::Int(0)]
            ),
            Some(DexExecutionResult::Value(DexValue::Long(value)))
        );
    }
}

#[test]
fn nio_typed_buffer_slice_shares_content_and_bulk_get_past_the_end_underflows() {
    // cite: libcore HeapLongBuffer.java#slice, get
    // cite: libcore HeapFloatBuffer.java#get
    let program = DexProgram::new(Vec::new());
    let long_class = "Ljava/nio/LongBuffer;";
    let array = program.allocate_filled_array(
        "[J".to_owned(),
        vec![DexValue::Long(1), DexValue::Long(2), DexValue::Long(3)],
    );
    let longs = nio_value(nio_call(
        &program,
        long_class,
        "wrap",
        long_class,
        &["[J"],
        vec![array.clone()],
    ));
    nio_call(
        &program,
        long_class,
        "position",
        long_class,
        &["I"],
        vec![longs.clone(), DexValue::Int(1)],
    );
    let slice = nio_value(nio_call(
        &program,
        long_class,
        "slice",
        long_class,
        &[],
        vec![longs.clone()],
    ));
    nio_call(
        &program,
        long_class,
        "put",
        long_class,
        &["I", "J"],
        vec![
            slice,
            DexValue::Int(0),
            DexValue::Long(9),
            DexValue::Long(9),
        ],
    );
    assert_eq!(
        nio_call(
            &program,
            long_class,
            "get",
            "J",
            &["I"],
            vec![longs.clone(), DexValue::Int(1)]
        ),
        Some(DexExecutionResult::Value(DexValue::Long(9)))
    );
    assert_eq!(program.fw().array_get(&array, 1), Some(DexValue::Long(9)));
    program.fw().array_set(&array, 2, DexValue::Long(7));
    assert_eq!(
        nio_call(
            &program,
            long_class,
            "get",
            "J",
            &["I"],
            vec![longs.clone(), DexValue::Int(2)]
        ),
        Some(DexExecutionResult::Value(DexValue::Long(7)))
    );
    let duplicate = nio_value(nio_call(
        &program,
        long_class,
        "duplicate",
        long_class,
        &[],
        vec![longs.clone()],
    ));
    nio_call(
        &program,
        long_class,
        "put",
        long_class,
        &["I", "J"],
        vec![
            duplicate,
            DexValue::Int(0),
            DexValue::Long(5),
            DexValue::Long(5),
        ],
    );
    assert_eq!(program.fw().array_get(&array, 0), Some(DexValue::Long(5)));
    assert_eq!(
        nio_call(
            &program,
            long_class,
            "array",
            "[J",
            &[],
            vec![longs.clone()]
        ),
        Some(DexExecutionResult::Value(array))
    );
    let too_long = program.allocate_filled_array("[J".to_owned(), vec![DexValue::Long(0); 3]);
    assert_eq!(
        thrown_class(nio_call(
            &program,
            long_class,
            "get",
            long_class,
            &["[J"],
            vec![longs, too_long]
        )),
        "Ljava/nio/BufferUnderflowException;"
    );

    let float_class = "Ljava/nio/FloatBuffer;";
    let floats = nio_value(nio_call(
        &program,
        float_class,
        "allocate",
        float_class,
        &["I"],
        vec![DexValue::Int(2)],
    ));
    for value in [1.5f32, -2.0] {
        nio_call(
            &program,
            float_class,
            "put",
            float_class,
            &["F"],
            vec![floats.clone(), DexValue::Float(value)],
        );
    }
    nio_call(
        &program,
        float_class,
        "flip",
        float_class,
        &[],
        vec![floats.clone()],
    );
    let out = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(0.0); 2]);
    nio_call(
        &program,
        float_class,
        "get",
        float_class,
        &["[F"],
        vec![floats, out.clone()],
    );
    assert_eq!(program.fw().array_get(&out, 0), Some(DexValue::Float(1.5)));
    assert_eq!(program.fw().array_get(&out, 1), Some(DexValue::Float(-2.0)));

    let size = 100_000;
    let big = program.allocate_filled_array("[J".to_owned(), vec![DexValue::Long(0); size]);
    let wide = nio_value(nio_call(
        &program,
        long_class,
        "wrap",
        long_class,
        &["[J"],
        vec![big.clone()],
    ));
    for index in 0..size {
        let value = DexValue::Long(index as i64);
        nio_call(
            &program,
            long_class,
            "put",
            long_class,
            &["I", "J"],
            vec![
                wide.clone(),
                DexValue::Int(index as i32),
                value.clone(),
                value,
            ],
        );
    }
    assert_eq!(
        program.fw().array_get(&big, size - 1),
        Some(DexValue::Long(size as i64 - 1))
    );
}

#[test]
fn nio_read_only_typed_buffer_refuses_writes() {
    // cite: libcore HeapLongBuffer.java#asReadOnlyBuffer, put, isReadOnly
    let program = DexProgram::new(Vec::new());
    let long_class = "Ljava/nio/LongBuffer;";
    let longs = nio_value(nio_call(
        &program,
        long_class,
        "allocate",
        long_class,
        &["I"],
        vec![DexValue::Int(2)],
    ));
    let read_only = nio_value(nio_call(
        &program,
        long_class,
        "asReadOnlyBuffer",
        long_class,
        &[],
        vec![longs.clone()],
    ));
    assert_eq!(
        nio_call(
            &program,
            "Ljava/nio/Buffer;",
            "isReadOnly",
            "Z",
            &[],
            vec![read_only.clone()]
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        nio_call(
            &program,
            "Ljava/nio/Buffer;",
            "isReadOnly",
            "Z",
            &[],
            vec![longs.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        nio_call(&program, long_class, "hasArray", "Z", &[], vec![longs]),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        nio_call(
            &program,
            long_class,
            "hasArray",
            "Z",
            &[],
            vec![read_only.clone()]
        ),
        Some(DexExecutionResult::Int(0))
    );
    assert_eq!(
        thrown_class(nio_call(
            &program,
            long_class,
            "array",
            "[J",
            &[],
            vec![read_only.clone()]
        )),
        "Ljava/nio/ReadOnlyBufferException;"
    );
    assert_eq!(
        thrown_class(nio_call(
            &program,
            long_class,
            "put",
            long_class,
            &["J"],
            vec![read_only, DexValue::Long(1), DexValue::Long(1)]
        )),
        "Ljava/nio/ReadOnlyBufferException;"
    );
}

#[test]
fn bitmap_factory_decode_stream_and_bitmap_get_pixels_decode_png_bytes() {
    // cite: frameworks-base BitmapFactory.java#decodeStream, Options
    // cite: frameworks-base Bitmap.java#getPixels, getWidth, getHeight
    let mut surface = skia_safe::surfaces::raster_n32_premul((2, 2)).expect("surface");
    let canvas = surface.canvas();
    let mut paint = skia_safe::Paint::default();
    paint.set_color(skia_safe::Color::from_argb(255, 255, 0, 0));
    canvas.draw_rect(skia_safe::Rect::from_xywh(0.0, 0.0, 1.0, 2.0), &paint);
    paint.set_color(skia_safe::Color::from_argb(255, 0, 0, 255));
    canvas.draw_rect(skia_safe::Rect::from_xywh(1.0, 0.0, 1.0, 2.0), &paint);
    let image = surface.image_snapshot();
    let png = image
        .encode(None, skia_safe::EncodedImageFormat::PNG, 100)
        .expect("png");
    let bytes: Vec<DexValue> = png
        .as_bytes()
        .iter()
        .map(|&b| DexValue::Int(i32::from(b as i8)))
        .collect();

    let program = DexProgram::new(Vec::new());
    let arr = program.allocate_filled_array("[B".to_owned(), bytes);

    let bais_bounds = program.allocate_object("Ljava/io/ByteArrayInputStream;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/io/ByteArrayInputStream;", "<init>", "V", &["[B"]),
        Some(&test_invocation(vec![bais_bounds.clone(), arr.clone()])),
    );
    let opts = program.allocate_object("Landroid/graphics/BitmapFactory$Options;".to_owned());
    program.fw().write_stored_instance_field(
        &opts,
        &DexFieldId {
            class_descriptor: "Landroid/graphics/BitmapFactory$Options;".to_owned(),
            name: "inJustDecodeBounds".to_owned(),
            type_descriptor: "Z".to_owned(),
        },
        DexValue::Int(1),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Landroid/graphics/BitmapFactory;",
                "decodeStream",
                "Landroid/graphics/Bitmap;",
                &[
                    "Ljava/io/InputStream;",
                    "Landroid/graphics/Rect;",
                    "Landroid/graphics/BitmapFactory$Options;",
                ],
            ),
            Some(&test_invocation(vec![
                bais_bounds,
                DexValue::Null,
                opts.clone(),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Null))
    );
    assert_eq!(
        program.fw().read_stored_instance_field(
            &opts,
            &DexFieldId {
                class_descriptor: "Landroid/graphics/BitmapFactory$Options;".to_owned(),
                name: "outWidth".to_owned(),
                type_descriptor: "I".to_owned(),
            },
        ),
        Some(DexValue::Int(2))
    );
    assert_eq!(
        program.fw().read_stored_instance_field(
            &opts,
            &DexFieldId {
                class_descriptor: "Landroid/graphics/BitmapFactory$Options;".to_owned(),
                name: "outHeight".to_owned(),
                type_descriptor: "I".to_owned(),
            },
        ),
        Some(DexValue::Int(2))
    );

    let bais_full = program.allocate_object("Ljava/io/ByteArrayInputStream;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/io/ByteArrayInputStream;", "<init>", "V", &["[B"]),
        Some(&test_invocation(vec![bais_full.clone(), arr])),
    );
    let Some(DexExecutionResult::Value(bitmap)) = program.invoke_method(
        &contract_method(
            "Landroid/graphics/BitmapFactory;",
            "decodeStream",
            "Landroid/graphics/Bitmap;",
            &["Ljava/io/InputStream;"],
        ),
        Some(&test_invocation(vec![bais_full])),
    ) else {
        panic!("BitmapFactory.decodeStream failed");
    };
    let pixels = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(0); 4]);
    program.invoke_method(
        &contract_method(
            "Landroid/graphics/Bitmap;",
            "getPixels",
            "V",
            &["[I", "I", "I", "I", "I", "I", "I"],
        ),
        Some(&test_invocation(vec![
            bitmap,
            pixels.clone(),
            DexValue::Int(0),
            DexValue::Int(2),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(2),
            DexValue::Int(2),
        ])),
    );
    assert_eq!(
        program.fw().array_get(&pixels, 0),
        Some(DexValue::Int(0xFFFF_0000u32 as i32))
    );
    assert_eq!(
        program.fw().array_get(&pixels, 1),
        Some(DexValue::Int(0xFF00_00FFu32 as i32))
    );
}

#[test]
fn android_opengl_matrix_operations_match_aosp_column_major_contract() {
    // cite: frameworks-base android_opengl_GLES20.cpp#glUniformMatrix4fv
    let program = DexProgram::new(Vec::new());

    let m = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(0.0); 16]);
    program.invoke_method(
        &contract_method("Landroid/opengl/Matrix;", "setIdentityM", "V", &["[F", "I"]),
        Some(&test_invocation(vec![m.clone(), DexValue::Int(0)])),
    );
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/Matrix;",
            "translateM",
            "V",
            &["[F", "I", "F", "F", "F"],
        ),
        Some(&test_invocation(vec![
            m.clone(),
            DexValue::Int(0),
            DexValue::Float(10.0),
            DexValue::Float(20.0),
            DexValue::Float(0.0),
        ])),
    );
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/Matrix;",
            "scaleM",
            "V",
            &["[F", "I", "F", "F", "F"],
        ),
        Some(&test_invocation(vec![
            m.clone(),
            DexValue::Int(0),
            DexValue::Float(2.0),
            DexValue::Float(4.0),
            DexValue::Float(1.0),
        ])),
    );
    assert_eq!(program.fw().array_get(&m, 0), Some(DexValue::Float(2.0)));
    assert_eq!(program.fw().array_get(&m, 5), Some(DexValue::Float(4.0)));
    assert_eq!(program.fw().array_get(&m, 12), Some(DexValue::Float(10.0)));
    assert_eq!(program.fw().array_get(&m, 13), Some(DexValue::Float(20.0)));

    let inv = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(0.0); 16]);
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Landroid/opengl/Matrix;",
                "invertM",
                "Z",
                &["[F", "I", "[F", "I"],
            ),
            Some(&test_invocation(vec![
                inv.clone(),
                DexValue::Int(0),
                m.clone(),
                DexValue::Int(0),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    let prod = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(0.0); 16]);
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/Matrix;",
            "multiplyMM",
            "V",
            &["[F", "I", "[F", "I", "[F", "I"],
        ),
        Some(&test_invocation(vec![
            prod.clone(),
            DexValue::Int(0),
            m,
            DexValue::Int(0),
            inv,
            DexValue::Int(0),
        ])),
    );
    for col in 0..4 {
        for row in 0..4 {
            let expected = if col == row { 1.0f32 } else { 0.0f32 };
            let Some(DexValue::Float(actual)) = program.fw().array_get(&prod, col * 4 + row) else {
                panic!("expected float");
            };
            assert!((actual - expected).abs() < 1e-5);
        }
    }

    let ortho = program.allocate_filled_array("[F".to_owned(), vec![DexValue::Float(0.0); 16]);
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/Matrix;",
            "orthoM",
            "V",
            &["[F", "I", "F", "F", "F", "F", "F", "F"],
        ),
        Some(&test_invocation(vec![
            ortho.clone(),
            DexValue::Int(0),
            DexValue::Float(0.0),
            DexValue::Float(288.0),
            DexValue::Float(512.0),
            DexValue::Float(0.0),
            DexValue::Float(-1.0),
            DexValue::Float(1.0),
        ])),
    );
    let Some(DexValue::Float(m0)) = program.fw().array_get(&ortho, 0) else {
        panic!("expected float");
    };
    let Some(DexValue::Float(m5)) = program.fw().array_get(&ortho, 5) else {
        panic!("expected float");
    };
    assert!((m0 - (2.0 / 288.0)).abs() < 1e-6);
    assert!((m5 - (-2.0 / 512.0)).abs() < 1e-6);
}

#[test]
fn reentrant_lock_condition_parks_background_thread_and_unparks_on_signal_all() {
    // cite: libcore ReentrantLock.java#newCondition, lock, unlock
    // cite: libcore AbstractQueuedSynchronizer.java#await, signalAll
    let program = DexProgram::new(Vec::new());
    let lock = construct(
        &program,
        "Ljava/util/concurrent/locks/ReentrantLock;",
        &[],
        &[],
    );
    let condition = call(
        &program,
        &lock,
        "newCondition",
        &[],
        "Ljava/util/concurrent/locks/Condition;",
        &[],
    );

    let bg_thread = program.allocate_object("Ljava/lang/Thread;".to_owned());
    let result = program.with_current_guest_thread(bg_thread.clone(), || {
        call(&program, &lock, "lock", &[], "V", &[]);
        program.invoke_method(
            &contract_method("Ljava/util/concurrent/locks/Condition;", "await", "V", &[]),
            Some(&test_invocation(vec![condition.clone()])),
        )
    });
    let Some(DexExecutionResult::Parked(execution)) = result else {
        panic!("await should park, got {result:?}");
    };
    assert!(program
        .runtime
        .store_parked_thread(&bg_thread, execution)
        .is_some());
    assert!(program.runtime.is_thread_parked(&bg_thread));

    call(&program, &lock, "lock", &[], "V", &[]);
    call(&program, &condition, "signalAll", &[], "V", &[]);
    call(&program, &lock, "unlock", &[], "V", &[]);
    assert!(!program.runtime.is_thread_parked(&bg_thread));
}

#[test]
fn hash_map_matches_constructed_byte_array_string_with_string_literal() {
    // cite: libcore String.java#String, hashCode, equals
    // cite: libcore HashMap.java#put, get
    let program = DexProgram::new(Vec::new());
    let bytes: Vec<DexValue> = b"u_mvp"
        .iter()
        .map(|&b| DexValue::Int(i32::from(b as i8)))
        .collect();
    let arr = program.allocate_filled_array("[B".to_owned(), bytes);
    let str_obj = program.allocate_object("Ljava/lang/String;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/lang/String;", "<init>", "V", &["[B", "I", "I"]),
        Some(&test_invocation(vec![
            str_obj.clone(),
            arr,
            DexValue::Int(0),
            DexValue::Int(5),
        ])),
    );

    let map = construct(&program, "Ljava/util/HashMap;", &[], &[]);
    program.invoke_method(
        &contract_method(
            "Ljava/util/HashMap;",
            "put",
            "Ljava/lang/Object;",
            &["Ljava/lang/Object;", "Ljava/lang/Object;"],
        ),
        Some(&test_invocation(vec![
            map.clone(),
            str_obj,
            DexValue::Reference(Rc::from("Ljava/lang/Integer;:7")),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/util/HashMap;",
                "get",
                "Ljava/lang/Object;",
                &["Ljava/lang/Object;"],
            ),
            Some(&test_invocation(vec![
                map,
                DexValue::String(Rc::from("u_mvp")),
            ])),
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
            "Ljava/lang/Integer;:7"
        ))))
    );
}

#[test]
fn gl_upload_reads_the_backing_array_of_a_heap_byte_buffer() {
    // cite: frameworks-base android_opengl_GLES20.cpp#android_glBufferData__IILjava_nio_Buffer_2I
    // cite: frameworks-base Bitmap.java#copyPixelsToBuffer
    let program = DexProgram::new(Vec::new());
    let bb_class = "Ljava/nio/ByteBuffer;";
    let gl_class = "Landroid/opengl/GLES20;";
    let bitmap_class = "Landroid/graphics/Bitmap;";
    let buffer = nio_value(nio_call(
        &program,
        bb_class,
        "allocate",
        bb_class,
        &["I"],
        vec![DexValue::Int(4)],
    ));
    let array = nio_value(nio_call(
        &program,
        bb_class,
        "array",
        "[B",
        &[],
        vec![buffer.clone()],
    ));
    let upload = |id: i32| {
        nio_call(
            &program,
            gl_class,
            "glBindBuffer",
            "V",
            &["I", "I"],
            vec![DexValue::Int(0x8892), DexValue::Int(id)],
        );
        nio_call(
            &program,
            gl_class,
            "glBufferData",
            "V",
            &["I", "I", "Ljava/nio/Buffer;", "I"],
            vec![
                DexValue::Int(0x8892),
                DexValue::Int(4),
                buffer.clone(),
                DexValue::Int(0x88E4),
            ],
        );
        program
            .runtime
            .framework
            .gles
            .borrow()
            .active_context()
            .buffers[&(id as u32)]
            .clone()
    };

    program.fw().array_set(&array, 1, DexValue::Int(7));
    assert_eq!(upload(1), [0, 7, 0, 0]);

    let bitmap = nio_value(nio_call(
        &program,
        bitmap_class,
        "createBitmap",
        bitmap_class,
        &["I", "I", "Landroid/graphics/Bitmap$Config;"],
        vec![
            DexValue::Int(1),
            DexValue::Int(1),
            DexValue::Reference(Rc::from("Landroid/graphics/Bitmap$Config;:ARGB_8888")),
        ],
    ));
    nio_call(
        &program,
        bitmap_class,
        "setPixel",
        "V",
        &["I", "I", "I"],
        vec![
            bitmap.clone(),
            DexValue::Int(0),
            DexValue::Int(0),
            DexValue::Int(0xFF11_2233_u32 as i32),
        ],
    );
    nio_call(
        &program,
        bitmap_class,
        "copyPixelsToBuffer",
        "V",
        &["Ljava/nio/Buffer;"],
        vec![bitmap, buffer.clone()],
    );
    nio_call(
        &program,
        "Ljava/nio/Buffer;",
        "rewind",
        "Ljava/nio/Buffer;",
        &[],
        vec![buffer.clone()],
    );
    assert_eq!(upload(2), [0x11, 0x22, 0x33, 0xFF]);
}

#[test]
fn gl_surface_view_egl10_and_gles20_clear_produces_rgba_runtime_canvas_frame() {
    // cite: cts GLSurfaceViewCtsActivity.java#GLSurfaceView, onResume, onPause
    // cite: frameworks-base com_google_android_gles_jni_EGLImpl.cpp#eglChooseConfig, eglGetConfigAttrib
    // cite: frameworks-base android_opengl_GLES20.cpp#glClearColor, glClear, glGetString
    let program = DexProgram::new(Vec::new());
    let gl_view = program.allocate_object("Landroid/opengl/GLSurfaceView;".to_owned());
    let ctx = program.allocate_object("Landroid/app/Activity;".to_owned());
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Landroid/opengl/GLSurfaceView;",
                "<init>",
                "V",
                &["Landroid/content/Context;"],
            ),
            Some(&test_invocation(vec![gl_view.clone(), ctx])),
        ),
        Some(DexExecutionResult::Void)
    );
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/GLSurfaceView;",
            "setEGLContextClientVersion",
            "V",
            &["I"],
        ),
        Some(&test_invocation(vec![gl_view.clone(), DexValue::Int(2)])),
    );
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/GLSurfaceView;",
            "setRenderMode",
            "V",
            &["I"],
        ),
        Some(&test_invocation(vec![gl_view.clone(), DexValue::Int(0)])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/opengl/GLSurfaceView;", "getRenderMode", "I", &[]),
            Some(&test_invocation(vec![gl_view.clone()])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    program.invoke_method(
        &contract_method("Landroid/opengl/GLSurfaceView;", "onResume", "V", &[]),
        Some(&test_invocation(vec![gl_view.clone()])),
    );

    let egl = program.allocate_object("Ljavax/microedition/khronos/egl/EGL10;".to_owned());
    let display = program.allocate_object("Ljavax/microedition/khronos/egl/EGLDisplay;".to_owned());
    let attrib_list = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(0x3038)]);
    let configs = program.allocate_filled_array(
        "[Ljavax/microedition/khronos/egl/EGLConfig;".to_owned(),
        vec![DexValue::Null],
    );
    let num_config = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(0)]);
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljavax/microedition/khronos/egl/EGL10;",
                "eglChooseConfig",
                "Z",
                &[
                    "Ljavax/microedition/khronos/egl/EGLDisplay;",
                    "[I",
                    "[Ljavax/microedition/khronos/egl/EGLConfig;",
                    "I",
                    "[I",
                ],
            ),
            Some(&test_invocation(vec![
                egl.clone(),
                display.clone(),
                attrib_list,
                configs.clone(),
                DexValue::Int(1),
                num_config.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.fw().array_get(&num_config, 0),
        Some(DexValue::Int(1))
    );
    let chosen_config = program.fw().array_get(&configs, 0).expect("config");
    let attr_out = program.allocate_filled_array("[I".to_owned(), vec![DexValue::Int(0)]);
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljavax/microedition/khronos/egl/EGL10;",
                "eglGetConfigAttrib",
                "Z",
                &[
                    "Ljavax/microedition/khronos/egl/EGLDisplay;",
                    "Ljavax/microedition/khronos/egl/EGLConfig;",
                    "I",
                    "[I",
                ],
            ),
            Some(&test_invocation(vec![
                egl.clone(),
                display.clone(),
                chosen_config.clone(),
                DexValue::Int(0x3024),
                attr_out.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(program.fw().array_get(&attr_out, 0), Some(DexValue::Int(8)));
    // cite: frameworks-base GLHelper.java#EGL_CONFIG_CAVEAT
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljavax/microedition/khronos/egl/EGL10;",
                "eglGetConfigAttrib",
                "Z",
                &[
                    "Ljavax/microedition/khronos/egl/EGLDisplay;",
                    "Ljavax/microedition/khronos/egl/EGLConfig;",
                    "I",
                    "[I",
                ],
            ),
            Some(&test_invocation(vec![
                egl,
                display,
                chosen_config,
                DexValue::Int(0x3027),
                attr_out.clone(),
            ])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.fw().array_get(&attr_out, 0),
        Some(DexValue::Int(0x3038))
    );

    let key = map_identity_key(&gl_view);
    {
        let mut gles = program.runtime.framework.gles.borrow_mut();
        gles.active_surface_key = Some(key.clone());
        gles.gl_surface_views
            .get_mut(&key)
            .expect("surface")
            .context
            .resize_framebuffer(2, 2);
    }
    program.invoke_method(
        &contract_method(
            "Landroid/opengl/GLES20;",
            "glClearColor",
            "V",
            &["F", "F", "F", "F"],
        ),
        Some(&test_invocation(vec![
            DexValue::Float(0.0),
            DexValue::Float(1.0),
            DexValue::Float(0.0),
            DexValue::Float(1.0),
        ])),
    );
    program.invoke_method(
        &contract_method("Landroid/opengl/GLES20;", "glClear", "V", &["I"]),
        Some(&test_invocation(vec![DexValue::Int(0x4000)])),
    );
    program.snapshot_gl_surface_framebuffer(&key);
    program
        .runtime
        .framework
        .gles
        .borrow_mut()
        .active_surface_key = None;

    let snapshot = program.fw().view_snapshot();
    assert_eq!(snapshot.runtime_canvas_frames.len(), 1);
    match &snapshot.runtime_canvas_frames[0].ops[0] {
        DexRuntimeCanvasOp::RgbaImage {
            width,
            height,
            rgba,
            ..
        } => {
            assert_eq!((*width, *height), (2, 2));
            assert_eq!(&rgba[0..4], &[0, 255, 0, 255]);
        }
        other => panic!("expected RgbaImage op, got {other:?}"),
    }
}

#[test]
fn sound_pool_load_assigns_monotonic_sound_ids() {
    let program = DexProgram::new(Vec::new());
    let pool = program.allocate_object("Landroid/media/SoundPool;".to_owned());
    program.invoke_method(
        &contract_method("Landroid/media/SoundPool;", "<init>", "V", &["I", "I", "I"]),
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(4),
            DexValue::Int(3),
            DexValue::Int(0),
        ])),
    );
    let afd = program.allocate_object("Landroid/content/res/AssetFileDescriptor;".to_owned());
    let id1 = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool;",
            "load",
            "I",
            &["Landroid/content/res/AssetFileDescriptor;", "I"],
        ),
        Some(&test_invocation(vec![
            pool.clone(),
            afd.clone(),
            DexValue::Int(1),
        ])),
    );
    let id2 = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool;",
            "load",
            "I",
            &["Landroid/content/res/AssetFileDescriptor;", "I"],
        ),
        Some(&test_invocation(vec![pool, afd, DexValue::Int(1)])),
    );
    assert_eq!(id1, Some(DexExecutionResult::Int(1)));
    assert_eq!(id2, Some(DexExecutionResult::Int(2)));
}

#[test]
fn data_output_stream_serializes_big_endian_bytes_into_byte_array_output_stream() {
    // cite: libcore DataOutputStream.java#writeBoolean, writeByte, writeShort, writeInt, writeLong, writeUTF, size
    // cite: libcore ByteArrayOutputStream.java#toByteArray, size
    let program = DexProgram::new(Vec::new());
    let baos = program.allocate_object("Ljava/io/ByteArrayOutputStream;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/io/ByteArrayOutputStream;", "<init>", "V", &[]),
        Some(&test_invocation(vec![baos.clone()])),
    );
    let dos = program.allocate_object("Ljava/io/DataOutputStream;".to_owned());
    program.invoke_method(
        &contract_method(
            "Ljava/io/DataOutputStream;",
            "<init>",
            "V",
            &["Ljava/io/OutputStream;"],
        ),
        Some(&test_invocation(vec![dos.clone(), baos.clone()])),
    );

    program.invoke_method(
        &contract_method("Ljava/io/DataOutputStream;", "writeBoolean", "V", &["Z"]),
        Some(&test_invocation(vec![dos.clone(), DexValue::Int(1)])),
    );
    program.invoke_method(
        &contract_method("Ljava/io/DataOutputStream;", "writeShort", "V", &["I"]),
        Some(&test_invocation(vec![dos.clone(), DexValue::Int(0x1234)])),
    );
    program.invoke_method(
        &contract_method("Ljava/io/DataOutputStream;", "writeInt", "V", &["I"]),
        Some(&test_invocation(vec![
            dos.clone(),
            DexValue::Int(0x0A0B_0C0D),
        ])),
    );
    program.invoke_method(
        &contract_method("Ljava/io/DataOutputStream;", "writeLong", "V", &["J"]),
        Some(&test_invocation(vec![
            dos.clone(),
            DexValue::Long(0x0102_0304_0506_0708),
            DexValue::Long(0x0102_0304_0506_0708),
        ])),
    );
    program.invoke_method(
        &contract_method(
            "Ljava/io/DataOutputStream;",
            "writeUTF",
            "V",
            &["Ljava/lang/String;"],
        ),
        Some(&test_invocation(vec![
            dos.clone(),
            DexValue::String(Rc::from("ok")),
        ])),
    );

    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/io/DataOutputStream;", "size", "I", &[]),
            Some(&test_invocation(vec![dos])),
        ),
        Some(DexExecutionResult::Int(19))
    );
    let Some(DexExecutionResult::Value(out_arr)) = program.invoke_method(
        &contract_method("Ljava/io/ByteArrayOutputStream;", "toByteArray", "[B", &[]),
        Some(&test_invocation(vec![baos])),
    ) else {
        panic!("ByteArrayOutputStream.toByteArray should return byte[]");
    };
    let expected: [u8; 19] = [
        1, 0x12, 0x34, 0x0A, 0x0B, 0x0C, 0x0D, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0,
        2, b'o', b'k',
    ];
    assert_eq!(program.fw().array_len(&out_arr), Some(expected.len()));
    for (idx, byte) in expected.iter().enumerate() {
        assert_eq!(
            program.fw().array_get(&out_arr, idx),
            Some(DexValue::Int((*byte as i8) as i32))
        );
    }
}

#[test]
fn synchronizers_and_rwlock_honor_counts_parking_and_identity() {
    // cite: libcore CountDownLatch.java#CountDownLatch, countDown, await, getCount
    // cite: libcore Semaphore.java#Semaphore, tryAcquire, release, availablePermits
    // cite: libcore ReentrantReadWriteLock.java#readLock, writeLock
    let program = DexProgram::new(Vec::new());

    let latch = program.allocate_object("Ljava/util/concurrent/CountDownLatch;".to_owned());
    program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/CountDownLatch;",
            "<init>",
            "V",
            &["I"],
        ),
        Some(&test_invocation(vec![latch.clone(), DexValue::Int(2)])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/util/concurrent/CountDownLatch;",
                "getCount",
                "J",
                &[]
            ),
            Some(&test_invocation(vec![latch.clone()])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(2)))
    );

    let bg_thread = program.allocate_object("Ljava/lang/Thread;".to_owned());
    program.runtime.vm.borrow_mut().current_guest_thread = bg_thread.clone();
    let await_result = program.invoke_method(
        &contract_method("Ljava/util/concurrent/CountDownLatch;", "await", "V", &[]),
        Some(&test_invocation(vec![latch.clone()])),
    );
    assert!(matches!(await_result, Some(DexExecutionResult::Parked(_))));
    program.runtime.vm.borrow_mut().current_guest_thread =
        DexValue::Reference(Rc::from("Ljava/lang/Thread;:main"));

    program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/CountDownLatch;",
            "countDown",
            "V",
            &[],
        ),
        Some(&test_invocation(vec![latch.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/util/concurrent/CountDownLatch;",
                "getCount",
                "J",
                &[]
            ),
            Some(&test_invocation(vec![latch.clone()])),
        ),
        Some(DexExecutionResult::Value(DexValue::Long(1)))
    );
    program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/CountDownLatch;",
            "countDown",
            "V",
            &[],
        ),
        Some(&test_invocation(vec![latch.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/concurrent/CountDownLatch;", "await", "V", &[]),
            Some(&test_invocation(vec![latch])),
        ),
        Some(DexExecutionResult::Void)
    );

    let sem = program.allocate_object("Ljava/util/concurrent/Semaphore;".to_owned());
    program.invoke_method(
        &contract_method("Ljava/util/concurrent/Semaphore;", "<init>", "V", &["I"]),
        Some(&test_invocation(vec![sem.clone(), DexValue::Int(1)])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/concurrent/Semaphore;", "tryAcquire", "Z", &[]),
            Some(&test_invocation(vec![sem.clone()])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Ljava/util/concurrent/Semaphore;", "tryAcquire", "Z", &[]),
            Some(&test_invocation(vec![sem.clone()])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    program.invoke_method(
        &contract_method("Ljava/util/concurrent/Semaphore;", "release", "V", &[]),
        Some(&test_invocation(vec![sem.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/util/concurrent/Semaphore;",
                "availablePermits",
                "I",
                &[]
            ),
            Some(&test_invocation(vec![sem])),
        ),
        Some(DexExecutionResult::Int(1))
    );

    let rwl = construct(
        &program,
        "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
        &[],
        &[],
    );
    let r1 = program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
            "readLock",
            "Ljava/util/concurrent/locks/Lock;",
            &[],
        ),
        Some(&test_invocation(vec![rwl.clone()])),
    );
    let r2 = program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
            "readLock",
            "Ljava/util/concurrent/locks/Lock;",
            &[],
        ),
        Some(&test_invocation(vec![rwl.clone()])),
    );
    assert_eq!(r1, r2);
    let w1 = program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
            "writeLock",
            "Ljava/util/concurrent/locks/Lock;",
            &[],
        ),
        Some(&test_invocation(vec![rwl.clone()])),
    );
    let w2 = program.invoke_method(
        &contract_method(
            "Ljava/util/concurrent/locks/ReentrantReadWriteLock;",
            "writeLock",
            "Ljava/util/concurrent/locks/Lock;",
            &[],
        ),
        Some(&test_invocation(vec![rwl])),
    );
    assert_eq!(w1, w2);
}

#[test]
fn virtual_proc_cmdline_is_consistent_across_file_input_stream_and_file_reader() {
    // cite: libcore FileInputStream.java#FileInputStream
    // cite: libcore FileReader.java#FileReader
    let program = DexProgram::new(Vec::new());
    let fis = program.allocate_object("Ljava/io/FileInputStream;".to_owned());
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/io/FileInputStream;",
                "<init>",
                "V",
                &["Ljava/lang/String;"],
            ),
            Some(&test_invocation(vec![
                fis.clone(),
                DexValue::String(Rc::from("/proc/self/cmdline")),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    let first_byte = program.invoke_method(
        &contract_method("Ljava/io/InputStream;", "read", "I", &[]),
        Some(&test_invocation(vec![fis])),
    );
    assert!(matches!(first_byte, Some(DexExecutionResult::Int(b)) if b > 0));

    let fr = program.allocate_object("Ljava/io/FileReader;".to_owned());
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Ljava/io/FileReader;",
                "<init>",
                "V",
                &["Ljava/lang/String;"],
            ),
            Some(&test_invocation(vec![
                fr.clone(),
                DexValue::String(Rc::from("/proc/self/cmdline")),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    let reader = construct(
        &program,
        "Ljava/io/BufferedReader;",
        &["Ljava/io/Reader;"],
        &[fr],
    );
    let line = program.invoke_method(
        &contract_method(
            "Ljava/io/BufferedReader;",
            "readLine",
            "Ljava/lang/String;",
            &[],
        ),
        Some(&test_invocation(vec![reader])),
    );
    assert!(matches!(
        line,
        Some(DexExecutionResult::Value(DexValue::String(_)))
    ));
}

#[test]
fn audio_manager_media_player_sound_pool_and_audio_track_follow_aosp() {
    // cite: frameworks-base AudioManager.java#getStreamVolume, getStreamMaxVolume, setStreamVolume, isStreamMute, requestAudioFocus
    // cite: frameworks-base MediaPlayer.java#setDataSource, prepare, start, pause, stop, getDuration, isPlaying, release
    // cite: frameworks-base SoundPool.java#load, play, setVolume, setRate, setLoop, pause, resume, stop, release
    // cite: frameworks-base AudioTrack.java#write, play, stop, getPlayState, release
    let program = DexProgram::new(Vec::new());

    let am = DexValue::Reference(Rc::from("Landroid/media/AudioManager;:audio"));
    let max_music = program.invoke_method(
        &contract_method(
            "Landroid/media/AudioManager;",
            "getStreamMaxVolume",
            "I",
            &["I"],
        ),
        Some(&test_invocation(vec![am.clone(), DexValue::Int(3)])),
    );
    assert_eq!(max_music, Some(DexExecutionResult::Int(15)));
    let cur_music = program.invoke_method(
        &contract_method(
            "Landroid/media/AudioManager;",
            "getStreamVolume",
            "I",
            &["I"],
        ),
        Some(&test_invocation(vec![am.clone(), DexValue::Int(3)])),
    );
    assert!(matches!(cur_music, Some(DexExecutionResult::Int(v)) if v > 0 && v <= 15));
    program.invoke_method(
        &contract_method(
            "Landroid/media/AudioManager;",
            "setStreamVolume",
            "V",
            &["I", "I", "I"],
        ),
        Some(&test_invocation(vec![
            am.clone(),
            DexValue::Int(3),
            DexValue::Int(0),
            DexValue::Int(0),
        ])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/media/AudioManager;", "isStreamMute", "Z", &["I"]),
            Some(&test_invocation(vec![am.clone(), DexValue::Int(3)])),
        ),
        Some(DexExecutionResult::Int(1))
    );

    let wav = crate::audio::tests::make_test_wav_pcm16_mono(44_100, &vec![12000i16; 4_410]);
    let wav_len = wav.len() as i64;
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
                asset_path: "sounds/beep.wav".to_owned(),
                bytes: std::sync::Arc::from(wav),
                closed: false,
            },
        );
    let Some(DexExecutionResult::Value(fd)) = program.invoke_method(
        &contract_method(
            "Landroid/content/res/AssetFileDescriptor;",
            "getFileDescriptor",
            "Ljava/io/FileDescriptor;",
            &[],
        ),
        Some(&test_invocation(vec![afd.clone()])),
    ) else {
        panic!("expected FileDescriptor from AssetFileDescriptor");
    };

    let mp = program.allocate_object("Landroid/media/MediaPlayer;".to_owned());
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "<init>", "V", &[]),
        Some(&test_invocation(vec![mp.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Landroid/media/MediaPlayer;",
                "setDataSource",
                "V",
                &["Ljava/io/FileDescriptor;", "J", "J"],
            ),
            Some(&test_invocation(vec![
                mp.clone(),
                fd.clone(),
                DexValue::Long(0),
                DexValue::Long(0),
                DexValue::Long(wav_len),
                DexValue::Long(wav_len),
            ])),
        ),
        Some(DexExecutionResult::Void)
    );
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "prepare", "V", &[]),
        Some(&test_invocation(vec![mp.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/media/MediaPlayer;", "getDuration", "I", &[]),
            Some(&test_invocation(vec![mp.clone()])),
        ),
        Some(DexExecutionResult::Int(100))
    );
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "start", "V", &[]),
        Some(&test_invocation(vec![mp.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/media/MediaPlayer;", "isPlaying", "Z", &[]),
            Some(&test_invocation(vec![mp.clone()])),
        ),
        Some(DexExecutionResult::Int(1))
    );
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "pause", "V", &[]),
        Some(&test_invocation(vec![mp.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/media/MediaPlayer;", "isPlaying", "Z", &[]),
            Some(&test_invocation(vec![mp.clone()])),
        ),
        Some(DexExecutionResult::Int(0))
    );
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "release", "V", &[]),
        Some(&test_invocation(vec![mp])),
    );

    let pool = program.allocate_object("Landroid/media/SoundPool;".to_owned());
    program.invoke_method(
        &contract_method("Landroid/media/SoundPool;", "<init>", "V", &["I", "I", "I"]),
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(4),
            DexValue::Int(3),
            DexValue::Int(0),
        ])),
    );
    let sid = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool;",
            "load",
            "I",
            &["Landroid/content/res/AssetFileDescriptor;", "I"],
        ),
        Some(&test_invocation(vec![pool.clone(), afd, DexValue::Int(1)])),
    );
    assert_eq!(sid, Some(DexExecutionResult::Int(1)));
    let stream_id = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool;",
            "play",
            "I",
            &["I", "F", "F", "I", "I", "F"],
        ),
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(1),
            DexValue::Int(1.0f32.to_bits() as i32),
            DexValue::Int(1.0f32.to_bits() as i32),
            DexValue::Int(1),
            DexValue::Int(-1),
            DexValue::Int(1.25f32.to_bits() as i32),
        ])),
    );
    assert_eq!(stream_id, Some(DexExecutionResult::Int(1)));
    let sid_fd = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool;",
            "load",
            "I",
            &["Ljava/io/FileDescriptor;", "J", "J", "I"],
        ),
        Some(&test_invocation(vec![
            pool.clone(),
            fd,
            DexValue::Long(0),
            DexValue::Long(0),
            DexValue::Long(wav_len),
            DexValue::Long(wav_len),
            DexValue::Int(1),
        ])),
    );
    assert_eq!(sid_fd, Some(DexExecutionResult::Int(2)));
    program.invoke_method(
        &contract_method("Landroid/media/SoundPool;", "release", "V", &[]),
        Some(&test_invocation(vec![pool])),
    );

    let track_builder = program.allocate_object("Landroid/media/AudioTrack$Builder;".to_owned());
    program.invoke_method(
        &contract_method("Landroid/media/AudioTrack$Builder;", "<init>", "V", &[]),
        Some(&test_invocation(vec![track_builder.clone()])),
    );
    let Some(DexExecutionResult::Value(track)) = program.invoke_method(
        &contract_method(
            "Landroid/media/AudioTrack$Builder;",
            "build",
            "Landroid/media/AudioTrack;",
            &[],
        ),
        Some(&test_invocation(vec![track_builder])),
    ) else {
        panic!("expected AudioTrack from Builder.build");
    };
    program.invoke_method(
        &contract_method("Landroid/media/AudioTrack;", "play", "V", &[]),
        Some(&test_invocation(vec![track.clone()])),
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/media/AudioTrack;", "getPlayState", "I", &[]),
            Some(&test_invocation(vec![track.clone()])),
        ),
        Some(DexExecutionResult::Int(3))
    );
    let pcm_arr = program.fw().allocate_filled_array(
        "[S".to_owned(),
        vec![
            DexValue::Int(1000),
            DexValue::Int(-1000),
            DexValue::Int(500),
        ],
    );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Landroid/media/AudioTrack;",
                "write",
                "I",
                &["[S", "I", "I"]
            ),
            Some(&test_invocation(vec![
                track.clone(),
                pcm_arr,
                DexValue::Int(0),
                DexValue::Int(3),
            ])),
        ),
        Some(DexExecutionResult::Int(2))
    );
    program.invoke_method(
        &contract_method("Landroid/media/AudioTrack;", "release", "V", &[]),
        Some(&test_invocation(vec![track])),
    );
}

#[test]
fn audio_hardening_eviction_io_exception_looper_completion_and_backpressure() {
    // cite: frameworks-base SoundPool.java#Builder, setMaxStreams, play, setPriority
    // cite: frameworks-base MediaPlayer.java#setDataSource, OnCompletionListener
    // cite: frameworks-base AudioTrack.java#write
    let program = DexProgram::new(Vec::new());

    let mp = program.allocate_object("Landroid/media/MediaPlayer;".to_owned());
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "<init>", "V", &[]),
        Some(&test_invocation(vec![mp.clone()])),
    );
    let bad_source = program.invoke_method(
        &contract_method(
            "Landroid/media/MediaPlayer;",
            "setDataSource",
            "V",
            &["Ljava/lang/String;"],
        ),
        Some(&test_invocation(vec![
            mp.clone(),
            DexValue::String(Rc::from("/nonexistent/audio.ogg")),
        ])),
    );
    match bad_source {
        Some(DexExecutionResult::Throw(ex)) => {
            assert_eq!(value_class_descriptor(&ex), Some("Ljava/io/IOException;"));
        }
        other => panic!("expected IOException from MediaPlayer.setDataSource, got {other:?}"),
    }

    let wav = crate::audio::tests::make_test_wav_pcm16_mono(48_000, &vec![8192i16; 480]);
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
                asset_path: "short.wav".to_owned(),
                bytes: std::sync::Arc::from(wav),
                closed: false,
            },
        );
    assert_eq!(
        program.invoke_method(
            &contract_method(
                "Landroid/media/MediaPlayer;",
                "setDataSource",
                "V",
                &["Landroid/content/res/AssetFileDescriptor;"],
            ),
            Some(&test_invocation(vec![mp.clone(), afd.clone()])),
        ),
        Some(DexExecutionResult::Void)
    );
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "start", "V", &[]),
        Some(&test_invocation(vec![mp.clone()])),
    );
    let _ = crate::audio::shared_audio_engine().render_stereo_frames(1024);
    let _ =
        crate::framework::android::media::media_player::pump_media_player_completions(&program, 0)
            .expect("pump completions");
    assert!(
        !program
            .runtime
            .framework
            .audio
            .borrow()
            .media_players
            .get(&map_identity_key(&mp))
            .expect("media player entry")
            .playing
    );
    program.invoke_method(
        &contract_method("Landroid/media/MediaPlayer;", "release", "V", &[]),
        Some(&test_invocation(vec![mp])),
    );

    let builder = program.allocate_object("Landroid/media/SoundPool$Builder;".to_owned());
    program.invoke_method(
        &contract_method("Landroid/media/SoundPool$Builder;", "<init>", "V", &[]),
        Some(&test_invocation(vec![builder.clone()])),
    );
    program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool$Builder;",
            "setMaxStreams",
            "Landroid/media/SoundPool$Builder;",
            &["I"],
        ),
        Some(&test_invocation(vec![builder.clone(), DexValue::Int(2)])),
    );
    let Some(DexExecutionResult::Value(pool)) = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool$Builder;",
            "build",
            "Landroid/media/SoundPool;",
            &[],
        ),
        Some(&test_invocation(vec![builder])),
    ) else {
        panic!("expected SoundPool from Builder.build");
    };
    let sid = program.invoke_method(
        &contract_method(
            "Landroid/media/SoundPool;",
            "load",
            "I",
            &["Landroid/content/res/AssetFileDescriptor;", "I"],
        ),
        Some(&test_invocation(vec![pool.clone(), afd, DexValue::Int(1)])),
    );
    assert_eq!(sid, Some(DexExecutionResult::Int(1)));

    let play_m = contract_method(
        "Landroid/media/SoundPool;",
        "play",
        "I",
        &["I", "F", "F", "I", "I", "F"],
    );
    let s1 = program.invoke_method(
        &play_m,
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(1),
            DexValue::Float(1.0),
            DexValue::Float(1.0),
            DexValue::Int(5),
            DexValue::Int(-1),
            DexValue::Float(1.0),
        ])),
    );
    let s2 = program.invoke_method(
        &play_m,
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(1),
            DexValue::Float(1.0),
            DexValue::Float(1.0),
            DexValue::Int(5),
            DexValue::Int(-1),
            DexValue::Float(1.0),
        ])),
    );
    assert_eq!(s1, Some(DexExecutionResult::Int(1)));
    assert_eq!(s2, Some(DexExecutionResult::Int(2)));

    let rejected = program.invoke_method(
        &play_m,
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(1),
            DexValue::Float(1.0),
            DexValue::Float(1.0),
            DexValue::Int(1),
            DexValue::Int(0),
            DexValue::Float(1.0),
        ])),
    );
    assert_eq!(rejected, Some(DexExecutionResult::Int(0)));

    let s3 = program.invoke_method(
        &play_m,
        Some(&test_invocation(vec![
            pool.clone(),
            DexValue::Int(1),
            DexValue::Float(1.0),
            DexValue::Float(1.0),
            DexValue::Int(10),
            DexValue::Int(0),
            DexValue::Float(1.0),
        ])),
    );
    assert_eq!(s3, Some(DexExecutionResult::Int(3)));
    {
        let audio = program.runtime.framework.audio.borrow();
        let entry = audio
            .sound_pools
            .get(&map_identity_key(&pool))
            .expect("pool entry");
        assert_eq!(entry.streams.len(), 2);
        assert!(!entry.streams.contains_key(&1));
        assert!(entry.streams.contains_key(&2));
        assert!(entry.streams.contains_key(&3));
    }
    let _ = crate::audio::shared_audio_engine().render_stereo_frames(1024);
    program.invoke_method(
        &contract_method("Landroid/media/SoundPool;", "autoPause", "V", &[]),
        Some(&test_invocation(vec![pool.clone()])),
    );
    {
        let audio = program.runtime.framework.audio.borrow();
        let entry = audio
            .sound_pools
            .get(&map_identity_key(&pool))
            .expect("pool entry");
        assert_eq!(entry.streams.len(), 1);
        assert!(entry.streams.contains_key(&2));
        assert!(!entry.streams.contains_key(&3));
    }
    program.invoke_method(
        &contract_method("Landroid/media/SoundPool;", "release", "V", &[]),
        Some(&test_invocation(vec![pool])),
    );

    let track = program.allocate_object("Landroid/media/AudioTrack;".to_owned());
    program.invoke_method(
        &contract_method(
            "Landroid/media/AudioTrack;",
            "<init>",
            "V",
            &["I", "I", "I", "I", "I", "I"],
        ),
        Some(&test_invocation(vec![
            track.clone(),
            DexValue::Int(3),
            DexValue::Int(8_000),
            DexValue::Int(4),
            DexValue::Int(2),
            DexValue::Int(512),
            DexValue::Int(1),
        ])),
    );
    let big_pcm = program
        .fw()
        .allocate_filled_array("[S".to_owned(), vec![DexValue::Int(500); 8192]);
    let written = program.invoke_method(
        &contract_method(
            "Landroid/media/AudioTrack;",
            "write",
            "I",
            &["[S", "I", "I"],
        ),
        Some(&test_invocation(vec![
            track.clone(),
            big_pcm,
            DexValue::Int(0),
            DexValue::Int(8192),
        ])),
    );
    assert!(matches!(written, Some(DexExecutionResult::Int(n)) if n > 0 && n < 8192));
    program.invoke_method(
        &contract_method("Landroid/media/AudioTrack;", "release", "V", &[]),
        Some(&test_invocation(vec![track])),
    );
}

#[test]
fn image_decoder_decode_bitmap_decodes_byte_buffer_source() {
    // cite: frameworks-base ImageDecoder.java#createSource, decodeBitmap
    let mut surface = skia_safe::surfaces::raster_n32_premul((3, 2)).expect("surface");
    surface
        .canvas()
        .clear(skia_safe::Color::from_argb(255, 0, 255, 0));
    let png = surface
        .image_snapshot()
        .encode(None, skia_safe::EncodedImageFormat::PNG, 100)
        .expect("png");
    let bytes: Vec<DexValue> = png
        .as_bytes()
        .iter()
        .map(|&b| DexValue::Int(i32::from(b as i8)))
        .collect();
    let program = DexProgram::new(Vec::new());
    let arr = program.allocate_filled_array("[B".to_owned(), bytes);
    let Some(DexExecutionResult::Value(buffer)) = program.invoke_method(
        &contract_method(
            "Ljava/nio/ByteBuffer;",
            "wrap",
            "Ljava/nio/ByteBuffer;",
            &["[B"],
        ),
        Some(&test_invocation(vec![arr])),
    ) else {
        panic!("wrap should return a buffer");
    };
    let Some(DexExecutionResult::Value(source)) = program.invoke_method(
        &contract_method(
            "Landroid/graphics/ImageDecoder;",
            "createSource",
            "Landroid/graphics/ImageDecoder$Source;",
            &["Ljava/nio/ByteBuffer;"],
        ),
        Some(&test_invocation(vec![buffer])),
    ) else {
        panic!("createSource should return a source");
    };
    let Some(DexExecutionResult::Value(bitmap)) = program.invoke_method(
        &contract_method(
            "Landroid/graphics/ImageDecoder;",
            "decodeBitmap",
            "Landroid/graphics/Bitmap;",
            &["Landroid/graphics/ImageDecoder$Source;"],
        ),
        Some(&test_invocation(vec![source])),
    ) else {
        panic!("decodeBitmap should return a bitmap");
    };
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/graphics/Bitmap;", "getWidth", "I", &[]),
            Some(&test_invocation(vec![bitmap.clone()])),
        ),
        Some(DexExecutionResult::Int(3))
    );
    assert_eq!(
        program.invoke_method(
            &contract_method("Landroid/graphics/Bitmap;", "getHeight", "I", &[]),
            Some(&test_invocation(vec![bitmap])),
        ),
        Some(DexExecutionResult::Int(2))
    );
}

#[test]
fn encoded_argb_png_round_trips_the_pixels_drawn_by_scaled_bitmaps() {
    // cite: frameworks-base Bitmap.java#createScaledBitmap
    let argb = vec![0xffff_0000, 0xff00_00ff, 0x8000_ff00, 0xff12_3456];
    let png = crate::framework::android::graphics::bitmap::encode_argb_png(2, 2, &argb)
        .expect("png bytes");
    let (width, height, decoded) =
        crate::framework::android::graphics::bitmap::decode_encoded_bitmap_argb(&png)
            .expect("decoded pixels");
    assert_eq!((width, height), (2, 2));
    assert_eq!(decoded, argb);
}
