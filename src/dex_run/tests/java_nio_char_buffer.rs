use std::rc::Rc;

use super::super::*;
use super::helpers::*;

fn method(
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

fn call(
    program: &DexProgram,
    id: &DexMethodId,
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    program.invoke_method(id, Some(&test_invocation(arguments)))
}

fn value(result: Option<DexExecutionResult>) -> DexValue {
    match result {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("expected a value, got {other:?}"),
    }
}

fn int_array(program: &DexProgram, descriptor: &str, items: &[i32]) -> DexValue {
    program.allocate_filled_array(
        descriptor.to_owned(),
        items.iter().map(|item| DexValue::Int(*item)).collect(),
    )
}

fn array_ints(program: &DexProgram, array: &DexValue) -> Vec<i32> {
    program
        .array_to_vec(array)
        .expect("array contents")
        .into_iter()
        .map(|item| match item {
            DexValue::Int(item) => item,
            other => panic!("array element is not an int: {other:?}"),
        })
        .collect()
}

// cite: libcore CharBuffer.java#wrap(char[]), put(char), get(int), array
// A wrapped array is the buffer's backing store: writes through the buffer
// are visible in the array and writes to the array are visible to the buffer.
#[test]
fn char_buffer_wrap_aliases_the_guest_array_in_both_directions() {
    let program = DexProgram::new(Vec::new());
    let array = int_array(&program, "[C", &[b'a' as i32, b'b' as i32, b'c' as i32]);
    let buffer = value(call(
        &program,
        &method(
            "Ljava/nio/CharBuffer;",
            "wrap",
            "Ljava/nio/CharBuffer;",
            &["[C"],
        ),
        vec![array.clone()],
    ));

    // buffer.put('x') writes element 0 of the guest array.
    call(
        &program,
        &method(
            "Ljava/nio/CharBuffer;",
            "put",
            "Ljava/nio/CharBuffer;",
            &["C"],
        ),
        vec![buffer.clone(), DexValue::Int(i32::from(b'x'))],
    );
    assert_eq!(
        array_ints(&program, &array),
        vec![i32::from(b'x'), i32::from(b'b'), i32::from(b'c')]
    );

    // array[2] = 'z' is seen through buffer.get(2).
    assert!(program.array_set(&array, 2, DexValue::Int(i32::from(b'z'))));
    assert_eq!(
        call(
            &program,
            &method("Ljava/nio/CharBuffer;", "get", "C", &["I"]),
            vec![buffer.clone(), DexValue::Int(2)],
        ),
        Some(DexExecutionResult::Int(i32::from(b'z')))
    );

    // buffer.array() hands back the same guest array.
    assert_eq!(
        value(call(
            &program,
            &method("Ljava/nio/CharBuffer;", "array", "[C", &[]),
            vec![buffer],
        )),
        array
    );
}

// cite: libcore CharBuffer.java#allocate, array, duplicate, slice
#[test]
fn allocated_char_buffer_shares_its_array_with_duplicates_and_slices() {
    let program = DexProgram::new(Vec::new());
    let class = "Ljava/nio/CharBuffer;";
    let ask = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, class, signature, arguments)
    };
    let buffer = value(ask(
        "allocate(I)Ljava/nio/CharBuffer;",
        vec![DexValue::Int(4)],
    ));
    let array = value(ask("array()[C", vec![buffer.clone()]));
    assert_eq!(value(ask("array()[C", vec![buffer.clone()])), array);

    ask(
        "put(C)Ljava/nio/CharBuffer;",
        vec![buffer.clone(), DexValue::Int(i32::from(b'a'))],
    );
    assert_eq!(array_ints(&program, &array), vec![i32::from(b'a'), 0, 0, 0]);

    let duplicate = value(ask(
        "duplicate()Ljava/nio/CharBuffer;",
        vec![buffer.clone()],
    ));
    ask(
        "put(C)Ljava/nio/CharBuffer;",
        vec![duplicate, DexValue::Int(i32::from(b'b'))],
    );
    assert_eq!(array_ints(&program, &array)[1], i32::from(b'b'));

    let slice = value(ask("slice()Ljava/nio/CharBuffer;", vec![buffer]));
    assert!(program.array_set(&array, 2, DexValue::Int(i32::from(b'z'))));
    assert_eq!(
        ask("get(I)C", vec![slice, DexValue::Int(1)]),
        Some(DexExecutionResult::Int(i32::from(b'z')))
    );
}

