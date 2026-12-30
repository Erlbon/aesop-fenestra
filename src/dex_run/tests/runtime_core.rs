use super::super::*;
use super::helpers::*;
use crate::dex_interpreter::DexInvokeKind;

#[test]
fn normalizes_dot_class_name_to_descriptor() {
    assert_eq!(
        normalize_class_name("com.example.MainActivity"),
        "Lcom/example/MainActivity;"
    );
}

#[test]
fn leaves_descriptor_class_name_unchanged() {
    assert_eq!(
        normalize_class_name("Lcom/example/MainActivity;"),
        "Lcom/example/MainActivity;"
    );
}

#[test]
fn dispatches_interface_invokes_to_object_receiver_class() {
    let method = DexMethodId {
        class_descriptor: "Lk8/a;".to_owned(),
        name: "invoke".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let invocation = DexInvocation {
        kind: DexInvokeKind::Interface,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0],
        arguments: smallvec::smallvec![DexValue::Object(DexObjectRef {
            id: 7,
            class_descriptor: std::rc::Rc::from("Landroidx/compose/foundation/style/c;"),
        })],
    };

    let receiver = receiver_dispatch_descriptor(&invocation).expect("method should dispatch");

    assert_eq!(receiver, "Landroidx/compose/foundation/style/c;");
    assert_eq!(method.name, "invoke");
    assert_eq!(method.proto.descriptor(), "()Ljava/lang/Object;");
}

#[test]
fn object_hash_code_is_marked_for_virtual_receiver_dispatch() {
    let method = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "hashCode".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        },
    };

    assert!(java_lang_object_virtual_method(&method));
}

#[derive(Clone)]
struct NullAssertTestResolver {
    allocated_type: &'static str,
    constructor_owner: &'static str,
    constructor_name: &'static str,
    constructor_parameters: &'static [&'static str],
    allocated_is_throwable: bool,
    constructor_owner_matches: bool,
}

impl Default for NullAssertTestResolver {
    fn default() -> Self {
        Self {
            allocated_type: "Ljava/lang/NullPointerException;",
            constructor_owner: "Ljava/lang/NullPointerException;",
            constructor_name: "<init>",
            constructor_parameters: &[],
            allocated_is_throwable: true,
            constructor_owner_matches: true,
        }
    }
}

impl NullAssertResolver for NullAssertTestResolver {
    fn resolve_null_assert_type(&self, _dex_file_index: usize, type_index: u32) -> Option<String> {
        (type_index == 0x0042).then(|| self.allocated_type.to_owned())
    }

    fn resolve_null_assert_method(
        &self,
        _dex_file_index: usize,
        method_index: u32,
    ) -> Option<std::rc::Rc<DexMethodId>> {
        (method_index == 0x0077).then(|| {
            std::rc::Rc::new(DexMethodId {
                class_descriptor: self.constructor_owner.to_owned(),
                name: self.constructor_name.to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "V".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: self
                        .constructor_parameters
                        .iter()
                        .map(|descriptor| (*descriptor).to_owned())
                        .collect(),
                },
            })
        })
    }

    fn null_assert_descriptor_matches(&self, candidate: &str, target: &str) -> bool {
        candidate == target
            || (candidate == self.allocated_type
                && target == "Ljava/lang/Throwable;"
                && self.allocated_is_throwable)
            || (candidate == self.allocated_type
                && target == self.constructor_owner
                && self.constructor_owner_matches)
    }
}

fn null_assert_test_method(parameters: &[&str]) -> ResolvedMethod {
    ResolvedMethod {
        dex_file_index: 0,
        dex_file_name: "test.dex".to_owned(),
        class_descriptor: "Lexample/Checks;".to_owned(),
        encoded_method: DexEncodedMethod {
            method_index: 0,
            access_flags: DEX_ACC_STATIC,
            code_offset: 1,
            kind: crate::dex::DexMethodKind::Direct,
        },
        method: DexMethodId {
            class_descriptor: "Lexample/Checks;".to_owned(),
            name: "requireReference".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: parameters
                    .iter()
                    .map(|descriptor| (*descriptor).to_owned())
                    .collect(),
            },
        },
        has_host_observer: false,
    }
}

fn null_assert_test_code(
    registers_size: u16,
    ins_size: u16,
    guarded_register: u16,
    exception_register: u16,
) -> DexCodeItem {
    DexCodeItem {
        registers_size,
        ins_size,
        outs_size: 1,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: vec![
            0x0038 | (guarded_register << 8),
            0x0003,
            0x000e,
            0x0022 | (exception_register << 8),
            0x0042,
            0x1070,
            0x0077,
            exception_register & 0x000f,
            0x0027 | (exception_register << 8),
        ],
        try_blocks: Vec::new(),
    }
}

#[derive(Default)]
struct NullAssertExecutionHandler {
    allocated: Option<DexNewInstance>,
    invocation: Option<DexInvocation>,
}

impl DexInvocationHandler for NullAssertExecutionHandler {
    fn invoke(&mut self, invocation: DexInvocation) -> Result<DexInvocationResult> {
        self.invocation = Some(invocation);
        Ok(DexInvocationResult::Void)
    }

    fn allocate_object(&mut self, instance: DexNewInstance) -> Result<DexValue> {
        self.allocated = Some(instance);
        Ok(DexValue::Object(DexObjectRef {
            id: 0x42,
            class_descriptor: std::rc::Rc::from("Ljava/lang/NullPointerException;"),
        }))
    }
}

fn execute_null_assert_test_code(
    argument: DexValue,
) -> (DexExecutionResult, NullAssertExecutionHandler) {
    let code = null_assert_test_code(1, 1, 0, 0);
    let mut handler = NullAssertExecutionHandler::default();
    let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
        &code,
        Some(&[argument]),
        &mut handler,
        0,
    )
    .expect("null-assert test code should execute");

    (result, handler)
}

struct NullAssertFrameShortcutHandler {
    resolved: ResolvedMethod,
    observation: Option<(DexInvokeKind, usize, bool)>,
}

impl DexInvocationHandler for NullAssertFrameShortcutHandler {
    fn invoke(&mut self, _invocation: DexInvocation) -> Result<DexInvocationResult> {
        Err(FenestraError::new(
            "null-assert frame test unexpectedly materialized its invocation",
        ))
    }

    fn invoke_from_frame(
        &mut self,
        invocation: DexInvocationFrame<'_>,
    ) -> Result<DexInvocationResult> {
        let shortcut_applies = null_assert_shortcut_applies(&invocation, &self.resolved, 0)?;
        self.observation = Some((
            invocation.kind(),
            invocation.argument_count(),
            shortcut_applies,
        ));
        Ok(DexInvocationResult::Void)
    }
}

fn null_assert_materialized_invocation(
    kind: DexInvokeKind,
    arguments: Vec<DexValue>,
) -> DexInvocation {
    let argument_registers = (0..arguments.len())
        .map(|index| u16::try_from(index).expect("test argument register should fit"))
        .collect();
    DexInvocation {
        kind,
        range: false,
        method_index: 0x0077,
        argument_registers,
        arguments: arguments.into_iter().collect(),
    }
}

fn execute_null_assert_frame_invocation(
    opcode: u16,
    argument_count: u16,
    arguments: &[DexValue],
) -> (DexExecutionResult, Option<(DexInvokeKind, usize, bool)>) {
    let code = DexCodeItem {
        registers_size: argument_count,
        ins_size: argument_count,
        outs_size: argument_count,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: vec![
            opcode | (argument_count << 12),
            0x0077,
            if argument_count == 2 { 0x0010 } else { 0 },
            0x000e,
        ],
        try_blocks: Vec::new(),
    };
    let mut handler = NullAssertFrameShortcutHandler {
        resolved: null_assert_test_method(&["Ljava/lang/Object;"]),
        observation: None,
    };
    let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
        &code,
        Some(arguments),
        &mut handler,
        0,
    )
    .expect("null-assert frame invocation should execute");

    (result, handler.observation)
}

