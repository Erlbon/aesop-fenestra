use std::rc::Rc;

use super::super::*;
use super::helpers::*;

const TYPE_ARRAY: &str = "[Ljava/lang/reflect/Type;";

fn class_value(descriptor: &str) -> DexValue {
    DexValue::Reference(Rc::from(format!("Ljava/lang/Class;:{descriptor}")))
}

const TYPE_VARIABLE: &str = "Ljava/lang/reflect/TypeVariable;";
const GENERIC_DECLARATION: &str = "Ljava/lang/reflect/GenericDeclaration;";

fn method_value() -> DexValue {
    DexValue::Reference(Rc::from("Ljava/lang/reflect/Method;:Lfoo/Owner;:run:()V"))
}

fn parse(program: &DexProgram, signature: &str) -> Option<(Vec<DexValue>, DexValue)> {
    program
        .fw()
        .parse_generic_method_signature(signature, &method_value(), Vec::new())
}

fn invoke(
    program: &DexProgram,
    owner: &str,
    name: &str,
    return_type: &str,
    receiver: &DexValue,
) -> DexValue {
    let method = test_method(owner, name, return_type, &[]);
    match program.invoke_builtin_method(&method, Some(&test_invocation(vec![receiver.clone()]))) {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("{owner}.{name} should return a value, got {other:?}"),
    }
}

fn elements(program: &DexProgram, array: &DexValue) -> Vec<DexValue> {
    program.array_to_vec(array).expect("array")
}

fn raw_type(program: &DexProgram, parameterized: &DexValue) -> DexValue {
    invoke(
        program,
        "Ljava/lang/reflect/ParameterizedType;",
        "getRawType",
        "Ljava/lang/reflect/Type;",
        parameterized,
    )
}

fn type_arguments(program: &DexProgram, parameterized: &DexValue) -> Vec<DexValue> {
    let array = invoke(
        program,
        "Ljava/lang/reflect/ParameterizedType;",
        "getActualTypeArguments",
        TYPE_ARRAY,
        parameterized,
    );
    elements(program, &array)
}

fn bounds(program: &DexProgram, wildcard: &DexValue, name: &str) -> Vec<DexValue> {
    let array = invoke(
        program,
        "Ljava/lang/reflect/WildcardType;",
        name,
        TYPE_ARRAY,
        wildcard,
    );
    elements(program, &array)
}

// cite: libcore GenericSignatureParser.java#parseMethodTypeSignature, parseTypeArgument
// cite: libcore ParameterizedTypeImpl.java#getRawType, getActualTypeArguments
// cite: libcore WildcardTypeImpl.java#getUpperBounds, getLowerBounds
#[test]
fn generic_method_signature_models_parameterized_and_wildcard_types() {
    let program = DexProgram::new(Vec::new());

    let (parameters, return_type) = parse(
        &program,
        "(Ljava/util/List<Ljava/lang/String;>;I)Ljava/util/Map<Ljava/lang/String;+Ljava/lang/Number;>;",
    )
    .expect("signature");

    assert_eq!(parameters.len(), 2);
    assert_eq!(
        raw_type(&program, &parameters[0]),
        class_value("Ljava/util/List;")
    );
    assert_eq!(
        type_arguments(&program, &parameters[0]),
        vec![class_value("Ljava/lang/String;")]
    );
    assert_eq!(parameters[1], class_value("I"));
    assert_eq!(
        raw_type(&program, &return_type),
        class_value("Ljava/util/Map;")
    );
    let map_arguments = type_arguments(&program, &return_type);
    assert_eq!(map_arguments[0], class_value("Ljava/lang/String;"));
    assert_eq!(
        bounds(&program, &map_arguments[1], "getUpperBounds"),
        vec![class_value("Ljava/lang/Number;")]
    );
    assert!(bounds(&program, &map_arguments[1], "getLowerBounds").is_empty());
}

// cite: libcore GenericSignatureParser.java#parseTypeArgument
// cite: libcore WildcardTypeImpl.java#getUpperBounds, getLowerBounds
#[test]
fn generic_method_signature_unbounded_and_super_wildcards_bound_object() {
    let program = DexProgram::new(Vec::new());

    let (_, return_type) =
        parse(&program, "()Ljava/util/Map<*-Ljava/lang/Integer;>;").expect("signature");

    let arguments = type_arguments(&program, &return_type);
    assert_eq!(
        bounds(&program, &arguments[0], "getUpperBounds"),
        vec![class_value("Ljava/lang/Object;")]
    );
    assert!(bounds(&program, &arguments[0], "getLowerBounds").is_empty());
    assert_eq!(
        bounds(&program, &arguments[1], "getUpperBounds"),
        vec![class_value("Ljava/lang/Object;")]
    );
    assert_eq!(
        bounds(&program, &arguments[1], "getLowerBounds"),
        vec![class_value("Ljava/lang/Integer;")]
    );
}

// cite: libcore GenericSignatureParser.java#parseFieldTypeSignature
// cite: libcore GenericArrayTypeImpl.java#getGenericComponentType
#[test]
fn generic_method_signature_array_of_parameterized_type_is_a_generic_array() {
    let program = DexProgram::new(Vec::new());

    let (parameters, return_type) =
        parse(&program, "([Ljava/util/List<Ljava/lang/String;>;)V").expect("signature");

    assert_eq!(return_type, class_value("V"));
    let component = invoke(
        &program,
        "Ljava/lang/reflect/GenericArrayType;",
        "getGenericComponentType",
        "Ljava/lang/reflect/Type;",
        &parameters[0],
    );
    assert_eq!(
        raw_type(&program, &component),
        class_value("Ljava/util/List;")
    );
}

