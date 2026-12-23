use std::rc::Rc;

use super::super::*;
use super::helpers::*;

const CONTRACT: &str = "Lwinedroid/tests/ClassNewInstanceContract;";

fn contract_program() -> DexProgram {
    let dex_file = crate::dex::parse_dex_file(
        "class_new_instance_contract.dex",
        include_bytes!("fixtures/class_new_instance_contract.dex").to_vec(),
    )
    .expect("contract DEX should parse");
    DexProgram::new(vec![dex_file])
}

fn class_reference(descriptor: &str) -> DexValue {
    DexValue::Reference(Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
}

fn method_reference_for(program: &DexProgram, name: &str, declared_only: bool) -> DexValue {
    let methods = program
        .fw()
        .class_get_methods(
            &test_invocation(vec![class_reference(CONTRACT)]),
            declared_only,
        )
        .expect("class methods");
    let references = program.array_to_vec(&methods).expect("method array");
    references
        .into_iter()
        .find(|reference| {
            matches!(reference, DexValue::Reference(text)
                if text.starts_with(&format!("Ljava/lang/reflect/Method;:{CONTRACT}:{name}:")))
        })
        .unwrap_or_else(|| panic!("method {name} should be listed"))
}

// cite: libcore Class.java#getDeclaredMethods, getMethods
// The fixture class declares public static methods (see ClassNewInstanceContract.java) and a
// constructor; constructors and the class initialiser are not Methods.
#[test]
fn class_get_methods_lists_dex_methods_with_their_prototype() {
    let program = contract_program();
    for declared_only in [true, false] {
        let reference = method_reference_for(&program, "interfaceType", declared_only);
        assert_eq!(
            reference,
            DexValue::Reference(Rc::from(format!(
                "Ljava/lang/reflect/Method;:{CONTRACT}:interfaceType:()I"
            )))
        );
    }
    let methods = program
        .fw()
        .class_get_methods(&test_invocation(vec![class_reference(CONTRACT)]), true)
        .expect("class methods");
    for reference in program.array_to_vec(&methods).expect("method array") {
        let DexValue::Reference(text) = reference else {
            panic!("method reference expected");
        };
        assert!(!text.contains(":<init>:") && !text.contains(":<clinit>:"));
    }
}

// cite: libcore Method.java#getName, getReturnType, getParameterTypes, getDeclaringClass
#[test]
fn method_accessors_read_the_prototype_of_a_dex_method() {
    let program = contract_program();
    let reference = method_reference_for(&program, "interfaceType", true);
    let invocation = test_invocation(vec![reference]);

    assert_eq!(
        crate::framework::java::lang::reflect_impl::reflect_method_get_name(&invocation),
        Some("interfaceType".to_owned())
    );
    assert_eq!(
        program.fw().reflect_method_get_return_type(&invocation),
        Some(class_reference("I"))
    );
    let parameters = program
        .fw()
        .reflect_method_get_parameter_types(&invocation)
        .expect("parameter types");
    assert_eq!(program.array_to_vec(&parameters), Some(Vec::new()));
    assert_eq!(
        crate::framework::java::lang::reflect_impl::reflect_method_get_declaring_class(&invocation),
        Some(class_reference(CONTRACT))
    );
    // ACC_PUBLIC | ACC_STATIC, as written in ClassNewInstanceContract.java.
    assert_eq!(
        program.fw().reflect_method_get_modifiers(&invocation),
        Some(0x0009)
    );
}

// cite: libcore Method.java#invoke
// Reflective invocation of a static method returns what the method returns, boxed.
#[test]
fn method_invoke_runs_the_dex_method_and_boxes_the_result() {
    let program = contract_program();
    let reference = method_reference_for(&program, "interfaceType", true);
    let direct = {
        let method = DexMethodId {
            class_descriptor: CONTRACT.to_owned(),
            name: "interfaceType".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "I".to_owned(),
                return_type: "I".to_owned(),
                parameters: Vec::new(),
            },
        };
        let resolved = program
            .resolve_exact_method(&method)
            .expect("resolve")
            .expect("method exists");
        program
            .execute_method(None, &resolved, None, 0)
            .expect("direct execution")
    };
    let DexExecutionResult::Int(expected) = direct else {
        panic!("interfaceType returns an int: {direct:?}");
    };

    let arguments = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), Vec::new());
    let result = program
        .fw()
        .reflect_method_invoke_dex(
            &test_invocation(vec![reference, DexValue::Null, arguments]),
            0,
        )
        .expect("invoke should execute");
    assert_eq!(
        result,
        Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
            format!("Ljava/lang/Integer;:{expected}")
        ))))
    );
}

// cite: libcore Class.java#isEnum (getSuperclass() == Enum.class)
#[test]
fn class_is_enum_is_false_for_ordinary_and_enum_base_classes() {
    let program = contract_program();
    for descriptor in [CONTRACT, "Ljava/lang/Enum;", "Ljava/lang/String;"] {
        assert_eq!(
            program
                .fw()
                .class_is_enum(&test_invocation(vec![class_reference(descriptor)])),
            Some(0),
            "{descriptor}"
        );
    }
}

// cite: libcore Class.java#getDeclaredClasses
// A class without a MemberClasses annotation has no member classes.
#[test]
fn class_get_declared_classes_is_empty_without_member_classes_annotation() {
    let program = contract_program();
    let classes = program
        .fw()
        .class_get_declared_classes(&test_invocation(vec![class_reference(CONTRACT)]))
        .expect("declared classes");
    assert_eq!(program.array_to_vec(&classes), Some(Vec::new()));
}