// cite: art interpreter_switch_impl-inl.h#IF_EQZ
#[test]
fn art_if_eqz_null_assert_runs_the_throw_body_for_null_integer_zero_and_boolean_false() {
    let expected_exception = DexValue::Object(DexObjectRef {
        id: 0x42,
        class_descriptor: std::rc::Rc::from("Ljava/lang/NullPointerException;"),
    });
    let (null_result, null_handler) = execute_null_assert_test_code(DexValue::Null);
    let (integer_zero_result, integer_zero_handler) =
        execute_null_assert_test_code(DexValue::Int(0));
    let (boolean_false_result, boolean_false_handler) =
        execute_null_assert_test_code(DexValue::Int(0));
    let non_null_reference = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Object;"),
    });
    let (non_null_result, non_null_handler) = execute_null_assert_test_code(non_null_reference);

    assert_eq!(
        null_result,
        DexExecutionResult::Throw(expected_exception.clone())
    );
    assert_eq!(
        integer_zero_result,
        DexExecutionResult::Throw(expected_exception.clone())
    );
    assert_eq!(
        boolean_false_result,
        DexExecutionResult::Throw(expected_exception)
    );
    assert_eq!(non_null_result, DexExecutionResult::Void);
    assert_eq!(null_handler.allocated.unwrap().type_index, 0x0042);
    assert_eq!(integer_zero_handler.allocated.unwrap().type_index, 0x0042);
    assert_eq!(boolean_false_handler.allocated.unwrap().type_index, 0x0042);
    assert!(non_null_handler.allocated.is_none());
    assert_eq!(null_handler.invocation.unwrap().kind, DexInvokeKind::Direct);
    assert_eq!(
        integer_zero_handler.invocation.unwrap().kind,
        DexInvokeKind::Direct
    );
    assert_eq!(
        boolean_false_handler.invocation.unwrap().kind,
        DexInvokeKind::Direct
    );
    assert!(non_null_handler.invocation.is_none());
}

// cite: art method_verifier.cc#SetTypesFromSignature, VerifyInvocationArgsFromIterator
// cite: art dex_instruction_list.h#INVOKE_DIRECT, INVOKE_STATIC
#[test]
fn art_null_assert_shortcut_checks_materialized_and_frame_invocations() {
    let resolved = null_assert_test_method(&["Ljava/lang/Object;"]);
    let reference = DexValue::Object(DexObjectRef {
        id: 7,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Object;"),
    });
    let materialized_static =
        null_assert_materialized_invocation(DexInvokeKind::Static, vec![reference.clone()]);
    let materialized_null =
        null_assert_materialized_invocation(DexInvokeKind::Static, vec![DexValue::Null]);
    let materialized_integer_zero =
        null_assert_materialized_invocation(DexInvokeKind::Static, vec![DexValue::Int(0)]);
    let materialized_direct =
        null_assert_materialized_invocation(DexInvokeKind::Direct, vec![reference.clone()]);
    let materialized_wrong_arity = null_assert_materialized_invocation(
        DexInvokeKind::Static,
        vec![reference.clone(), reference.clone()],
    );
    let (static_result, static_observation) =
        execute_null_assert_frame_invocation(0x0071, 1, std::slice::from_ref(&reference));
    let (null_result, null_observation) =
        execute_null_assert_frame_invocation(0x0071, 1, &[DexValue::Null]);
    let (integer_zero_result, integer_zero_observation) =
        execute_null_assert_frame_invocation(0x0071, 1, &[DexValue::Int(0)]);
    let (direct_result, direct_observation) =
        execute_null_assert_frame_invocation(0x0070, 1, std::slice::from_ref(&reference));
    let (wrong_arity_result, wrong_arity_observation) =
        execute_null_assert_frame_invocation(0x0071, 2, &[reference.clone(), reference]);

    assert!(null_assert_shortcut_applies(&materialized_static, &resolved, 0).unwrap());
    assert!(!null_assert_shortcut_applies(&materialized_null, &resolved, 0).unwrap());
    assert!(!null_assert_shortcut_applies(&materialized_integer_zero, &resolved, 0).unwrap());
    assert!(!null_assert_shortcut_applies(&materialized_direct, &resolved, 0).unwrap());
    assert!(!null_assert_shortcut_applies(&materialized_wrong_arity, &resolved, 0).unwrap());
    assert_eq!(static_result, DexExecutionResult::Void);
    assert_eq!(null_result, DexExecutionResult::Void);
    assert_eq!(integer_zero_result, DexExecutionResult::Void);
    assert_eq!(direct_result, DexExecutionResult::Void);
    assert_eq!(wrong_arity_result, DexExecutionResult::Void);
    assert_eq!(static_observation, Some((DexInvokeKind::Static, 1, true)));
    assert_eq!(null_observation, Some((DexInvokeKind::Static, 1, false)));
    assert_eq!(
        integer_zero_observation,
        Some((DexInvokeKind::Static, 1, false))
    );
    assert_eq!(direct_observation, Some((DexInvokeKind::Direct, 1, false)));
    assert_eq!(
        wrong_arity_observation,
        Some((DexInvokeKind::Static, 2, false))
    );
}

// cite: art method_verifier.cc#SetTypesFromSignature
#[test]
fn art_signature_null_assert_accepts_only_reference_parameter_words() {
    let resolver = NullAssertTestResolver::default();
    let reference = null_assert_test_method(&["Ljava/lang/Object;", "Ljava/lang/String;"]);
    let reference_code = null_assert_test_code(2, 2, 0, 0);
    let array = null_assert_test_method(&["[Ljava/lang/Object;"]);
    let array_code = null_assert_test_code(1, 1, 0, 0);
    let after_wide = null_assert_test_method(&["J", "Ljava/lang/Object;"]);
    let after_wide_code = null_assert_test_code(3, 3, 2, 0);
    let invalid_array = null_assert_test_method(&["[V"]);
    let invalid_array_code = null_assert_test_code(1, 1, 0, 0);
    let string_constructor_resolver = NullAssertTestResolver {
        constructor_parameters: &["Ljava/lang/String;"],
        ..resolver.clone()
    };
    let mut string_constructor_code = reference_code.clone();
    string_constructor_code.outs_size = 2;
    string_constructor_code.instructions[5] = 0x2070;
    string_constructor_code.instructions[7] = 0x0010;

    assert_eq!(
        detect_null_assert_arg(&resolver, &reference, &reference_code),
        Some(0)
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &array, &array_code),
        Some(0)
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &after_wide, &after_wide_code),
        Some(2)
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &invalid_array, &invalid_array_code),
        None
    );
    assert_eq!(
        detect_null_assert_arg(
            &string_constructor_resolver,
            &reference,
            &string_constructor_code
        ),
        Some(0)
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &reference, &string_constructor_code),
        None
    );
}

// cite: art method_verifier.cc#SetTypesFromSignature, CodeFlowVerifyInstruction
// cite: art interpreter_switch_impl-inl.h#IF_EQZ
#[test]
fn art_signature_null_assert_rejects_integer_zero_and_boolean_false() {
    let resolver = NullAssertTestResolver::default();
    let code = null_assert_test_code(2, 2, 0, 0);
    let integer = null_assert_test_method(&["I", "Ljava/lang/String;"]);
    let boolean = null_assert_test_method(&["Z", "Ljava/lang/String;"]);
    let integer_zero = test_invocation(vec![DexValue::Int(0)]);
    let boolean_false = test_invocation(vec![DexValue::Int(0)]);

    assert_eq!(detect_null_assert_arg(&resolver, &integer, &code), None);
    assert_eq!(detect_null_assert_arg(&resolver, &boolean, &code), None);
    assert!(!null_assert_argument_is_non_null(&integer_zero, 0).unwrap());
    assert!(!null_assert_argument_is_non_null(&boolean_false, 0).unwrap());
}

