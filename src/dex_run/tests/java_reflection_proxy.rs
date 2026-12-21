use std::rc::Rc;

use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;

const RECORDING: &str = "Lwinedroid/tests/RecordingHandler;";
const CONSTANT: &str = "Lwinedroid/tests/ConstantHandler;";
const OBJECT: &str = "Ljava/lang/Object;";
const METHOD: &str = "Ljava/lang/reflect/Method;";

fn invoke_method(registers: u16, code: Vec<Op>) -> TestMethod {
    TestMethod {
        name: "invoke",
        return_type: OBJECT,
        parameters: &[OBJECT, METHOD, "[Ljava/lang/Object;"],
        constructor: false,
        registers,
        code,
    }
}

fn handler_program() -> DexProgram {
    let recording = build_dex(&TestClass {
        descriptor: RECORDING,
        superclass: OBJECT,
        static_fields: &[("lastMethod", METHOD), ("lastArgs", "[Ljava/lang/Object;")],
        methods: vec![invoke_method(
            5,
            vec![
                Op::SputObject(3, "lastMethod"),
                Op::SputObject(4, "lastArgs"),
                Op::Const4(0, 0),
                Op::ReturnObject(0),
            ],
        )],
    });
    let constant = build_dex(&TestClass {
        descriptor: CONSTANT,
        superclass: OBJECT,
        static_fields: &[],
        methods: vec![invoke_method(
            5,
            vec![Op::ConstString(0, "proxied"), Op::ReturnObject(0)],
        )],
    });
    let parse = |name: &str, bytes: Vec<u8>| crate::dex::parse_dex_file(name, bytes).expect("dex");
    DexProgram::new(vec![
        parse("recording.dex", recording),
        parse("constant.dex", constant),
    ])
}