// cite: libcore GenericSignatureParser.java#parseClassTypeSignature
// cite: libcore ParameterizedTypeImpl.java#getOwnerType, getResolvedType
#[test]
fn generic_method_signature_member_class_keeps_its_parameterized_owner() {
    let program = DexProgram::new(Vec::new());

    let (_, return_type) =
        parse(&program, "()Lfoo/Outer<Ljava/lang/String;>.Inner;").expect("signature");

    assert_eq!(
        raw_type(&program, &return_type),
        class_value("Lfoo/Outer$Inner;")
    );
    assert!(type_arguments(&program, &return_type).is_empty());
    let owner = invoke(
        &program,
        "Ljava/lang/reflect/ParameterizedType;",
        "getOwnerType",
        "Ljava/lang/reflect/Type;",
        &return_type,
    );
    assert_eq!(raw_type(&program, &owner), class_value("Lfoo/Outer;"));
    assert_eq!(
        type_arguments(&program, &owner),
        vec![class_value("Ljava/lang/String;")]
    );
}

// cite: libcore GenericSignatureParser.java#parseOptFormalTypeParameters, parseFormalTypeParameter, parseTypeVariableSignature
// cite: libcore TypeVariableImpl.java#getBounds, getGenericDeclaration, getName
#[test]
fn generic_method_signature_declares_and_references_a_type_variable() {
    let program = DexProgram::new(Vec::new());

    let (parameters, return_type) =
        parse(&program, "<T:Ljava/lang/Number;>(TT;)TT;").expect("signature");

    assert_eq!(parameters[0], return_type);
    assert_eq!(
        invoke(
            &program,
            TYPE_VARIABLE,
            "getName",
            "Ljava/lang/String;",
            &return_type
        ),
        DexValue::String(Rc::from("T"))
    );
    assert_eq!(
        invoke(
            &program,
            TYPE_VARIABLE,
            "getGenericDeclaration",
            GENERIC_DECLARATION,
            &return_type
        ),
        method_value()
    );
    let bounds = invoke(
        &program,
        TYPE_VARIABLE,
        "getBounds",
        TYPE_ARRAY,
        &return_type,
    );
    assert_eq!(
        elements(&program, &bounds),
        vec![class_value("Ljava/lang/Number;")]
    );
}

// cite: libcore GenericSignatureParser.java#parseFormalTypeParameter
// cite: libcore TypeVariableImpl.java#getBounds
#[test]
fn generic_method_signature_type_variable_bound_may_refer_to_itself() {
    let program = DexProgram::new(Vec::new());

    let (_, return_type) =
        parse(&program, "<T::Ljava/lang/Comparable<TT;>;>()TT;").expect("signature");

    let bounds = invoke(
        &program,
        TYPE_VARIABLE,
        "getBounds",
        TYPE_ARRAY,
        &return_type,
    );
    let comparable = elements(&program, &bounds)[0].clone();
    assert_eq!(
        raw_type(&program, &comparable),
        class_value("Ljava/lang/Comparable;")
    );
    assert_eq!(type_arguments(&program, &comparable), vec![return_type]);
}

// cite: libcore TypeVariableImpl.java#resolve, findFormalVar
// cite: libcore GenericSignatureParser.java#parseForClass
#[test]
fn generic_method_signature_resolves_a_class_type_variable_in_an_outer_scope() {
    let program = DexProgram::new(Vec::new());
    let class = class_value("Lfoo/Owner;");
    let scope = program
        .fw()
        .parse_generic_class_type_parameters(
            "<E:Ljava/lang/Object;>Ljava/lang/Object;",
            &class,
            Vec::new(),
        )
        .expect("class signature");
    let class_variable = scope[0].variables[0].1.clone();

    let (_, return_type) = program
        .fw()
        .parse_generic_method_signature("()Ljava/util/List<TE;>;", &method_value(), scope)
        .expect("signature");

    let resolved = type_arguments(&program, &return_type)[0].clone();
    assert_eq!(resolved, class_variable);
    assert_eq!(
        invoke(
            &program,
            TYPE_VARIABLE,
            "getGenericDeclaration",
            GENERIC_DECLARATION,
            &resolved
        ),
        class
    );
}

// cite: libcore TypeVariableImpl.java#equals
#[test]
fn type_variable_equals_compares_name_and_declaration() {
    let program = DexProgram::new(Vec::new());
    let (_, first) = parse(&program, "<T:Ljava/lang/Object;>()TT;").expect("first");
    let (_, same) = parse(&program, "<T:Ljava/lang/Object;>()TT;").expect("same");
    let (_, other) = parse(&program, "<U:Ljava/lang/Object;>()TU;").expect("other");
    let equals = |left: &DexValue, right: &DexValue| {
        let method = test_method(
            "Llibcore/reflect/TypeVariableImpl;",
            "equals",
            "Z",
            &["Ljava/lang/Object;"],
        );
        program.invoke_builtin_method(
            &method,
            Some(&test_invocation(vec![left.clone(), right.clone()])),
        )
    };

    assert_eq!(equals(&first, &same), Some(DexExecutionResult::Int(1)));
    assert_eq!(equals(&first, &other), Some(DexExecutionResult::Int(0)));
}

// cite: libcore GenericSignatureParser.java#parseTypeVariableSignature
// cite: libcore TypeVariableImpl.java#resolve
#[test]
fn generic_method_signature_with_an_undeclared_type_variable_is_a_missing_primitive() {
    let program = DexProgram::new(Vec::new());

    assert_eq!(parse(&program, "()Ljava/util/List<TX;>;"), None);
}