// cite: art interpreter_switch_impl-inl.h#IF_EQZ
#[test]
fn art_null_assert_shortcut_requires_a_known_non_null_reference_value() {
    let null = test_invocation(vec![DexValue::Null]);
    let encoded_null = test_invocation(vec![DexValue::Int(0)]);
    let uninitialized = test_invocation(vec![DexValue::Uninitialized]);
    let string = test_invocation(vec![DexValue::String(std::rc::Rc::from("value"))]);
    let object = test_invocation(vec![DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/lang/Object;"),
    })]);
    let reference = test_invocation(vec![DexValue::Reference(std::rc::Rc::from("p0"))]);

    assert!(!null_assert_argument_is_non_null(&null, 0).unwrap());
    assert!(!null_assert_argument_is_non_null(&encoded_null, 0).unwrap());
    assert!(!null_assert_argument_is_non_null(&uninitialized, 0).unwrap());
    assert!(!null_assert_argument_is_non_null(&null, 1).unwrap());
    assert!(null_assert_argument_is_non_null(&string, 0).unwrap());
    assert!(null_assert_argument_is_non_null(&object, 0).unwrap());
    assert!(null_assert_argument_is_non_null(&reference, 0).unwrap());
}

// cite: art dex_instruction_list.h#IF_EQZ, RETURN_VOID, NEW_INSTANCE, INVOKE_DIRECT, THROW
// cite: art method_verifier.cc#CheckBranchTarget, CodeFlowVerifyInstruction
#[test]
fn art_code_flow_null_assert_requires_the_complete_throw_shape() {
    let resolver = NullAssertTestResolver::default();
    let method = null_assert_test_method(&["Ljava/lang/Object;"]);
    let code = null_assert_test_code(1, 1, 0, 0);
    let mut wrong_branch = code.clone();
    wrong_branch.instructions[1] = 4;
    let mut missing_new_instance = code.clone();
    missing_new_instance.instructions[3] = 0;
    let mut wrong_constructor_receiver = code.clone();
    wrong_constructor_receiver.instructions[7] = 1;
    let mut wrong_throw_register = code.clone();
    wrong_throw_register.instructions[8] = 0x0127;
    let mut missing_throw = code.clone();
    missing_throw.instructions.pop();
    let mut trailing_code = code.clone();
    trailing_code.instructions.push(0);
    let mut caught_throw = code.clone();
    caught_throw.tries_size = 1;
    let mut non_static = method.clone();
    non_static.encoded_method.access_flags = 0;
    let mut non_void = method.clone();
    non_void.method.proto.return_type = "I".to_owned();
    let mut wrong_input_words = code.clone();
    wrong_input_words.ins_size = 0;
    let mut insufficient_out_words = code.clone();
    insufficient_out_words.outs_size = 0;
    let mut move_result_without_invoke = null_assert_test_code(2, 1, 1, 0);
    move_result_without_invoke.instructions.insert(5, 0x010c);
    let mut wide_result_clobbers_exception = null_assert_test_code(2, 1, 1, 1);
    wide_result_clobbers_exception
        .instructions
        .insert(8, 0x000b);
    let mut uninitialized_exception_invoked = null_assert_test_code(2, 1, 1, 0);
    uninitialized_exception_invoked
        .instructions
        .splice(5..5, [0x1071, 0x0088, 0x0000]);
    let mut uninitialized_exception_field_read = null_assert_test_code(2, 1, 1, 0);
    uninitialized_exception_field_read
        .instructions
        .splice(5..5, [0x0154, 0x0088]);
    let wrong_constructor = NullAssertTestResolver {
        constructor_name: "notConstructor",
        ..resolver.clone()
    };
    let non_throwable = NullAssertTestResolver {
        allocated_type: "Ljava/lang/String;",
        constructor_owner: "Ljava/lang/String;",
        allocated_is_throwable: false,
        ..resolver.clone()
    };
    let wrong_constructor_owner = NullAssertTestResolver {
        constructor_owner: "Ljava/lang/IllegalStateException;",
        constructor_owner_matches: false,
        ..resolver.clone()
    };
    let superclass_constructor_owner = NullAssertTestResolver {
        allocated_type: "Lexample/SpecificException;",
        constructor_owner: "Ljava/lang/RuntimeException;",
        constructor_owner_matches: true,
        ..resolver.clone()
    };

    assert_eq!(detect_null_assert_arg(&resolver, &method, &code), Some(0));
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &wrong_branch),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &missing_new_instance),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &wrong_constructor_receiver),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &wrong_throw_register),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &missing_throw),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &trailing_code),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &caught_throw),
        None
    );
    assert_eq!(detect_null_assert_arg(&resolver, &non_static, &code), None);
    assert_eq!(detect_null_assert_arg(&resolver, &non_void, &code), None);
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &wrong_input_words),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &insufficient_out_words),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &move_result_without_invoke),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &wide_result_clobbers_exception),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &uninitialized_exception_invoked),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&resolver, &method, &uninitialized_exception_field_read),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&wrong_constructor, &method, &code),
        None
    );
    assert_eq!(detect_null_assert_arg(&non_throwable, &method, &code), None);
    assert_eq!(
        detect_null_assert_arg(&wrong_constructor_owner, &method, &code),
        None
    );
    assert_eq!(
        detect_null_assert_arg(&superclass_constructor_owner, &method, &code),
        Some(0)
    );
}

// cite: art dex_instruction_list.h#NEW_INSTANCE, INVOKE_DIRECT, THROW
#[test]
fn art_code_flow_null_assert_keeps_straight_line_throw_message_work() {
    let resolver = NullAssertTestResolver::default();
    let method = null_assert_test_method(&["Ljava/lang/Object;", "Ljava/lang/String;"]);
    let mut code = null_assert_test_code(2, 2, 0, 0);
    code.outs_size = 2;
    code.instructions.splice(
        8..8,
        [
            0x011c, 0x0043, 0x106e, 0x0088, 0x0001, 0x010c, 0x2071, 0x0099, 0x0010,
        ],
    );

    assert_eq!(detect_null_assert_arg(&resolver, &method, &code), Some(0));
}

#[test]
fn dispatches_only_virtual_or_interface_descriptor_receivers() {
    let method = DexMethodId {
        class_descriptor: "Lk8/a;".to_owned(),
        name: "invoke".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let object_invocation = DexInvocation {
        kind: DexInvokeKind::Direct,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0],
        arguments: smallvec::smallvec![DexValue::Object(DexObjectRef {
            id: 7,
            class_descriptor: std::rc::Rc::from("Landroidx/compose/foundation/style/c;"),
        })],
    };
    let reference_invocation = DexInvocation {
        kind: DexInvokeKind::Interface,
        range: false,
        method_index: 0,
        argument_registers: smallvec::smallvec![0],
        arguments: smallvec::smallvec![DexValue::Reference(std::rc::Rc::from(
            "Landroidx/compose/foundation/style/c;.bootstrap",
        ))],
    };

    let _ = &method;
    assert_eq!(receiver_dispatch_descriptor(&object_invocation), None);

    let receiver =
        receiver_dispatch_descriptor(&reference_invocation).expect("method should dispatch");
    assert_eq!(receiver, "Landroidx/compose/foundation/style/c;");
}

#[test]
fn seeds_object_receiver_for_instance_entrypoints() {
    let program = DexProgram::new(Vec::new());
    let resolved = ResolvedMethod {
        dex_file_index: 0,
        dex_file_name: "classes.dex".to_owned(),
        class_descriptor: "Lcom/example/MainActivity;".to_owned(),
        encoded_method: DexEncodedMethod {
            method_index: 0,
            access_flags: 0,
            code_offset: 1,
            kind: crate::dex::DexMethodKind::Virtual,
        },
        method: DexMethodId {
            class_descriptor: "Lcom/example/MainActivity;".to_owned(),
            name: "onCreate".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/os/Bundle;".to_owned()],
            },
        },
        has_host_observer: false,
    };
    let code = DexCodeItem {
        registers_size: 2,
        ins_size: 2,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: Vec::new(),
        try_blocks: Vec::new(),
    };

    assert_eq!(
        program.entrypoint_initial_arguments(&resolved, &code),
        Some(vec![
            DexValue::Object(DexObjectRef {
                id: 1,
                class_descriptor: std::rc::Rc::from("Lcom/example/MainActivity;")
            }),
            DexValue::Null
        ])
    );
}