fn class_reference(descriptor: &str) -> DexValue {
    DexValue::Reference(Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
}

fn new_proxy(program: &DexProgram, handler_class: &str, interfaces: &[&str]) -> DexValue {
    let handler = program.allocate_object_descriptor(handler_class);
    let classes = interfaces
        .iter()
        .map(|name| class_reference(name))
        .collect();
    let array = program.allocate_filled_array("[Ljava/lang/Class;".to_owned(), classes);
    let result = program
        .fw()
        .proxy_new_instance(&test_invocation(vec![DexValue::Null, array, handler]))
        .expect("proxy creation");
    let DexExecutionResult::Value(proxy) = result else {
        panic!("newProxyInstance should return the proxy, got {result:?}");
    };
    proxy
}

fn call(
    program: &DexProgram,
    proxy: &DexValue,
    owner: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexExecutionResult {
    let method = test_method(owner, name, return_type, parameters);
    let mut all = vec![proxy.clone()];
    all.extend(arguments);
    program
        .fw()
        .proxy_invoke_call(&method, &test_invocation(all), 0)
        .expect("proxy dispatch")
        .expect("receiver should be a proxy")
}

fn static_field(program: &DexProgram, class: &str, name: &str, ty: &str) -> DexValue {
    program
        .fw()
        .read_static_field(&DexFieldId {
            class_descriptor: class.to_owned(),
            type_descriptor: ty.to_owned(),
            name: name.to_owned(),
        })
        .expect("static field")
}

fn exception_class(result: &DexExecutionResult) -> String {
    let DexExecutionResult::Throw(DexValue::Object(object)) = result else {
        panic!("expected a thrown exception, got {result:?}");
    };
    object.class_descriptor.to_string()
}

// cite: libcore Proxy.java#newProxyInstance, invoke
// cite: art entrypoint_utils.cc#InvokeProxyInvocationHandler
#[test]
fn proxy_passes_method_and_boxed_arguments_to_the_handler() {
    let program = handler_program();
    let proxy = new_proxy(&program, RECORDING, &["Ljava/lang/Comparable;"]);
    let argument = DexValue::String(Rc::from("other"));

    let result = call(
        &program,
        &proxy,
        "Ljava/lang/Comparable;",
        "compareTo",
        "I",
        &[OBJECT],
        vec![argument.clone()],
    );

    assert_eq!(exception_class(&result), "Ljava/lang/NullPointerException;");
    assert_eq!(
        static_field(&program, RECORDING, "lastMethod", METHOD),
        DexValue::Reference(Rc::from(
            "Ljava/lang/reflect/Method;:Ljava/lang/Comparable;:compareTo:(Ljava/lang/Object;)I"
        ))
    );
    let arguments = static_field(&program, RECORDING, "lastArgs", "[Ljava/lang/Object;");
    assert_eq!(program.array_to_vec(&arguments), Some(vec![argument]));
}

// cite: art entrypoint_utils.cc#InvokeProxyInvocationHandler
#[test]
fn proxy_passes_null_arguments_for_no_arg_methods_and_ignores_void_results() {
    let program = handler_program();
    let proxy = new_proxy(&program, RECORDING, &["Ljava/lang/Runnable;"]);

    let result = call(
        &program,
        &proxy,
        "Ljava/lang/Runnable;",
        "run",
        "V",
        &[],
        vec![],
    );

    assert_eq!(result, DexExecutionResult::Void);
    assert_eq!(
        static_field(&program, RECORDING, "lastArgs", "[Ljava/lang/Object;"),
        DexValue::Null
    );
}

// cite: libcore Proxy.java#getMethods
// cite: art entrypoint_utils.cc#InvokeProxyInvocationHandler
#[test]
fn proxy_routes_object_to_string_and_returns_the_handler_result() {
    let program = handler_program();
    let proxy = new_proxy(&program, CONSTANT, &["Ljava/lang/Runnable;"]);

    let result = call(
        &program,
        &proxy,
        OBJECT,
        "toString",
        "Ljava/lang/String;",
        &[],
        vec![],
    );

    assert_eq!(
        result,
        DexExecutionResult::Value(DexValue::String(Rc::from("proxied")))
    );
}

// cite: libcore Object.java#getClass
#[test]
fn proxy_leaves_final_object_methods_to_the_runtime() {
    let program = handler_program();
    let proxy = new_proxy(&program, CONSTANT, &["Ljava/lang/Runnable;"]);
    let method = test_method(OBJECT, "getClass", "Ljava/lang/Class;", &[]);

    let dispatched = program
        .fw()
        .proxy_invoke_call(&method, &test_invocation(vec![proxy]), 0)
        .expect("proxy dispatch");

    assert_eq!(dispatched, None);
}

// cite: libcore Proxy.java#newProxyInstance, isProxyClass, getInvocationHandler
#[test]
fn proxy_instance_is_assignable_to_its_interfaces_and_exposes_its_handler() {
    let program = handler_program();
    let handler = program.allocate_object_descriptor(CONSTANT);
    let classes = vec![class_reference("Ljava/lang/Runnable;")];
    let array = program.allocate_filled_array("[Ljava/lang/Class;".to_owned(), classes);
    let proxy = match program
        .fw()
        .proxy_new_instance(&test_invocation(vec![
            DexValue::Null,
            array,
            handler.clone(),
        ]))
        .expect("proxy creation")
    {
        DexExecutionResult::Value(proxy) => proxy,
        other => panic!("unexpected {other:?}"),
    };
    let DexValue::Object(object) = &proxy else {
        panic!("proxy should be an object");
    };

    assert!(program.value_matches_type(&proxy, "Ljava/lang/Runnable;"));
    assert!(program.value_matches_type(&proxy, "Ljava/lang/reflect/Proxy;"));
    assert!(!program.value_matches_type(&proxy, "Ljava/lang/Comparable;"));
    assert_eq!(
        program
            .fw()
            .proxy_is_proxy_class(&test_invocation(vec![class_reference(
                &object.class_descriptor
            )])),
        Some(1)
    );
    assert_eq!(
        program
            .fw()
            .proxy_get_invocation_handler(&test_invocation(vec![proxy]))
            .expect("handler lookup"),
        DexExecutionResult::Value(handler)
    );
}

// cite: libcore Proxy.java#ProxyClassFactory
#[test]
fn proxy_rejects_a_class_that_is_not_an_interface() {
    let program = handler_program();
    let handler = program.allocate_object_descriptor(CONSTANT);
    let array = program.allocate_filled_array(
        "[Ljava/lang/Class;".to_owned(),
        vec![class_reference("Ljava/lang/String;")],
    );

    let result = program
        .fw()
        .proxy_new_instance(&test_invocation(vec![DexValue::Null, array, handler]))
        .expect("proxy creation");

    assert_eq!(
        exception_class(&result),
        "Ljava/lang/IllegalArgumentException;"
    );
}

// cite: libcore Method.java#invoke
// cite: art entrypoint_utils.cc#InvokeProxyInvocationHandler
#[test]
fn method_invoke_on_a_proxy_dispatches_to_the_handler() {
    let program = handler_program();
    let proxy = new_proxy(&program, CONSTANT, &["Ljava/lang/Runnable;"]);
    let method = DexValue::Reference(Rc::from(
        "Ljava/lang/reflect/Method;:Ljava/lang/Object;:toString:()Ljava/lang/String;",
    ));

    let result = program
        .fw()
        .reflect_method_invoke_dex(&test_invocation(vec![method, proxy, DexValue::Null]), 0)
        .expect("Method.invoke");

    assert_eq!(
        result,
        Some(DexExecutionResult::Value(DexValue::String(Rc::from(
            "proxied"
        ))))
    );
}
