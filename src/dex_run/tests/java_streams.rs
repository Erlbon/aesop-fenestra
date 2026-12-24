use std::io::Read;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

const INPUT_STREAM: &str = "Ljava/io/InputStream;";
const OUTPUT_STREAM: &str = "Ljava/io/OutputStream;";

fn slow_stream_program() -> DexProgram {
    let slow_stream = TestClass {
        descriptor: "Ltest/SlowStream;",
        superclass: INPUT_STREAM,
        static_fields: &[],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "read",
                return_type: "I",
                parameters: &[],
                constructor: false,
                registers: 2,
                code: vec![
                    Op::InvokeStatic {
                        owner: "Ljava/lang/Thread;",
                        name: "yield",
                        return_type: "V",
                        parameters: &[],
                        registers: &[],
                    },
                    Op::Const4(0, 7),
                    Op::Return(0),
                ],
            },
        ],
    };
    let dex_file = crate::dex::parse_dex_file("classes.dex", build_dex(&slow_stream))
        .expect("slow stream dex should parse");
    DexProgram::new(vec![dex_file])
}

// cite: libcore DataInputStream.java#readUnsignedByte
#[test]
fn a_java_call_from_the_engine_waits_for_a_stream_that_waits() {
    let program = slow_stream_program();
    let slow = construct(&program, "Ltest/SlowStream;", &[], &[]);
    let stream = construct(
        &program,
        "Ljava/io/DataInputStream;",
        &[INPUT_STREAM],
        &[slow],
    );
    let worker = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Thread;:stream-worker"));

    let read = program.with_current_guest_thread(worker, || {
        program
            .fw()
            .call_java_method(&stream, "readUnsignedByte", &[], "I", &[], 0)
    });

    assert_eq!(read.expect("the read should finish"), DexValue::Int(7));
}

// cite: libcore GZIPOutputStream.java#finish
// cite: libcore DeflaterOutputStream.java#close
#[test]
fn closing_a_gzip_stream_also_empties_the_buffer_behind_it() {
    let program = DexProgram::new(Vec::new());
    let target = construct(&program, "Ljava/io/ByteArrayOutputStream;", &[], &[]);
    let buffered = construct(
        &program,
        "Ljava/io/BufferedOutputStream;",
        &[OUTPUT_STREAM],
        &[target.clone()],
    );
    let gzip = construct(
        &program,
        "Ljava/util/zip/GZIPOutputStream;",
        &[OUTPUT_STREAM],
        &[buffered],
    );
    let text = call(
        &program,
        &string_value("pack my box"),
        "getBytes",
        &[],
        "[B",
        &[],
    );
    call(&program, &gzip, "write", &["[B"], "V", &[text]);
    call(&program, &gzip, "close", &[], "V", &[]);

    let packed: Vec<u8> = program
        .array_to_vec(&call(&program, &target, "toByteArray", &[], "[B", &[]))
        .expect("packed bytes")
        .iter()
        .map(|byte| match byte {
            DexValue::Int(byte) => *byte as u8,
            other => panic!("not a byte: {other}"),
        })
        .collect();
    let mut unpacked = String::new();
    flate2::read::GzDecoder::new(packed.as_slice())
        .read_to_string(&mut unpacked)
        .expect("a complete gzip file");
    assert_eq!(unpacked, "pack my box");
}