#[test]
fn seeds_static_entrypoint_parameters_with_default_slots() {
    let program = DexProgram::new(Vec::new());
    let resolved = ResolvedMethod {
        dex_file_index: 0,
        dex_file_name: "classes.dex".to_owned(),
        class_descriptor: "Lcom/example/MainActivity;".to_owned(),
        encoded_method: DexEncodedMethod {
            method_index: 0,
            access_flags: DEX_ACC_STATIC,
            code_offset: 1,
            kind: crate::dex::DexMethodKind::Direct,
        },
        method: DexMethodId {
            class_descriptor: "Lcom/example/MainActivity;".to_owned(),
            name: "main".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VIJL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "I".to_owned(),
                    "J".to_owned(),
                    "[Ljava/lang/String;".to_owned(),
                ],
            },
        },
        has_host_observer: false,
    };
    let code = DexCodeItem {
        registers_size: 4,
        ins_size: 4,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: Vec::new(),
        try_blocks: Vec::new(),
    };

    assert_eq!(
        program.entrypoint_initial_arguments(&resolved, &code),
        Some(vec![
            DexValue::Int(0),
            DexValue::Long(0),
            DexValue::Long(0),
            DexValue::Null
        ])
    );
}

#[test]
fn matches_exact_runtime_types_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lcom/example/Activity;"),
    });

    assert!(program.value_matches_type(&activity, "Lcom/example/Activity;"));
    assert!(program.value_matches_type(&activity, "Ljava/lang/Object;"));
    assert!(!program.value_matches_type(&activity, "Lcom/example/Other;"));
    assert!(program.value_matches_type(
        &DexValue::Reference(std::rc::Rc::from("Landroid/os/Looper;:main")),
        "Landroid/os/Looper;"
    ));
    assert!(program.value_matches_type(
        &DexValue::String(std::rc::Rc::from("value")),
        "Ljava/lang/String;"
    ));
    assert!(!program.value_matches_type(&DexValue::Null, "Ljava/lang/Object;"));
}

#[test]
fn matches_apk_declared_interfaces_for_instance_of() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", minimal_interface_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let value = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lcom/example/Test;"),
    });

    assert!(program.value_matches_type(&value, "Lcom/example/Marker;"));
}

// cite: libcore Class.java#Class
#[test]
fn libcore_class_matches_reflect_type_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let class = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Ljava/util/ArrayList;"));

    assert!(program.value_matches_type(&class, "Ljava/lang/reflect/Type;"));
}

// cite: libcore Class.java#Class
// cite: libcore TypeDescriptor.java#OfField, TypeDescriptor
#[test]
fn libcore_class_matches_type_descriptor_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let class = DexValue::Reference(std::rc::Rc::from("Ljava/lang/Class;:Ljava/util/ArrayList;"));

    assert!(program.value_matches_type(&class, "Ljava/lang/invoke/TypeDescriptor;"));
}

// cite: libcore WeakReference.java#WeakReference
#[test]
fn libcore_weak_reference_matches_reference_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let weak_reference = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/lang/ref/WeakReference;"),
    });

    assert!(program.value_matches_type(&weak_reference, "Ljava/lang/ref/Reference;"));
}

#[test]
// cite: frameworks-base OnBackAnimationCallback.java#OnBackAnimationCallback
fn loaded_callback_matches_android_on_back_invoked_interface_transitively() {
    let dex_file = crate::dex::parse_dex_file(
        "classes.dex",
        minimal_external_interface_implementation_dex(
            "Lcom/example/Callback;",
            "Landroid/window/OnBackAnimationCallback;",
        ),
    )
    .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let callback = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Lcom/example/Callback;"),
    });

    assert!(program.value_matches_type(&callback, "Landroid/window/OnBackInvokedCallback;"));
}

#[test]
fn matches_android_activity_context_hierarchy_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/app/Activity;"),
    });

    assert!(program.value_matches_type(&activity, "Landroid/content/ContextWrapper;"));
    assert!(program.value_matches_type(&activity, "Landroid/content/Context;"));
}

#[test]
fn matches_android_bundle_basebundle_parcelable_hierarchy_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let bundle = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/os/Bundle;"),
    });

    assert!(program.value_matches_type(&bundle, "Landroid/os/BaseBundle;"));
    assert!(program.value_matches_type(&bundle, "Landroid/os/Parcelable;"));
    assert!(program.value_matches_type(&bundle, "Ljava/lang/Cloneable;"));
    assert!(program.value_matches_type(&bundle, "Ljava/lang/Object;"));
}

// cite: frameworks-base SQLiteCursor.java#SQLiteCursor
// cite: frameworks-base AbstractWindowedCursor.java#AbstractWindowedCursor
// cite: frameworks-base AbstractCursor.java#AbstractCursor
// cite: frameworks-base CrossProcessCursor.java#CrossProcessCursor
#[test]
fn frameworks_sqlite_cursor_matches_cursor_interface_hierarchy() {
    let program = DexProgram::new(Vec::new());
    let cursor = DexValue::Reference(std::rc::Rc::from(
        "Landroid/database/sqlite/SQLiteCursor;:sqlite:test",
    ));

    assert!(program.value_matches_type(&cursor, "Landroid/database/AbstractWindowedCursor;"));
    assert!(program.value_matches_type(&cursor, "Landroid/database/AbstractCursor;"));
    assert!(program.value_matches_type(&cursor, "Landroid/database/CrossProcessCursor;"));
    assert!(program.value_matches_type(&cursor, "Landroid/database/Cursor;"));
}

// cite: frameworks-base BoringLayout.java#BoringLayout
// cite: frameworks-base Layout.java#Layout
#[test]
fn frameworks_boring_layout_matches_layout_superclass() {
    let program = DexProgram::new(Vec::new());
    let layout = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Landroid/text/BoringLayout;"),
    });

    assert!(program.value_matches_type(&layout, "Landroid/text/Layout;"));
    assert!(program.value_matches_type(&layout, "Ljava/lang/Object;"));
}

#[test]
fn matches_java_cancellation_exception_throwable_hierarchy_for_instance_of() {
    let program = DexProgram::new(Vec::new());
    let cancellation = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from("Ljava/util/concurrent/CancellationException;"),
    });

    assert!(program.value_matches_type(&cancellation, "Ljava/lang/IllegalStateException;"));
    assert!(program.value_matches_type(&cancellation, "Ljava/lang/Throwable;"));
}

// cite: libcore NullPointerException.java#NullPointerException
#[test]
fn libcore_null_pointer_exception_matches_runtime_exception_and_throwable() {
    let program = DexProgram::new(Vec::new());

    assert!(program.descriptor_matches_type(
        "Ljava/lang/NullPointerException;",
        "Ljava/lang/RuntimeException;"
    ));
    assert!(program
        .descriptor_matches_type("Ljava/lang/NullPointerException;", "Ljava/lang/Throwable;"));
}

// cite: art interpreter_switch_impl-inl.h#THROW, MOVE_EXCEPTION
// cite: art interpreter_common.cc#MoveToExceptionHandler
// cite: art art_method.cc#FindCatchBlock
#[test]
fn art_throw_null_allocates_guest_exception_and_matches_superclass_handler() {
    let program = DexProgram::new(Vec::new());
    let mut handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };
    let code = DexCodeItem {
        registers_size: 1,
        ins_size: 0,
        outs_size: 0,
        tries_size: 1,
        debug_info_offset: 0,
        instructions: vec![0x0012, 0x0027, 0x000d, 0x0011],
        try_blocks: vec![crate::dex::DexTryBlock {
            start_address: 1,
            instruction_count: 1,
            handlers: vec![crate::dex::DexExceptionHandler {
                type_descriptor: Some("Ljava/lang/RuntimeException;".to_owned()),
                address: 2,
            }],
        }],
    };

    let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
        &code,
        None,
        &mut handler,
        0,
    )
    .expect("throw null should execute through the production exception path");
    let DexExecutionResult::Value(exception) = result else {
        panic!("typed handler should return its generated exception: {result}");
    };

    assert!(program.value_matches_type(&exception, "Ljava/lang/NullPointerException;"));
    assert!(program.value_matches_type(&exception, "Ljava/lang/RuntimeException;"));
    assert!(program.value_matches_type(&exception, "Ljava/lang/Throwable;"));
}