// cite: libcore CharBuffer.java#allocate, put(String), flip, toString
#[test]
fn char_buffer_allocate_put_string_flip_to_string() {
    let program = DexProgram::new(Vec::new());
    let buffer = value(call(
        &program,
        &method(
            "Ljava/nio/CharBuffer;",
            "allocate",
            "Ljava/nio/CharBuffer;",
            &["I"],
        ),
        vec![DexValue::Int(8)],
    ));
    call(
        &program,
        &method(
            "Ljava/nio/CharBuffer;",
            "put",
            "Ljava/nio/CharBuffer;",
            &["Ljava/lang/String;"],
        ),
        vec![buffer.clone(), DexValue::String(Rc::from("hello"))],
    );
    // flip() is declared by Buffer; the interpreter resolves it up the superclass chain.
    assert!(call(
        &program,
        &method("Ljava/nio/Buffer;", "flip", "Ljava/nio/Buffer;", &[]),
        vec![buffer.clone()],
    )
    .is_some());
    assert_eq!(
        value(call(
            &program,
            &method(
                "Ljava/nio/CharBuffer;",
                "toString",
                "Ljava/lang/String;",
                &[]
            ),
            vec![buffer],
        )),
        DexValue::String(Rc::from("hello"))
    );
}

// cite: libcore Appendable.java#append; AbstractStringBuilder.java#append
// An invoke-interface on Appendable reaches the StringBuilder receiver (Kotlin joinToString does this).
#[test]
fn appendable_append_dispatches_to_a_string_builder_receiver() {
    let program = DexProgram::new(Vec::new());
    let builder = program.allocate_object("Ljava/lang/StringBuilder;".to_owned());
    call(
        &program,
        &method("Ljava/lang/StringBuilder;", "<init>", "V", &[]),
        vec![builder.clone()],
    );
    let appended = value(call(
        &program,
        &method(
            "Ljava/lang/Appendable;",
            "append",
            "Ljava/lang/Appendable;",
            &["Ljava/lang/CharSequence;"],
        ),
        vec![builder.clone(), DexValue::String(Rc::from("SELECT"))],
    ));
    assert_eq!(appended, builder);
    call(
        &program,
        &method(
            "Ljava/lang/Appendable;",
            "append",
            "Ljava/lang/Appendable;",
            &["C"],
        ),
        vec![builder.clone(), DexValue::Int(i32::from(b'!'))],
    );
    assert_eq!(
        value(call(
            &program,
            &method(
                "Ljava/lang/StringBuilder;",
                "toString",
                "Ljava/lang/String;",
                &[]
            ),
            vec![builder],
        )),
        DexValue::String(Rc::from("SELECT!"))
    );
}

// cite: libcore ByteBuffer.java#wrap(byte[]), put(byte), array
#[test]
fn byte_buffer_wrap_aliases_the_guest_array() {
    let program = DexProgram::new(Vec::new());
    let array = int_array(&program, "[B", &[1, 2, 3, 4]);
    let buffer = value(call(
        &program,
        &method(
            "Ljava/nio/ByteBuffer;",
            "wrap",
            "Ljava/nio/ByteBuffer;",
            &["[B"],
        ),
        vec![array.clone()],
    ));
    call(
        &program,
        &method(
            "Ljava/nio/ByteBuffer;",
            "put",
            "Ljava/nio/ByteBuffer;",
            &["B"],
        ),
        vec![buffer.clone(), DexValue::Int(9)],
    );
    assert_eq!(array_ints(&program, &array), vec![9, 2, 3, 4]);

    assert!(program.array_set(&array, 3, DexValue::Int(7)));
    assert_eq!(
        call(
            &program,
            &method("Ljava/nio/ByteBuffer;", "get", "B", &["I"]),
            vec![buffer.clone(), DexValue::Int(3)],
        ),
        Some(DexExecutionResult::Int(7))
    );
    assert_eq!(
        value(call(
            &program,
            &method("Ljava/nio/ByteBuffer;", "array", "[B", &[]),
            vec![buffer],
        )),
        array
    );
}

