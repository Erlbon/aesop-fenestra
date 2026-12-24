use std::collections::BTreeSet;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::dex::{DexClassDef, DexFile};
use crate::framework::{FrameworkClassSpec, FrameworkRegistry, ACC_ABSTRACT};
use crate::java_library;

const ACC_NATIVE: u32 = 0x100;

fn is_found(
    library: &DexFile,
    class_descriptor: &str,
    in_library: impl Fn(&DexClassDef) -> bool,
    in_ours: impl Fn(&FrameworkClassSpec) -> bool,
) -> bool {
    let mut remaining = vec!["Ljava/lang/Object;", class_descriptor];
    while let Some(class_descriptor) = remaining.pop() {
        if let Some(class) = library.find_class(class_descriptor) {
            if in_library(class) {
                return true;
            }
            remaining.extend(class.superclass_descriptor.as_deref());
            remaining.extend(class.interface_descriptors.iter().map(String::as_str));
        } else if let Some(class) = FrameworkRegistry::global().class(class_descriptor) {
            if in_ours(class) {
                return true;
            }
            remaining.extend(class.superclass);
            if class.modifiers & ACC_ABSTRACT != 0 {
                remaining.extend(class.interfaces);
            }
        }
    }
    false
}

fn method_is_found(library: &DexFile, method: &DexMethodId) -> bool {
    let proto = method.proto.descriptor();
    is_found(
        library,
        &method.class_descriptor,
        |class| {
            class
                .direct_methods
                .iter()
                .chain(&class.virtual_methods)
                .filter(|defined| {
                    defined.access_flags & ACC_NATIVE == 0
                        || FrameworkRegistry::global()
                            .method(&class.descriptor, &method.name, &proto)
                            .is_some()
                })
                .filter_map(|defined| library.method(defined.method_index).ok())
                .any(|defined| defined.name == method.name && defined.proto == method.proto)
        },
        |class| {
            class
                .methods
                .iter()
                .any(|spec| spec.name == method.name && spec.proto == proto)
        },
    )
}

fn field_is_found(library: &DexFile, field: &DexFieldId) -> bool {
    is_found(
        library,
        &field.class_descriptor,
        |class| {
            class
                .static_fields
                .iter()
                .chain(&class.instance_fields)
                .filter_map(|defined| library.field(defined.field_index).ok())
                .any(|defined| {
                    defined.name == field.name && defined.type_descriptor == field.type_descriptor
                })
        },
        |class| {
            let ours = class
                .static_fields
                .iter()
                .map(|spec| (spec.name, spec.type_descriptor))
                .chain(
                    class
                        .instance_fields
                        .iter()
                        .map(|spec| (spec.name, spec.type_descriptor)),
                );
            class.enum_constants.contains(&field.name.as_str())
                || ours
                    .into_iter()
                    .any(|ours| ours == (field.name.as_str(), field.type_descriptor.as_str()))
        },
    )
}

#[test]
fn everything_the_library_uses_exists() {
    let library = java_library::dex_file();
    let methods = (0..)
        .map_while(|index| library.method(index).ok())
        .filter(|method| !method.class_descriptor.starts_with('['))
        .filter(|method| !method_is_found(library, method))
        .map(|method| format!("{} {}", method.class_descriptor, method.display_signature()));
    let fields = (0..)
        .map_while(|index| library.field(index).ok())
        .filter(|field| !field_is_found(library, field))
        .map(|field| {
            format!(
                "{} {}:{}",
                field.class_descriptor, field.name, field.type_descriptor
            )
        });
    let missing: BTreeSet<String> = methods.chain(fields).collect();

    assert_eq!(missing, BTreeSet::new());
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

// cite: libcore Logger.java#getLogger, isLoggable, addHandler, warning, fine
// cite: libcore StreamHandler.java#StreamHandler, flush
// cite: libcore LogManager.java#readConfiguration
#[test]
fn a_logger_writes_to_its_handler_from_the_level_android_sets() {
    const LOGGER: &str = "Ljava/util/logging/Logger;";
    const LEVEL: &str = "Ljava/util/logging/Level;";
    const HANDLER: &str = "Ljava/util/logging/Handler;";
    let formatter = TestClass {
        descriptor: "Ltest/MessageOnly;",
        superclass: "Ljava/util/logging/Formatter;",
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
                name: "format",
                return_type: "Ljava/lang/String;",
                parameters: &["Ljava/util/logging/LogRecord;"],
                constructor: false,
                registers: 2,
                code: vec![
                    Op::InvokeVirtual {
                        owner: "Ljava/util/logging/LogRecord;",
                        name: "getMessage",
                        return_type: "Ljava/lang/String;",
                        parameters: &[],
                        registers: &[1],
                    },
                    Op::MoveResultObject(1),
                    Op::ReturnObject(1),
                ],
            },
        ],
    };
    let dex_file = crate::dex::parse_dex_file("classes.dex", build_dex(&formatter))
        .expect("formatter dex should parse");
    let program = DexProgram::new(vec![dex_file]);
    let logger = call_static(
        &program,
        LOGGER,
        "getLogger",
        &[STRING],
        LOGGER,
        &[string_value("com.example")],
    );
    let loggable = |level: &str| {
        let level = call_static(
            &program,
            LEVEL,
            "parse",
            &[STRING],
            LEVEL,
            &[string_value(level)],
        );
        call(&program, &logger, "isLoggable", &[LEVEL], "Z", &[level])
    };
    assert_eq!(loggable("INFO"), DexValue::Int(1));
    assert_eq!(loggable("FINE"), DexValue::Int(0));

    let output = construct(&program, "Ljava/io/ByteArrayOutputStream;", &[], &[]);
    let formatter = construct(&program, "Ltest/MessageOnly;", &[], &[]);
    let handler = construct(
        &program,
        "Ljava/util/logging/StreamHandler;",
        &["Ljava/io/OutputStream;", "Ljava/util/logging/Formatter;"],
        &[output.clone(), formatter],
    );
    call(
        &program,
        &logger,
        "addHandler",
        &[HANDLER],
        "V",
        std::slice::from_ref(&handler),
    );
    for (name, message) in [("warning", "disk is full"), ("fine", "step 7")] {
        call(
            &program,
            &logger,
            name,
            &[STRING],
            "V",
            &[string_value(message)],
        );
    }
    call(&program, &handler, "flush", &[], "V", &[]);

    assert_eq!(text(&program, &output), "disk is full");
}

// cite: art interpreter_common.h#DoCall
#[test]
fn only_the_library_gives_way_to_a_method_the_engine_has_itself() {
    let registry = TestClass {
        descriptor: "Landroidx/lifecycle/LifecycleRegistry;",
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![TestMethod {
            name: "handleLifecycleEvent",
            return_type: "V",
            parameters: &["Landroidx/lifecycle/Lifecycle$Event;"],
            constructor: false,
            registers: 2,
            code: vec![Op::ReturnVoid],
        }],
    };
    let dex_file = crate::dex::parse_dex_file("classes.dex", build_dex(&registry))
        .expect("app dex should parse");
    let program = DexProgram::new(vec![dex_file]);
    let app_method = test_method(
        "Landroidx/lifecycle/LifecycleRegistry;",
        "handleLifecycleEvent",
        "V",
        &["Landroidx/lifecycle/Lifecycle$Event;"],
    );
    let library_method = test_method(
        "Ljava/lang/Integer;",
        "valueOf",
        "Ljava/lang/Integer;",
        &["I"],
    );

    assert!(program.fw().has_dex_method_code(&app_method));
    assert!(!program.fw().has_dex_method_code(&library_method));
}