// cite: art thread.cc#ThrowNewException, ThrowNewWrappedException
// cite: libcore Throwable.java#Throwable, detailMessage
#[test]
fn art_generated_exception_allocation_stores_detail_message() {
    let program = DexProgram::new(Vec::new());
    let exception = program.allocate_generated_exception(DexGeneratedException {
        class_descriptor: "Ljava/lang/NullPointerException;".to_owned(),
        detail_message: Some("message".to_owned()),
    });
    let detail_message = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };

    assert_eq!(
        program.read_stored_instance_field(&exception, &detail_message),
        Some(DexValue::String(std::rc::Rc::from("message")))
    );
}

// cite: art interpreter_switch_impl-inl.h#CHECK_CAST
// cite: art class-inl.h#Class::IsAssignableFrom
#[test]
fn art_check_cast_accepts_subtype_null_and_encoded_null() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inherited_shadow_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let code = DexCodeItem {
        registers_size: 1,
        ins_size: 1,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: vec![0x001f, 0x0000, 0x0011],
        try_blocks: Vec::new(),
    };
    let child = program.allocate_object("Lcom/example/Child;".to_owned());
    let mut child_handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };
    let mut null_handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };
    let mut encoded_null_handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };

    assert_eq!(
        crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
            &code,
            Some(std::slice::from_ref(&child)),
            &mut child_handler,
            0,
        )
        .expect("subtype check-cast should execute"),
        DexExecutionResult::Value(child)
    );
    assert_eq!(
        crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
            &code,
            Some(&[DexValue::Null]),
            &mut null_handler,
            0,
        )
        .expect("null check-cast should execute"),
        DexExecutionResult::Value(DexValue::Null)
    );
    assert_eq!(
        crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
            &code,
            Some(&[DexValue::Int(0)]),
            &mut encoded_null_handler,
            0,
        )
        .expect("encoded null check-cast should execute"),
        DexExecutionResult::Value(DexValue::Int(0))
    );
}

// cite: art method_verifier.cc#CodeFlowVerifyInstruction
#[test]
fn art_verifier_rejects_check_cast_primitive_targets_and_non_reference_values() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inherited_shadow_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let primitive_target = DexCodeItem {
        registers_size: 1,
        ins_size: 1,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: vec![0x001f, 0x0002, 0x0011],
        try_blocks: Vec::new(),
    };
    let reference_target = DexCodeItem {
        instructions: vec![0x001f, 0x0000, 0x0011],
        ..primitive_target.clone()
    };
    let mut primitive_target_handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };
    let mut non_reference_handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };

    let primitive_target_error =
        crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
            &primitive_target,
            Some(&[DexValue::Null]),
            &mut primitive_target_handler,
            0,
        )
        .expect_err("primitive check-cast target should fail before the null shortcut");
    let non_reference_error =
        crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
            &reference_target,
            Some(&[DexValue::Int(1)]),
            &mut non_reference_handler,
            0,
        )
        .expect_err("non-reference check-cast value should fail explicitly");

    assert!(primitive_target_error
        .to_string()
        .contains("check-cast target is not a reference type"));
    assert!(non_reference_error
        .to_string()
        .contains("check-cast expected a reference in v0"));
}

// cite: art interpreter_switch_impl-inl.h#CHECK_CAST
// cite: art class-inl.h#Class::IsAssignableFromArray, Class::IsArrayAssignableFromArray
// cite: art common_throws.cc#ThrowClassCastException
// cite: art descriptors_names.cc#AppendPrettyDescriptor, PrettyDescriptor
#[test]
fn art_check_cast_uses_array_component_assignability_and_pretty_failure_names() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_list_builder_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let code = DexCodeItem {
        registers_size: 1,
        ins_size: 1,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: vec![0x001f, 0x0004, 0x0011],
        try_blocks: Vec::new(),
    };
    let strings = program
        .allocate_array("[Ljava/lang/String;".to_owned(), 0)
        .expect("reference array should allocate");
    let nested_primitives = program
        .allocate_array("[[I".to_owned(), 0)
        .expect("nested primitive array should allocate");
    let reference_strings = DexValue::Reference(std::rc::Rc::from("[Ljava/lang/String;:params"));
    let primitives = DexValue::Reference(std::rc::Rc::from("[I:styleable"));

    for compatible in [strings, nested_primitives, reference_strings] {
        let mut handler = DexRunInvocationHandler {
            program: &program,
            current_dex_file_index: 0,
            current_class_descriptor: None,
            depth: 0,
        };

        assert_eq!(
            crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
                &code,
                Some(std::slice::from_ref(&compatible)),
                &mut handler,
                0,
            )
            .expect("array check-cast should execute"),
            DexExecutionResult::Value(compatible)
        );
    }

    let mut handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };
    let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
        &code,
        Some(&[primitives]),
        &mut handler,
        0,
    )
    .expect("incompatible array check-cast should remain a guest exception");
    let DexExecutionResult::Throw(exception) = result else {
        panic!("incompatible array check-cast should throw: {result}");
    };
    let detail_message = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };

    assert_eq!(
        program.read_stored_instance_field(&exception, &detail_message),
        Some(DexValue::String(std::rc::Rc::from(
            "int[] cannot be cast to java.lang.Object[]"
        )))
    );
}

// cite: art interpreter_switch_impl-inl.h#CHECK_CAST
// cite: art common_throws.cc#ThrowClassCastException
// cite: art interpreter_common.cc#MoveToExceptionHandler
// cite: libcore ClassCastException.java#ClassCastException
#[test]
fn art_failed_check_cast_is_catchable_by_runtime_exception_handler() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inherited_shadow_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let code = DexCodeItem {
        registers_size: 1,
        ins_size: 1,
        outs_size: 0,
        tries_size: 1,
        debug_info_offset: 0,
        instructions: vec![0x001f, 0x0001, 0x0011, 0x000d, 0x0011],
        try_blocks: vec![crate::dex::DexTryBlock {
            start_address: 0,
            instruction_count: 2,
            handlers: vec![crate::dex::DexExceptionHandler {
                type_descriptor: Some("Ljava/lang/RuntimeException;".to_owned()),
                address: 3,
            }],
        }],
    };
    let parent = program.allocate_object("Lcom/example/Parent;".to_owned());
    let mut handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };

    let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
        &code,
        Some(&[parent]),
        &mut handler,
        0,
    )
    .expect("failed check-cast should remain a guest exception");
    let DexExecutionResult::Value(exception) = result else {
        panic!("runtime exception handler should return the cast failure: {result}");
    };
    let detail_message = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };

    assert!(program.value_matches_type(&exception, "Ljava/lang/ClassCastException;"));
    assert!(program.value_matches_type(&exception, "Ljava/lang/RuntimeException;"));
    assert!(program.value_matches_type(&exception, "Ljava/lang/Throwable;"));
    assert_eq!(
        program.read_stored_instance_field(&exception, &detail_message),
        Some(DexValue::String(std::rc::Rc::from(
            "com.example.Parent cannot be cast to com.example.Child"
        )))
    );
}

// cite: art interpreter_switch_impl-inl.h#CHECK_CAST
// cite: art common_throws.cc#ThrowClassCastException
#[test]
fn art_uncaught_check_cast_failure_returns_guest_exception() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inherited_shadow_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let code = DexCodeItem {
        registers_size: 1,
        ins_size: 1,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: vec![0x001f, 0x0001, 0x0011],
        try_blocks: Vec::new(),
    };
    let parent = program.allocate_object("Lcom/example/Parent;".to_owned());
    let mut handler = DexRunInvocationHandler {
        program: &program,
        current_dex_file_index: 0,
        current_class_descriptor: None,
        depth: 0,
    };

    let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
        &code,
        Some(&[parent]),
        &mut handler,
        0,
    )
    .expect("failed check-cast should not become a host error");
    let DexExecutionResult::Throw(exception) = result else {
        panic!("uncaught check-cast should throw a guest exception: {result}");
    };

    assert!(program.value_matches_type(&exception, "Ljava/lang/ClassCastException;"));
}