// cite: libcore ByteBuffer.java#compact
// compact() copies the remaining bytes to the start; on a wrapped array the
// array itself changes.
#[test]
fn byte_buffer_compact_moves_remaining_bytes_in_the_wrapped_array() {
    let program = DexProgram::new(Vec::new());
    let array = int_array(&program, "[B", &[1, 2, 3, 4]);
    let buffer = value(call(
        &program,
        &method(
            "Ljava/nio/ByteBuffer;",
            "wrap",
            "Ljava/nio/ByteBuffer;",
            &["[B"],
        ),
        vec![array.clone()],
    ));
    // Read two bytes, so position is 2 and two bytes remain.
    for _ in 0..2 {
        call(
            &program,
            &method("Ljava/nio/ByteBuffer;", "get", "B", &[]),
            vec![buffer.clone()],
        );
    }
    call(
        &program,
        &method(
            "Ljava/nio/ByteBuffer;",
            "compact",
            "Ljava/nio/ByteBuffer;",
            &[],
        ),
        vec![buffer],
    );
    assert_eq!(array_ints(&program, &array), vec![3, 4, 3, 4]);
}

// cite: libcore CharsetDecoder.java#decode(ByteBuffer, CharBuffer, boolean)
// cite: libcore Charset.java#forName, newDecoder
// "A" + U+00E9 (two UTF-8 bytes C3 A9) decodes to two chars and ends in UNDERFLOW.
#[test]
fn charset_decoder_decodes_utf8_into_a_wrapped_char_array() {
    let program = DexProgram::new(Vec::new());
    let charset = value(call(
        &program,
        &method(
            "Ljava/nio/charset/Charset;",
            "forName",
            "Ljava/nio/charset/Charset;",
            &["Ljava/lang/String;"],
        ),
        vec![DexValue::String(Rc::from("UTF-8"))],
    ));
    let decoder = value(call(
        &program,
        &method(
            "Ljava/nio/charset/Charset;",
            "newDecoder",
            "Ljava/nio/charset/CharsetDecoder;",
            &[],
        ),
        vec![charset],
    ));
    let bytes = int_array(&program, "[B", &[0x41, 0xC3 - 256, 0xA9 - 256]);
    let input = value(call(
        &program,
        &method(
            "Ljava/nio/ByteBuffer;",
            "wrap",
            "Ljava/nio/ByteBuffer;",
            &["[B"],
        ),
        vec![bytes],
    ));
    let chars = int_array(&program, "[C", &[0, 0, 0, 0]);
    let output = value(call(
        &program,
        &method(
            "Ljava/nio/CharBuffer;",
            "wrap",
            "Ljava/nio/CharBuffer;",
            &["[C"],
        ),
        vec![chars.clone()],
    ));
    let result = value(call(
        &program,
        &method(
            "Ljava/nio/charset/CharsetDecoder;",
            "decode",
            "Ljava/nio/charset/CoderResult;",
            &["Ljava/nio/ByteBuffer;", "Ljava/nio/CharBuffer;", "Z"],
        ),
        vec![decoder, input, output, DexValue::Int(1)],
    ));
    assert_eq!(array_ints(&program, &chars), vec![0x41, 0xE9, 0, 0]);
    assert_eq!(
        call(
            &program,
            &method("Ljava/nio/charset/CoderResult;", "isUnderflow", "Z", &[]),
            vec![result],
        ),
        Some(DexExecutionResult::Int(1))
    );
}

fn utf8_encoder(program: &DexProgram) -> DexValue {
    let charset = value(call(
        program,
        &method(
            "Ljava/nio/charset/Charset;",
            "forName",
            "Ljava/nio/charset/Charset;",
            &["Ljava/lang/String;"],
        ),
        vec![DexValue::String(Rc::from("UTF-8"))],
    ));
    value(call(
        program,
        &method(
            "Ljava/nio/charset/Charset;",
            "newEncoder",
            "Ljava/nio/charset/CharsetEncoder;",
            &[],
        ),
        vec![charset],
    ))
}

