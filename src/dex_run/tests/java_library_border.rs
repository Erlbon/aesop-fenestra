use std::collections::BTreeSet;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::dex::DexFile;
use crate::framework::FrameworkRegistry;
use crate::java_library;

fn defines(library: &DexFile, class_descriptor: &str, method: &DexMethodId) -> bool {
    library.find_class(class_descriptor).is_some_and(|class| {
        class
            .direct_methods
            .iter()
            .chain(&class.virtual_methods)
            .filter_map(|defined| library.method(defined.method_index).ok())
            .any(|defined| defined.name == method.name && defined.proto == method.proto)
    })
}

fn is_found(library: &DexFile, method: &DexMethodId) -> bool {
    let proto = method.proto.descriptor();
    let mut remaining = vec!["Ljava/lang/Object;", method.class_descriptor.as_str()];
    while let Some(class_descriptor) = remaining.pop() {
        if let Some(class) = library.find_class(class_descriptor) {
            if defines(library, class_descriptor, method) {
                return true;
            }
            remaining.extend(class.superclass_descriptor.as_deref());
            remaining.extend(class.interface_descriptors.iter().map(String::as_str));
        } else if let Some(class) = FrameworkRegistry::global().class(class_descriptor) {
            if FrameworkRegistry::global()
                .method(class_descriptor, &method.name, &proto)
                .is_some()
            {
                return true;
            }
            remaining.extend(class.superclass);
            remaining.extend(class.interfaces);
        }
    }
    false
}

#[test]
fn every_function_the_library_calls_exists() {
    let library = java_library::dex_file();
    let missing: BTreeSet<String> = (0..)
        .map_while(|index| library.method(index).ok())
        .filter(|method| !method.class_descriptor.starts_with('['))
        .filter(|method| !is_found(library, method))
        .map(|method| format!("{} {}", method.class_descriptor, method.display_signature()))
        .collect();
    let known: BTreeSet<String> = include_str!("java_library_gaps.txt")
        .lines()
        .map(str::to_owned)
        .collect();

    assert_eq!(missing, known);
}

#[test]
fn no_class_is_written_twice() {
    let twice: Vec<&str> = java_library::dex_file()
        .classes()
        .iter()
        .map(|class| class.descriptor.as_str())
        .filter(|class| FrameworkRegistry::global().is_framework_class(class))
        .collect();

    assert_eq!(twice, Vec::<&str>::new());
}

// cite: libcore ResourceBundle.java#getBundle, getString
// cite: libcore Reflection.java#getCallerClass
#[test]
fn resource_bundles_are_found_through_the_loader_of_the_app() {
    const BUNDLE: &str = "Ljava/util/ResourceBundle;";
    let messages = TestClass {
        descriptor: "Ltest/Messages;",
        superclass: BUNDLE,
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
                name: "handleGetObject",
                return_type: "Ljava/lang/Object;",
                parameters: &["Ljava/lang/String;"],
                constructor: false,
                registers: 2,
                code: vec![Op::ReturnObject(1)],
            },
        ],
    };
    let dex_file = crate::dex::parse_dex_file("classes.dex", build_dex(&messages))
        .expect("bundle dex should parse");
    let program = DexProgram::new(vec![dex_file]);

    let bundle = call_static(
        &program,
        BUNDLE,
        "getBundle",
        &[STRING],
        BUNDLE,
        &[string_value("test.Messages")],
    );

    let greeting = call(
        &program,
        &bundle,
        "getString",
        &[STRING],
        STRING,
        &[string_value("greeting")],
    );
    assert_eq!(greeting, string_value("greeting"));
}

// cite: libcore ArrayList.java#clone
// cite: libcore HashMap.java#clone
// cite: libcore Object.java#clone
#[test]
fn clones_of_library_objects_are_independent_copies() {
    let program = DexProgram::new(Vec::new());
    let list = list_of(&program, vec![string_value("a"), string_value("b")]);
    let copy = call(&program, &list, "clone", &[], OBJECT, &[]);
    call(&program, &copy, "add", &[OBJECT], "Z", &[string_value("c")]);
    assert_eq!(contents(&program, &list), strings(&["a", "b"]));
    assert_eq!(contents(&program, &copy), strings(&["a", "b", "c"]));

    let map = construct(&program, "Ljava/util/LinkedHashMap;", &[], &[]);
    let pair = [string_value("key"), string_value("old")];
    call(&program, &map, "put", &[OBJECT, OBJECT], OBJECT, &pair);
    let copy = call(&program, &map, "clone", &[], OBJECT, &[]);
    let pair = [string_value("key"), string_value("new")];
    call(&program, &copy, "put", &[OBJECT, OBJECT], OBJECT, &pair);
    assert_eq!(text(&program, &map), "{key=old}");
    assert_eq!(text(&program, &copy), "{key=new}");

    let random = construct(&program, "Ljava/util/Random;", &["J"], &[DexValue::Long(1)]);
    let outcome = program.invoke_method(
        &test_method(OBJECT, "clone", OBJECT, &[]),
        Some(&test_invocation(vec![random])),
    );
    assert_eq!(
        thrown_class(outcome),
        "Ljava/lang/CloneNotSupportedException;"
    );
}

// cite: libcore Date.java#toString
// cite: libcore Number.java#byteValue
#[test]
fn library_classes_reach_our_time_zone_and_number() {
    let program = DexProgram::new(Vec::new());
    let noon_on_2_january_1970 = DexValue::Long(129_600_000);
    let date = construct(
        &program,
        "Ljava/util/Date;",
        &["J"],
        &[noon_on_2_january_1970],
    );
    let shown = text(&program, &date);
    assert!(
        shown.starts_with("Fri Jan 02 ") && shown.ends_with(" 1970"),
        "{shown}"
    );
    let zone = call_static(
        &program,
        "Ljava/util/TimeZone;",
        "getDefault",
        &[],
        "Ljava/util/TimeZone;",
        &[],
    );
    let DexValue::Int(offset) = call(
        &program,
        &zone,
        "getOffset",
        &["J"],
        "I",
        &[DexValue::Long(129_600_000)],
    ) else {
        panic!("the default zone has no offset");
    };
    assert_eq!(
        call(&program, &date, "getTimezoneOffset", &[], "I", &[]),
        DexValue::Int(-offset / 60_000)
    );

    let number = construct(
        &program,
        "Ljava/math/BigInteger;",
        &[STRING],
        &[string_value("300")],
    );
    assert_eq!(
        call(&program, &number, "byteValue", &[], "B", &[]),
        DexValue::Int(44)
    );
}