// cite: libcore ClassLoader.java#loadClass
// cite: art class_linker.cc#ClassLinker::FindClassInBaseDexClassLoader
#[test]
fn art_app_class_loader_ignores_duplicate_boot_class_in_apk_dex() {
    let descriptor = "Landroid/app/Activity;";
    let dex_file = crate::dex::parse_dex_file("classes.dex", minimal_class_stub_dex(descriptor))
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let activity = DexValue::Object(DexObjectRef {
        id: 1,
        class_descriptor: std::rc::Rc::from(descriptor),
    });

    assert!(program.load_class(descriptor).is_none());
    assert_eq!(
        program
            .fw()
            .class_get_class_loader(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")),
            )])),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/ClassLoader;.bootstrap"
        )))
    );
    assert!(program.value_matches_type(&activity, "Landroid/content/ContextWrapper;"));
}

// cite: libcore ClassLoader.java#loadClass
// cite: art class_linker.cc#ClassLinker::FindClassInBaseDexClassLoader
#[test]
fn art_app_class_loader_loads_apk_class_absent_from_boot_class_path() {
    let descriptor = "Lcom/example/ApkOwned;";
    let dex_file = crate::dex::parse_dex_file("classes.dex", minimal_class_stub_dex(descriptor))
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);

    let loaded = program
        .load_class(descriptor)
        .expect("APK class should load");
    assert_eq!(loaded.class_def.descriptor, descriptor);
    assert_eq!(
        program
            .fw()
            .class_get_class_loader(&test_invocation(vec![DexValue::Reference(
                std::rc::Rc::from(format!("Ljava/lang/Class;:{descriptor}")),
            )])),
        Some(DexValue::Reference(std::rc::Rc::from(
            "Ljava/lang/ClassLoader;.app"
        )))
    );
}

#[test]
fn stores_and_reads_allocated_object_instance_fields() {
    let program = DexProgram::new(Vec::new());
    let object = program.allocate_object("Lexample/Object;".to_owned());
    let field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "value".to_owned(),
    };

    assert!(program.write_stored_instance_field(&object, &field, DexValue::Int(7)));
    assert_eq!(
        program.read_stored_instance_field(&object, &field),
        Some(DexValue::Int(7))
    );
}

#[test]
fn stores_filled_array_values_by_allocated_array_identity() {
    let program = DexProgram::new(Vec::new());
    let array = program.allocate_filled_array(
        "[Ljava/lang/String;".to_owned(),
        vec![
            DexValue::String(std::rc::Rc::from("left")),
            DexValue::String(std::rc::Rc::from("right")),
        ],
    );
    let array_key = map_identity_key(&array);

    assert_eq!(
        array,
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("[Ljava/lang/String;")
        })
    );
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&array_key),
        Some(vec![
            DexValue::String(std::rc::Rc::from("left")),
            DexValue::String(std::rc::Rc::from("right"))
        ])
    );
    assert_eq!(
        program.fw().read_array_value(&array, 1),
        Some(DexValue::String(std::rc::Rc::from("right")))
    );
}

#[test]
fn stores_new_array_length_by_allocated_array_identity() {
    let program = DexProgram::new(Vec::new());
    let array = program
        .allocate_array("[Ljava/lang/Object;".to_owned(), 3)
        .expect("array should allocate");
    let array_key = map_identity_key(&array);

    assert_eq!(
        array,
        DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("[Ljava/lang/Object;")
        })
    );
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&array_key),
        Some(vec![DexValue::Null, DexValue::Null, DexValue::Null])
    );
    assert_eq!(program.fw().array_length(&array), Some(3));
}

#[test]
fn stores_new_primitive_array_with_zero_values() {
    let program = DexProgram::new(Vec::new());
    let array = program
        .allocate_array("[I".to_owned(), 2)
        .expect("array should allocate");
    let float_array = program
        .allocate_array("[F".to_owned(), 2)
        .expect("float array should allocate");
    let array_key = map_identity_key(&array);
    let float_array_key = map_identity_key(&float_array);

    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&array_key),
        Some(vec![DexValue::Int(0), DexValue::Int(0)])
    );
    assert_eq!(
        program
            .runtime
            .heap
            .borrow()
            .array_entries
            .get_values(&float_array_key),
        Some(vec![DexValue::Int(0), DexValue::Int(0)])
    );
    assert_eq!(program.fw().array_length(&array), Some(2));
    assert_eq!(program.fw().array_length(&float_array), Some(2));
}

// cite: art array.h#ByteArray
// cite: art interpreter_switch_impl-inl.h#APUT_BYTE, HandleAPut
#[test]
fn byte_arrays_keep_the_low_eight_bits_of_a_written_value() {
    let program = DexProgram::new(Vec::new());
    let written = program
        .allocate_array("[B".to_owned(), 3)
        .expect("array should allocate");
    program
        .fw()
        .write_array_value(&written, 0, DexValue::Int(200))
        .expect("value should store");
    assert!(program
        .fw()
        .array_fill_range(&written, 1, 3, DexValue::Int(-129)));
    let filled = program.allocate_filled_array(
        "[B".to_owned(),
        vec![DexValue::Int(255), DexValue::Int(-128), DexValue::Int(256)],
    );

    assert_eq!(
        program.fw().array_to_vec(&written),
        Some(vec![
            DexValue::Int(-56),
            DexValue::Int(127),
            DexValue::Int(127)
        ])
    );
    assert_eq!(
        program.fw().array_to_vec(&filled),
        Some(vec![
            DexValue::Int(-1),
            DexValue::Int(-128),
            DexValue::Int(0)
        ])
    );
}

#[test]
fn stores_array_writes_by_allocated_array_identity() {
    let program = DexProgram::new(Vec::new());
    let array = program
        .allocate_array("[Ljava/lang/Object;".to_owned(), 2)
        .expect("array should allocate");
    let value = DexValue::String(std::rc::Rc::from("stored"));

    assert_eq!(
        program.fw().write_array_value(&array, 1, value.clone()),
        Some(())
    );
    assert_eq!(program.fw().read_array_value(&array, 1), Some(value));
}

#[test]
fn stores_float_array_writes_as_raw_bits() {
    let program = DexProgram::new(Vec::new());
    let array = program
        .allocate_array("[F".to_owned(), 2)
        .expect("array should allocate");

    assert_eq!(
        program
            .fw()
            .write_array_value(&array, 1, DexValue::Float(1.5)),
        Some(())
    );
    assert_eq!(
        program.fw().read_array_value(&array, 1),
        Some(DexValue::Int(1.5_f32.to_bits() as i32))
    );
}

#[test]
fn builtin_array_clone_copies_values_to_distinct_array() {
    let program = DexProgram::new(Vec::new());
    let array_clone = DexMethodId {
        class_descriptor: "[Ljava/lang/Object;".to_owned(),
        name: "clone".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let object_clone = DexMethodId {
        class_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "clone".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let value = DexValue::String(std::rc::Rc::from("stored"));
    let array =
        program.allocate_filled_array("[Ljava/lang/Object;".to_owned(), vec![value.clone()]);
    let invocation = test_invocation(vec![array.clone()]);

    let Some(DexExecutionResult::Value(cloned)) =
        program.invoke_method(&array_clone, Some(&invocation))
    else {
        panic!("array clone did not return a cloned array");
    };
    let Some(DexExecutionResult::Value(object_cloned)) =
        program.invoke_method(&object_clone, Some(&invocation))
    else {
        panic!("Object.clone did not return a cloned array");
    };

    assert_ne!(cloned, array);
    assert_ne!(object_cloned, array);
    assert_eq!(program.fw().array_length(&cloned), Some(1));
    assert_eq!(program.fw().array_length(&object_cloned), Some(1));
    assert_eq!(program.fw().read_array_value(&cloned, 0), Some(value));
}

// cite: art object.cc#Clone
#[test]
fn art_array_clone_preserves_receiver_runtime_class() {
    let program = DexProgram::new(Vec::new());
    let array_clone = DexMethodId {
        class_descriptor: "[Ljava/lang/Object;".to_owned(),
        name: "clone".to_owned(),
        proto: crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
    };
    let array = program.allocate_filled_array(
        "[Lexample/Kind;".to_owned(),
        vec![DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Lexample/Kind;"),
        })],
    );

    let Some(DexExecutionResult::Value(cloned)) =
        program.invoke_method(&array_clone, Some(&test_invocation(vec![array.clone()])))
    else {
        panic!("array clone did not return a cloned array");
    };

    assert_ne!(cloned, array);
    assert_eq!(value_class_descriptor(&cloned), Some("[Lexample/Kind;"));
    assert_eq!(
        program.fw().read_array_value(&cloned, 0),
        program.fw().read_array_value(&array, 0)
    );
}

