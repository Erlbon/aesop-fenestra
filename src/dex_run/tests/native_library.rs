use std::path::PathBuf;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

const COUNTER: &str = "Landroidx/datastore/core/NativeSharedCounter;";
const DESCRIPTOR: &str = "Landroid/os/ParcelFileDescriptor;";
const FILE: &str = "Ljava/io/File;";
const MODE_READ_WRITE: i32 = 0x3000_0000;
const MODE_CREATE: i32 = 0x0800_0000;

fn native(name: &'static str, return_type: &'static str, parameter: &'static str) -> TestMethod {
    TestMethod {
        name,
        return_type,
        parameters: match parameter {
            "I" => &["I"],
            _ => &["J"],
        },
        constructor: false,
        registers: 0,
        code: Vec::new(),
    }
}

fn counter_class() -> Vec<u8> {
    build_dex(&TestClass {
        descriptor: COUNTER,
        superclass: "Ljava/lang/Object;",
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
            native("nativeTruncateFile", "I", "I"),
            native("nativeCreateSharedCounter", "J", "I"),
            native("nativeGetCounterValue", "I", "J"),
            native("nativeIncrementAndGetCounterValue", "I", "J"),
        ],
    })
}

// cite: art descriptors_names.cc#GetJniShortName
// cite: frameworks-base ParcelFileDescriptor.java#open, getFd, close
#[test]
#[ignore = "set AESOP_FENESTRA_NATIVE_TEST_APK to an APK with androidx.datastore for x86_64"]
fn the_datastore_shared_counter_runs_from_the_apk() {
    let apk = PathBuf::from(
        std::env::var_os("AESOP_FENESTRA_NATIVE_TEST_APK").expect("AESOP_FENESTRA_NATIVE_TEST_APK"),
    );
    let root = std::env::temp_dir().join(format!("aesopfenestra-native-{}", std::process::id()));
    let private = root.join("apps/com.example/data");
    std::fs::create_dir_all(&private).expect("private directory");
    std::fs::create_dir_all(root.join("storage")).expect("shared directory");
    let dex = crate::dex::parse_dex_file("classes.dex", counter_class()).expect("counter DEX");
    let mut program = DexProgram::with_guest_filesystem(
        vec![dex],
        "com.example",
        private.clone(),
        root.join("storage"),
    )
    .expect("program");
    program.apk = Some(crate::apk::CachedApk::open(&apk).expect("APK"));

    let load = |name: &str| {
        program.invoke_method(
            &test_method(
                "Ljava/lang/System;",
                "loadLibrary",
                "V",
                &["Ljava/lang/String;"],
            ),
            Some(&test_invocation(vec![string_value(name)])),
        )
    };
    assert_eq!(
        thrown_class(load("not_in_this_apk")),
        "Ljava/lang/UnsatisfiedLinkError;"
    );
    assert_eq!(
        thrown_class(load("androidx.graphics.path")),
        "Ljava/lang/UnsatisfiedLinkError;"
    );
    assert!(matches!(
        load("datastore_shared_counter"),
        Some(DexExecutionResult::Void)
    ));

    let file = construct(
        &program,
        FILE,
        &["Ljava/lang/String;"],
        &[string_value("/data/user/0/com.example/counter")],
    );
    let open = call_static(
        &program,
        DESCRIPTOR,
        "open",
        &[FILE, "I"],
        DESCRIPTOR,
        &[file, DexValue::Int(MODE_READ_WRITE | MODE_CREATE)],
    );
    let descriptor = call(&program, &open, "getFd", &[], "I", &[]);

    let counter = construct(&program, COUNTER, &[], &[]);
    let truncated = call(
        &program,
        &counter,
        "nativeTruncateFile",
        &["I"],
        "I",
        std::slice::from_ref(&descriptor),
    );
    assert_eq!(truncated, DexValue::Int(0));
    let address = call(
        &program,
        &counter,
        "nativeCreateSharedCounter",
        &["I"],
        "J",
        &[descriptor],
    );
    let long = [address, DexValue::Uninitialized];
    let get = || {
        call(
            &program,
            &counter,
            "nativeGetCounterValue",
            &["J"],
            "I",
            &long,
        )
    };
    assert_eq!(get(), DexValue::Int(0));
    for expected in 1..=3 {
        let value = call(
            &program,
            &counter,
            "nativeIncrementAndGetCounterValue",
            &["J"],
            "I",
            &long,
        );
        assert_eq!(value, DexValue::Int(expected));
    }
    assert_eq!(get(), DexValue::Int(3));
    call(&program, &open, "close", &[], "V", &[]);
    assert_eq!(
        std::fs::read(private.join("counter")).expect("counter file"),
        3u32.to_le_bytes()
    );

    let failed = program.fw().call_java_method(
        &counter,
        "nativeCreateSharedCounter",
        &["I"],
        "J",
        &[DexValue::Int(-1)],
        0,
    );
    let error = failed.expect_err("a bad descriptor must throw").to_string();
    assert!(error.contains("Ljava/io/IOException;"), "{error}");
    let _ = std::fs::remove_dir_all(&root);
}