// cite: art dex_file_annotations.cc#GetDeclaringClass
// A class without an EnclosingClass annotation has no declaring class.
#[test]
fn class_get_declaring_class_is_null_without_enclosing_class_annotation() {
    let program = contract_program();
    assert_eq!(
        program
            .fw()
            .class_get_declaring_class(&test_invocation(vec![class_reference(CONTRACT)])),
        Some(DexValue::Null)
    );
}

// cite: libcore Class.java#getEnclosingClass
// A top-level class has no enclosing class.
#[test]
fn class_get_enclosing_class_is_null_for_top_level_class() {
    let program = contract_program();
    assert_eq!(
        program
            .fw()
            .class_get_enclosing_class(&test_invocation(vec![class_reference(CONTRACT)])),
        Some(DexValue::Null)
    );
}

// cite: libcore Class.java#getTypeParameters, getGenericSignatureAnnotation
#[test]
fn class_get_type_parameters_is_empty_for_a_class_without_generic_signature() {
    let program = contract_program();

    let parameters = program
        .fw()
        .class_get_type_parameters(&test_invocation(vec![class_reference(CONTRACT)]))
        .expect("type parameters");

    assert_eq!(program.array_to_vec(&parameters), Some(Vec::new()));
}

fn get_method_result(
    program: &DexProgram,
    descriptor: &str,
    name: &str,
    declared_only: bool,
) -> Option<DexExecutionResult> {
    let parameters = program.allocate_filled_array("[Ljava/lang/Class;".to_owned(), Vec::new());
    program.fw().class_get_method_reference(
        &test_invocation(vec![
            class_reference(descriptor),
            DexValue::String(Rc::from(name)),
            parameters,
        ]),
        declared_only,
    )
}

// cite: libcore Class.java#getMethod, getDeclaredMethod, getPublicMethodRecursive
#[test]
fn class_get_method_finds_framework_methods_with_their_prototype() {
    let program = DexProgram::new(Vec::new());
    for declared_only in [true, false] {
        assert_eq!(
            get_method_result(
                &program,
                "Landroid/view/Display;",
                "getRotation",
                declared_only
            ),
            Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
                "Ljava/lang/reflect/Method;:Landroid/view/Display;:getRotation:()I"
            ))))
        );
    }
}

// cite: libcore Class.java#getMethod (a framework method we do not model is a missing primitive)
#[test]
fn class_get_method_of_unmodelled_framework_method_is_a_missing_primitive() {
    let program = DexProgram::new(Vec::new());
    assert_eq!(
        get_method_result(
            &program,
            "Landroid/view/Display;",
            "noSuchMethodAnywhere",
            false
        ),
        None
    );
}

// cite: libcore Class.java#getMethod (NoSuchMethodException: getName() + "." + name + " " + Arrays.toString(parameterTypes))
#[test]
fn class_get_method_of_missing_dex_method_throws_no_such_method() {
    let program = contract_program();
    let Some(DexExecutionResult::Throw(exception)) =
        get_method_result(&program, CONTRACT, "noSuchMethodAnywhere", false)
    else {
        panic!("missing DEX method should throw");
    };
    assert_eq!(
        value_class_descriptor(&exception),
        Some("Ljava/lang/NoSuchMethodException;")
    );
}

// cite: libcore Method.java#invoke
#[test]
fn method_invoke_runs_a_framework_method_and_boxes_the_result() {
    let program = DexProgram::new(Vec::new());
    let Some(DexExecutionResult::Value(method)) =
        get_method_result(&program, "Landroid/view/Display;", "getRotation", false)
    else {
        panic!("getRotation should resolve");
    };
    let display = DexValue::Reference(Rc::from("Landroid/view/Display;.bootstrap"));
    let arguments = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), Vec::new());
    let result = program
        .fw()
        .reflect_method_invoke_dex(&test_invocation(vec![method, display, arguments]), 0)
        .expect("invoke should execute");
    assert_eq!(
        result,
        Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
            "Ljava/lang/Integer;:0"
        ))))
    );
}

// cite: libcore Class.java#getMethod, isRecord
#[test]
fn class_get_method_finds_is_record_on_class() {
    let program = DexProgram::new(Vec::new());
    assert_eq!(
        get_method_result(&program, "Ljava/lang/Class;", "isRecord", false),
        Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
            "Ljava/lang/reflect/Method;:Ljava/lang/Class;:isRecord:()Z"
        ))))
    );
}

// cite: libcore Method.java#invoke
#[test]
fn method_invoke_runs_a_static_framework_method_with_a_const_zero_receiver() {
    let program = DexProgram::new(Vec::new());
    let method = DexValue::Reference(Rc::from(
        "Ljava/lang/reflect/Method;:Landroid/os/Handler;:createAsync:(Landroid/os/Looper;)Landroid/os/Handler;",
    ));
    let looper = DexValue::Reference(Rc::from("Landroid/os/Looper;:main"));
    let arguments = program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), vec![looper]);
    let result = program
        .fw()
        .reflect_method_invoke_dex(
            &test_invocation(vec![method, DexValue::Int(0), arguments]),
            0,
        )
        .expect("invoke should execute");
    assert!(matches!(result, Some(DexExecutionResult::Value(_))));
}