#[test]
fn stores_and_reads_reference_backed_instance_fields() {
    let program = DexProgram::new(Vec::new());
    let object = DexValue::Reference(std::rc::Rc::from("Lexample/Object;.bootstrap"));
    let field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "enabled".to_owned(),
    };

    assert!(program.write_stored_instance_field(&object, &field, DexValue::Int(1)));
    assert_eq!(
        program.read_stored_instance_field(&object, &field),
        Some(DexValue::Int(1))
    );
}

#[test]
fn art_object_inl_reference_fields_stay_out_of_allocated_object_store() {
    let program = DexProgram::new(Vec::new());
    let object = DexValue::Reference(std::rc::Rc::from("Lexample/Object;.bootstrap"));
    let owner_key = instance_field_owner_key(&object).expect("reference should have an owner key");
    let field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "enabled".to_owned(),
    };
    let signature = field.display_signature();

    assert!(program.write_stored_instance_field(&object, &field, DexValue::Int(1)));

    let runtime = program.runtime.heap.borrow();
    assert_eq!(
        runtime
            .reference_fields
            .reference_field("Lexample/Object;.bootstrap", &signature),
        Some(&DexValue::Int(1))
    );
    assert_eq!(
        runtime.field(&owner_key, &signature),
        Some(DexValue::Int(1))
    );
    assert_eq!(
        runtime.instance_fields.get_field(&owner_key, &signature),
        None
    );
    assert!(runtime
        .instance_fields
        .iter_objects()
        .all(|(owner, _)| format!("object:{owner}") != owner_key));
}

#[test]
fn art_class_linker_linkfields_resolves_instance_field_layout_metadata() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_list_builder_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);

    let array = program
        .resolved_instance_field(0, 0)
        .expect("field should resolve")
        .expect("field should have app class metadata");
    let size = program
        .resolved_instance_field(0, 1)
        .expect("field should resolve")
        .expect("field should have app class metadata");

    assert_eq!(array.declaring_class, "Lcom/example/ListBuilder;");
    assert_eq!(array.type_descriptor, "[Ljava/lang/Object;");
    assert_eq!(array.access_flags, JAVA_ACC_PUBLIC);
    assert!(!array.is_volatile);
    assert_eq!(array.slot, 1);
    assert_eq!(array.default_value, Some(DexValue::Null));
    assert_eq!(size.type_descriptor, "I");
    assert_eq!(size.slot, 2);
    assert_eq!(size.default_value, Some(DexValue::Int(0)));
}

#[test]
fn art_object_inl_resolved_instance_slots_read_and_write_allocated_objects() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_list_builder_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let object = program.allocate_object("Lcom/example/ListBuilder;".to_owned());
    let resolved = program
        .resolved_instance_field(0, 1)
        .expect("field should resolve")
        .expect("field should have app class metadata");

    assert_eq!(
        program
            .read_stored_instance_field_resolved(&resolved, &object)
            .expect("read should not fail"),
        None
    );
    assert!(program
        .write_stored_instance_field_resolved(&resolved, &object, DexValue::Int(42))
        .expect("write should not fail"));
    assert_eq!(
        program
            .read_stored_instance_field_resolved(&resolved, &object)
            .expect("read should not fail"),
        Some(DexValue::Int(42))
    );
}

#[test]
fn slot_backed_fields_iter_skips_unset_leading_and_middle_slots() {
    let mut store = InstanceFieldStore::default();
    let signatures = vec![
        std::rc::Rc::from("Lexample/Sparse;.first:I"),
        std::rc::Rc::from("Lexample/Sparse;.second:I"),
        std::rc::Rc::from("Lexample/Sparse;.third:I"),
        std::rc::Rc::from("Lexample/Sparse;.fourth:I"),
    ];
    store.define_class_layout("Lexample/Sparse;", &signatures);
    store.register_object_id(1, "Lexample/Sparse;");
    assert!(store.set_object_field_slot(1, 1, DexValue::Int(20)));
    assert!(store.set_object_field_slot(1, 3, DexValue::Int(40)));

    let fields = store
        .fields_of_object(1)
        .expect("registered object should have fields");
    let mut fields = fields.iter();
    let (second_signature, second_value) = fields.next().expect("second slot should be visible");
    let (fourth_signature, fourth_value) = fields.next().expect("fourth slot should be visible");

    assert_eq!(second_signature, signatures[1].as_ref());
    assert_eq!(second_value, DexValue::Int(20));
    assert_eq!(fourth_signature, signatures[3].as_ref());
    assert_eq!(fourth_value, DexValue::Int(40));
    assert!(fields.next().is_none());
}

// cite: art class_linker.cc#LinkFields
#[test]
fn art_inherited_field_iteration_skips_unset_shadow_slot_without_hiding_later_field() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inherited_shadow_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let object = program.allocate_object("Lcom/example/Child;".to_owned());
    let parent_value = program
        .resolved_instance_field(0, 0)
        .expect("field should resolve")
        .expect("parent field should have metadata");
    let child_value = program
        .resolved_instance_field(0, 1)
        .expect("field should resolve")
        .expect("child shadow field should have metadata");
    let child_only = program
        .resolved_instance_field(0, 2)
        .expect("field should resolve")
        .expect("later child field should have metadata");

    assert_eq!(parent_value.slot, 0);
    assert_eq!(child_value.slot, 1);
    assert_eq!(child_only.slot, 2);
    assert!(program
        .write_stored_instance_field_resolved(&parent_value, &object, DexValue::Int(10))
        .expect("parent write should not fail"));
    assert!(program
        .write_stored_instance_field_resolved(&child_only, &object, DexValue::Int(30))
        .expect("later child write should not fail"));

    let DexValue::Object(object) = object else {
        panic!("allocated child should be an object");
    };
    let runtime = program.runtime.heap.borrow();
    let fields = runtime
        .instance_fields
        .fields_of_object(object.id)
        .expect("allocated child should have fields");
    let mut fields = fields.iter();
    let (parent_signature, parent_stored_value) =
        fields.next().expect("parent field should be visible");
    let (child_signature, child_stored_value) = fields
        .next()
        .expect("later child field should remain visible");

    assert_eq!(parent_signature, parent_value.signature.as_ref());
    assert_eq!(parent_stored_value, DexValue::Int(10));
    assert_eq!(child_signature, child_only.signature.as_ref());
    assert_eq!(child_stored_value, DexValue::Int(30));
    assert!(fields.next().is_none());
}