fn encode_into(program: &DexProgram, units: &[i32], room: usize) -> (Vec<i32>, bool, bool) {
    let encoder = utf8_encoder(program);
    let chars = int_array(program, "[C", units);
    let input = value(call(
        program,
        &method(
            "Ljava/nio/CharBuffer;",
            "wrap",
            "Ljava/nio/CharBuffer;",
            &["[C"],
        ),
        vec![chars],
    ));
    let bytes = int_array(program, "[B", &vec![0; room]);
    let output = value(call(
        program,
        &method(
            "Ljava/nio/ByteBuffer;",
            "wrap",
            "Ljava/nio/ByteBuffer;",
            &["[B"],
        ),
        vec![bytes.clone()],
    ));
    let result = value(call(
        program,
        &method(
            "Ljava/nio/charset/CharsetEncoder;",
            "encode",
            "Ljava/nio/charset/CoderResult;",
            &["Ljava/nio/CharBuffer;", "Ljava/nio/ByteBuffer;", "Z"],
        ),
        vec![encoder, input, output, DexValue::Int(1)],
    ));
    let is = |name: &str| {
        call(
            program,
            &method("Ljava/nio/charset/CoderResult;", name, "Z", &[]),
            vec![result.clone()],
        ) == Some(DexExecutionResult::Int(1))
    };
    (
        array_ints(program, &bytes)
            .into_iter()
            .map(|byte| byte & 0xff)
            .collect(),
        is("isUnderflow"),
        is("isOverflow"),
    )
}

// cite: libcore CharsetEncoder.java#encode(CharBuffer, ByteBuffer, boolean)
#[test]
fn charset_encoder_encodes_utf8_from_a_wrapped_char_array() {
    let program = DexProgram::new(Vec::new());
    let (bytes, underflow, overflow) = encode_into(&program, &[0x41, 0x20AC], 6);
    assert_eq!(bytes, vec![0x41, 0xE2, 0x82, 0xAC, 0, 0]);
    assert!(underflow);
    assert!(!overflow);
}

// cite: libcore CharsetEncoder.java#encode(CharBuffer, ByteBuffer, boolean)
#[test]
fn charset_encoder_reports_overflow_when_the_character_does_not_fit() {
    let program = DexProgram::new(Vec::new());
    let (bytes, underflow, overflow) = encode_into(&program, &[0x41, 0x20AC], 2);
    assert_eq!(bytes, vec![0x41, 0]);
    assert!(!underflow);
    assert!(overflow);
}

// cite: libcore CharBuffer.java#compact, put
#[test]
fn char_buffer_compacts_and_takes_the_rest_of_another_buffer() {
    let program = DexProgram::new(Vec::new());
    let class = "Ljava/nio/CharBuffer;";
    let ask = |signature: &str, arguments: Vec<DexValue>| {
        call_builtin(&program, class, signature, arguments)
    };
    let value = |outcome: Option<DexExecutionResult>| match outcome {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("no value: {other:?}"),
    };
    let wrap = |text: &str| {
        let units = text
            .encode_utf16()
            .map(|unit| DexValue::Int(i32::from(unit)));
        let array = program.allocate_filled_array("[C".to_owned(), units.collect());
        value(ask("wrap([C)Ljava/nio/CharBuffer;", vec![array]))
    };
    let buffer = wrap("abcdef");
    for expected in ['a', 'b', 'c', 'd'] {
        assert_eq!(
            ask("get()C", vec![buffer.clone()]),
            Some(DexExecutionResult::Int(expected as i32))
        );
    }
    ask("compact()Ljava/nio/CharBuffer;", vec![buffer.clone()]);
    let put = "put(Ljava/nio/CharBuffer;)Ljava/nio/CharBuffer;";
    let source = wrap("xy");
    ask(put, vec![buffer.clone(), source.clone()]);
    assert_eq!(
        ask("length()I", vec![source]),
        Some(DexExecutionResult::Int(0))
    );
    let whole = value(ask("array()[C", vec![buffer.clone()]));
    let text: String = program
        .fw()
        .array_to_vec(&whole)
        .expect("array")
        .iter()
        .map(|unit| match unit {
            DexValue::Int(unit) => char::from_u32(*unit as u32).expect("character"),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(text, "efxyef");
    let overflow = ask(put, vec![buffer.clone(), wrap("123")]);
    assert_eq!(
        thrown_text(&program, overflow),
        "java.nio.BufferOverflowException"
    );
    let same = ask(put, vec![buffer.clone(), buffer]);
    assert_eq!(
        thrown_text(&program, same),
        "java.lang.IllegalArgumentException: The source buffer is this buffer"
    );
}