#[test]
fn art_class_linker_linkfields_keeps_inherited_and_shadowed_instance_slots_distinct() {
    let dex_file =
        crate::dex::parse_dex_file("classes.dex", minimal_inherited_shadow_field_class_dex())
            .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let object = program.allocate_object("Lcom/example/Child;".to_owned());
    let parent_value = program
        .resolved_instance_field(0, 0)
        .expect("field should resolve")
        .expect("parent field should have metadata");
    let child_value = program
        .resolved_instance_field(0, 1)
        .expect("field should resolve")
        .expect("child field should have metadata");
    let child_only = program
        .resolved_instance_field(0, 2)
        .expect("field should resolve")
        .expect("child field should have metadata");

    assert_eq!(parent_value.declaring_class, "Lcom/example/Parent;");
    assert_eq!(child_value.declaring_class, "Lcom/example/Child;");
    assert_eq!(parent_value.slot, 0);
    assert_eq!(child_value.slot, 1);
    assert_eq!(child_only.slot, 2);

    assert!(program
        .write_stored_instance_field_resolved(&parent_value, &object, DexValue::Int(10))
        .expect("parent write should not fail"));
    assert!(program
        .write_stored_instance_field_resolved(&child_value, &object, DexValue::Int(20))
        .expect("child write should not fail"));
    assert!(program
        .write_stored_instance_field_resolved(&child_only, &object, DexValue::Int(30))
        .expect("child-only write should not fail"));

    assert_eq!(
        program
            .read_stored_instance_field_resolved(&parent_value, &object)
            .expect("parent read should not fail"),
        Some(DexValue::Int(10))
    );
    assert_eq!(
        program
            .read_stored_instance_field_resolved(&child_value, &object)
            .expect("child read should not fail"),
        Some(DexValue::Int(20))
    );
    assert_eq!(
        program
            .read_stored_instance_field_resolved(&child_only, &object)
            .expect("child-only read should not fail"),
        Some(DexValue::Int(30))
    );
}

#[test]
fn stores_and_reads_static_fields() {
    let program = DexProgram::new(Vec::new());
    let field = DexFieldId {
        class_descriptor: "Lexample/Singleton;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "instance".to_owned(),
    };

    program.write_stored_static_field(&field, DexValue::Null);
    assert_eq!(
        program.read_stored_static_field(&field),
        Some(DexValue::Null)
    );
}

#[test]
fn art_class_linker_linkstaticfields_resolves_static_slots_by_type_order() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", minimal_static_fields_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let count = program
        .resolved_static_field(0, 0)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let shared = program
        .resolved_static_field(0, 1)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let total = program
        .resolved_static_field(0, 2)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let enabled = program
        .resolved_static_field(0, 3)
        .expect("field should resolve")
        .expect("static field should have metadata");

    assert_eq!(shared.slot, 0);
    assert_eq!(total.slot, 1);
    assert_eq!(count.slot, 2);
    assert_eq!(enabled.slot, 3);
    assert_eq!(count.default_value, Some(DexValue::Int(0)));
    assert_eq!(shared.default_value, Some(DexValue::Null));
}

#[test]
fn art_class_linker_initializeclass_seeds_static_values_by_dex_field_order() {
    let dex_file = crate::dex::parse_dex_file("classes.dex", minimal_static_fields_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let count = program
        .resolved_static_field(0, 0)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let shared = program
        .resolved_static_field(0, 1)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let total = program
        .resolved_static_field(0, 2)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let enabled = program
        .resolved_static_field(0, 3)
        .expect("field should resolve")
        .expect("static field should have metadata");

    program
        .ensure_class_initialized("Lcom/example/Statics;", 0)
        .expect("class initialization should succeed");

    assert_eq!(
        program.read_stored_static_field_resolved(&count),
        Some(DexValue::Int(7))
    );
    assert_eq!(
        program.read_stored_static_field_resolved(&shared),
        Some(DexValue::String(std::rc::Rc::from("seed")))
    );
    assert_eq!(
        program.read_stored_static_field_resolved(&total),
        Some(DexValue::Long(11))
    );
    assert_eq!(
        program.read_stored_static_field_resolved(&enabled),
        Some(DexValue::Int(1))
    );

    assert!(program.write_stored_static_field_resolved(&count, DexValue::Int(42)));
    assert_eq!(
        program.read_stored_static_field_resolved(&count),
        Some(DexValue::Int(42))
    );
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[test]
fn compiled_code_does_not_cache_a_final_static_read_while_its_class_initializes() {
    // cite: art class_linker.cc#ClassLinker::InitializeClass
    // cite: art nterp.cc#NterpGetStaticField
    use crate::dex_run::jit_trampolines::{jit_rt_sget_int, JitObjectEnv};

    let dex_file = crate::dex::parse_dex_file("classes.dex", minimal_static_fields_class_dex())
        .expect("DEX should parse");
    let program = DexProgram::new(vec![dex_file]);
    let count = program
        .resolved_static_field(0, 0)
        .expect("field should resolve")
        .expect("static field should have metadata");
    let code = crate::dex::DexCodeItem {
        registers_size: 1,
        ins_size: 0,
        outs_size: 0,
        tries_size: 0,
        debug_info_offset: 0,
        instructions: Vec::new(),
        try_blocks: Vec::new(),
    };
    let mut meta = crate::jit::CompiledMeta::new(Default::default(), Vec::new(), 1);
    meta.set_field_cache_count(1);
    let empty = crate::vm_abi::JitFieldCacheSlot::default().layout;
    let read = || {
        let mut frame = DexFrame::new_zeroed(1);
        let mut handler = DexRunInvocationHandler {
            program: &program,
            current_dex_file_index: 0,
            current_class_descriptor: None,
            depth: 0,
        };
        let mut env = JitObjectEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
            frame: &mut frame,
            handler: &mut handler,
            invokes: &meta.invokes,
            invoke_caches: &meta.invoke_caches,
            invoke_targets: &meta.invoke_targets,
            field_caches: &meta.field_caches,
            outcome: None,
            last_result: None,
            resume_pc: None,
            stop_result: None,
            stop_pc: 0,
            hard_error: None,
            direct_boxed_return: None,
            direct_stop_result: None,
            code: &code,
        };
        let env = &mut env as *mut JitObjectEnv as *mut std::ffi::c_void;
        assert_eq!(jit_rt_sget_int(env, 0, 0, 0, 0), 0);
        let cached = unsafe { (*meta.field_caches[0].get()).layout };
        (frame.read_return_primitive(0), cached)
    };

    program.begin_class_initialization("Lcom/example/Statics;");
    assert!(program.write_stored_static_field_resolved(&count, DexValue::Int(0)));
    assert_eq!(read(), (Some(DexExecutionResult::Int(0)), empty));

    assert!(program.write_stored_static_field_resolved(&count, DexValue::Int(32)));
    program.finish_class_initialization("Lcom/example/Statics;");
    let (value, cached) = read();
    assert_eq!(value, Some(DexExecutionResult::Int(32)));
    assert_ne!(cached, empty);
}

#[test]
fn defaults_unstored_object_and_int_fields() {
    let object_field = DexFieldId {
        class_descriptor: "Lexample/Singleton;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "instance".to_owned(),
    };
    let int_field = DexFieldId {
        class_descriptor: "Lexample/Flags;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "value".to_owned(),
    };

    assert_eq!(default_field_value(&object_field), Some(DexValue::Null));
    assert_eq!(default_field_value(&int_field), Some(DexValue::Int(0)));
    // cite: libcore Double.java#longBitsToDouble
    let double_field = DexFieldId {
        class_descriptor: "Lexample/Flags;".to_owned(),
        type_descriptor: "D".to_owned(),
        name: "scale".to_owned(),
    };
    assert_eq!(default_field_value(&double_field), Some(DexValue::Long(0)));
}

#[test]
fn defaults_only_unstored_primitive_instance_fields() {
    let object_field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "dependency".to_owned(),
    };
    let boolean_field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "enabled".to_owned(),
    };
    let float_field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: "scale".to_owned(),
    };
    let long_field = DexFieldId {
        class_descriptor: "Lexample/Object;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: "timestamp".to_owned(),
    };

    assert_eq!(default_primitive_field_value(&object_field), None);
    assert_eq!(
        default_primitive_field_value(&boolean_field),
        Some(DexValue::Int(0))
    );
    assert_eq!(
        default_primitive_field_value(&float_field),
        Some(DexValue::Float(0.0))
    );
    assert_eq!(
        default_primitive_field_value(&long_field),
        Some(DexValue::Long(0))
    );
}
