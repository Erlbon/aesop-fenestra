use std::cell::RefCell;
use std::rc::Rc;

use super::vm::ResolvedMethod;
use super::{DexProgram, DEX_ACC_STATIC};
use crate::dex::DexCodeItem;
use crate::dex3oat::exec::{execute, ExecOutcome, ExecValue};
use crate::dex3oat::heap::Dex3oatHeap;
use crate::dex3oat::inline::{inline_callee, InlinableCallee};
use crate::dex3oat::linker::{
    ClassSource, Dex3oatLinker, LinkableClass, LinkableField, LinkableMethod,
};
use crate::dex3oat::reg_type::RegType;
use crate::dex3oat::verifier::{verify_method, ReturnType, VerifierTypes};
use crate::dex3oat::wir::{lower_method, CallKind, WirOp, WirResolver};
use crate::dex_interpreter::{
    interpret_code_with_initial_arguments_in_context, DexExecutionResult, DexInvocation,
    DexInvocationHandler, DexInvocationResult, DexValue,
};
use crate::error::{FenestraError, Result};

// cite: art inliner.cc#kMaximumNumberOfCumulatedDexRegisters
pub(super) const INLINE_REGISTER_BUDGET: u16 = 48;
const INLINE_INSTRUCTION_BUDGET: usize = 40;

struct CachedCallee {
    wir: Vec<(usize, WirOp)>,
    verified: Rc<Vec<Option<crate::dex3oat::verifier::RegisterLine>>>,
    param_types: Vec<RegType>,
    register_count: u16,
    ins_size: u16,
    has_dex_pool_refs: bool,
}

fn wir_has_dex_pool_refs(wir: &[(usize, WirOp)]) -> bool {
    wir.iter().any(|(_, op)| {
        matches!(
            op,
            WirOp::ConstString { .. }
                | WirOp::ConstClass { .. }
                | WirOp::NewInstance { .. }
                | WirOp::NewArray { .. }
                | WirOp::FilledNewArray { .. }
                | WirOp::CheckCast { .. }
                | WirOp::InstanceOf { .. }
                | WirOp::FieldGet { .. }
                | WirOp::FieldSet { .. }
                | WirOp::HandlerFieldGet { .. }
                | WirOp::HandlerFieldSet { .. }
                | WirOp::StaticGet { .. }
                | WirOp::StaticPut { .. }
                | WirOp::Invoke { .. }
        )
    })
}

thread_local! {
    static CALLEE_CACHE: RefCell<std::collections::HashMap<(usize, u32), Option<std::rc::Rc<CachedCallee>>>> =
        RefCell::new(std::collections::HashMap::new());
}

// cite: art reg_type_cache.cc#FromDescriptor
fn reg_type_of_descriptor(type_descriptor: &str) -> RegType {
    match type_descriptor.as_bytes().first() {
        Some(b'J') => RegType::LongLo,
        Some(b'D') => RegType::DoubleLo,
        Some(b'F') => RegType::Float,
        Some(b'L' | b'[') => RegType::Reference,
        Some(b'Z' | b'B' | b'C' | b'S' | b'I') => RegType::Int32,
        _ => RegType::Conflict,
    }
}

pub(super) struct Dex3oatBridge<'a> {
    program: &'a DexProgram,
    dex_file_index: usize,
    linker: RefCell<Dex3oatLinker>,
}

impl<'a> Dex3oatBridge<'a> {
    pub(super) fn new(program: &'a DexProgram, dex_file_index: usize) -> Self {
        Self {
            program,
            dex_file_index,
            linker: RefCell::new(Dex3oatLinker::new()),
        }
    }

    // cite: art modifiers.h#kAccStatic
    fn entry_parameter_types(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<Vec<RegType>> {
        let mut types = Vec::new();
        if resolved.encoded_method.access_flags & DEX_ACC_STATIC == 0 {
            types.push(RegType::Reference);
        }
        for parameter in &resolved.method.proto.parameters {
            match reg_type_of_descriptor(parameter) {
                RegType::LongLo => {
                    types.push(RegType::LongLo);
                    types.push(RegType::LongHi);
                }
                RegType::DoubleLo => {
                    types.push(RegType::DoubleLo);
                    types.push(RegType::DoubleHi);
                }
                other => types.push(other),
            }
        }
        (types.len() == code.ins_size as usize).then_some(types)
    }

    // cite: art inliner.cc#TryInline
    fn inlinable_callee(&self, method_index: u32) -> Option<InlinableCallee> {
        let id = self
            .program
            .method_id(self.dex_file_index, method_index)
            .ok()?;
        let resolved = self
            .program
            .resolve_exact_method_in_class_hierarchy(&id.class_descriptor, &id)
            .ok()??;
        if resolved.dex_file_index != self.dex_file_index
            || resolved.encoded_method.code_offset == 0
        {
            return None;
        }
        let code = self.program.code_item(&resolved).ok()?;
        let parameter_types = self.entry_parameter_types(&resolved, &code)?;
        let verified = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        )?;
        let wir = lower_method(&code.instructions, &verified, self)?;
        // cite: art inliner.cc#kMaximumNumberOfInstructionsForSmallMethod
        if wir.len() > 8 {
            return None;
        }
        for (_, op) in &wir {
            if matches!(
                op,
                WirOp::Invoke { .. }
                    | WirOp::Goto { .. }
                    | WirOp::IfCmp { .. }
                    | WirOp::IfZero { .. }
                    | WirOp::Switch { .. }
                    | WirOp::Throw { .. }
                    | WirOp::MoveException { .. }
            ) {
                return None;
            }
        }
        let register_count = code.registers_size;
        let first = register_count.checked_sub(code.ins_size)?;
        let param_regs: Vec<u16> = (first..register_count).collect();
        let ops: Vec<WirOp> = wir.into_iter().map(|(_, op)| op).collect();
        Some(InlinableCallee {
            ops,
            param_regs,
            param_types: parameter_types,
            register_count,
        })
    }

    // cite: art intrinsics_list.h#INTRINSICS_LIST
    fn native_intrinsic_map(
        &self,
        wir: &[(usize, WirOp)],
    ) -> std::collections::HashMap<u32, crate::dex3oat::codegen::NativeIntrinsic> {
        use crate::dex3oat::codegen::NativeIntrinsic;
        let mut map = std::collections::HashMap::new();
        let mut seen = std::collections::HashSet::new();
        for (_, op) in wir {
            let WirOp::Invoke {
                dex_kind,
                method_index,
                ..
            } = op
            else {
                continue;
            };
            if !seen.insert(*method_index) {
                continue;
            }
            let Ok(id) = self.program.method_id(self.dex_file_index, *method_index) else {
                continue;
            };
            let params: &[String] = &id.proto.parameters;
            let ret = id.proto.return_type.as_str();
            let found = match (id.class_descriptor.as_str(), id.name.as_str(), ret) {
                (
                    "Ljava/lang/Object;"
                    | "Ljava/util/HashMap;"
                    | "Ljava/util/AbstractMap;"
                    | "Ljava/util/AbstractCollection;"
                    | "Ljava/util/AbstractList;"
                    | "Ljava/util/AbstractSet;",
                    "<init>",
                    "V",
                ) if params.is_empty() && *dex_kind == crate::dex3oat::wir::InvokeKind::Direct => {
                    Some(NativeIntrinsic::NoopVoid)
                }
                ("Ljava/util/concurrent/locks/ReentrantLock;", "<init>", "V")
                    if (params.is_empty() || (params.len() == 1 && params[0] == "Z"))
                        && *dex_kind == crate::dex3oat::wir::InvokeKind::Direct =>
                {
                    Some(NativeIntrinsic::NoopVoid)
                }
                ("Ljava/lang/Thread;", "interrupted", "Z")
                    if params.is_empty()
                        && *dex_kind == crate::dex3oat::wir::InvokeKind::Static =>
                {
                    Some(NativeIntrinsic::ConstZero)
                }
                ("Ljava/util/Objects;", "requireNonNull", "Ljava/lang/Object;")
                    if *dex_kind == crate::dex3oat::wir::InvokeKind::Static
                        && ((params.len() == 1 && params[0] == "Ljava/lang/Object;")
                            || (params.len() == 2
                                && params[0] == "Ljava/lang/Object;"
                                && params[1] == "Ljava/lang/String;")) =>
                {
                    Some(NativeIntrinsic::RequireNonNull)
                }
                ("Ljava/lang/Float;", "floatToRawIntBits", "I")
                    if params.len() == 1 && params[0] == "F" =>
                {
                    Some(NativeIntrinsic::FloatToRawIntBits)
                }
                ("Ljava/lang/Float;", "floatToIntBits" | "hashCode", "I")
                    if params.len() == 1 && params[0] == "F" =>
                {
                    Some(NativeIntrinsic::FloatToIntBits)
                }
                ("Ljava/lang/Float;", "intBitsToFloat", "F")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::FloatIntBitsToFloat)
                }
                ("Ljava/lang/Float;", "isNaN", "Z") if params.len() == 1 && params[0] == "F" => {
                    Some(NativeIntrinsic::FloatIsNaN)
                }
                ("Ljava/lang/Float;", "isInfinite", "Z")
                    if params.len() == 1 && params[0] == "F" =>
                {
                    Some(NativeIntrinsic::FloatIsInfinite)
                }
                ("Ljava/lang/Double;", "doubleToRawLongBits", "J")
                    if params.len() == 1 && params[0] == "D" =>
                {
                    Some(NativeIntrinsic::DoubleToRawLongBits)
                }
                ("Ljava/lang/Double;", "doubleToLongBits", "J")
                    if params.len() == 1 && params[0] == "D" =>
                {
                    Some(NativeIntrinsic::DoubleToLongBits)
                }
                ("Ljava/lang/Double;", "longBitsToDouble", "D")
                    if params.len() == 1 && params[0] == "J" =>
                {
                    Some(NativeIntrinsic::DoubleLongBitsToDouble)
                }
                ("Ljava/lang/Double;", "isNaN", "Z") if params.len() == 1 && params[0] == "D" => {
                    Some(NativeIntrinsic::DoubleIsNaN)
                }
                ("Ljava/lang/Integer;", "rotateLeft", "I")
                    if params.len() == 2 && params[0] == "I" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::IntRotl)
                }
                ("Ljava/lang/Integer;", "rotateRight", "I")
                    if params.len() == 2 && params[0] == "I" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::IntRotr)
                }
                ("Ljava/lang/Integer;", "bitCount", "I")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::IntBitCount)
                }
                ("Ljava/lang/Integer;", "numberOfLeadingZeros", "I")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::IntClz)
                }
                ("Ljava/lang/Integer;", "numberOfTrailingZeros", "I")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::IntCtz)
                }
                ("Ljava/lang/Integer;", "compare", "I")
                    if params.len() == 2 && params[0] == "I" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::IntCompare)
                }
                ("Ljava/lang/Integer;", "signum", "I") if params.len() == 1 && params[0] == "I" => {
                    Some(NativeIntrinsic::IntSignum)
                }
                ("Ljava/lang/Integer;", "highestOneBit", "I")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::IntHighestOneBit)
                }
                ("Ljava/lang/Integer;", "lowestOneBit", "I")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::IntLowestOneBit)
                }
                ("Ljava/lang/Integer;", "hashCode", "I")
                    if params.len() == 1 && params[0] == "I" =>
                {
                    Some(NativeIntrinsic::IntIdentity)
                }
                ("Ljava/lang/Boolean;", "hashCode", "I")
                    if params.len() == 1 && params[0] == "Z" =>
                {
                    Some(NativeIntrinsic::BoolHashCode)
                }
                ("Ljava/lang/Math;", "min", "I")
                    if params.len() == 2 && params[0] == "I" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::IntMin)
                }
                ("Ljava/lang/Math;", "max", "I")
                    if params.len() == 2 && params[0] == "I" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::IntMax)
                }
                ("Ljava/lang/Math;", "abs", "I") if params.len() == 1 && params[0] == "I" => {
                    Some(NativeIntrinsic::IntAbs)
                }
                ("Ljava/lang/Math;", "abs", "F") if params.len() == 1 && params[0] == "F" => {
                    Some(NativeIntrinsic::FloatAbs)
                }
                ("Ljava/lang/Math;", "min", "F")
                    if params.len() == 2 && params[0] == "F" && params[1] == "F" =>
                {
                    Some(NativeIntrinsic::FloatMin)
                }
                ("Ljava/lang/Math;", "max", "F")
                    if params.len() == 2 && params[0] == "F" && params[1] == "F" =>
                {
                    Some(NativeIntrinsic::FloatMax)
                }
                ("Ljava/lang/Math;", "round", "I") if params.len() == 1 && params[0] == "F" => {
                    Some(NativeIntrinsic::FloatRound)
                }
                ("Ljava/lang/Math;", "floor", "D") if params.len() == 1 && params[0] == "D" => {
                    Some(NativeIntrinsic::DoubleFloor)
                }
                ("Ljava/lang/Math;", "ceil", "D") if params.len() == 1 && params[0] == "D" => {
                    Some(NativeIntrinsic::DoubleCeil)
                }
                ("Ljava/lang/Math;", "sqrt", "D") if params.len() == 1 && params[0] == "D" => {
                    Some(NativeIntrinsic::DoubleSqrt)
                }
                ("Ljava/lang/Math;", "min", "D")
                    if params.len() == 2 && params[0] == "D" && params[1] == "D" =>
                {
                    Some(NativeIntrinsic::DoubleMin)
                }
                ("Ljava/lang/Math;", "max", "D")
                    if params.len() == 2 && params[0] == "D" && params[1] == "D" =>
                {
                    Some(NativeIntrinsic::DoubleMax)
                }
                ("Ljava/lang/Long;", "numberOfTrailingZeros", "I")
                    if params.len() == 1 && params[0] == "J" =>
                {
                    Some(NativeIntrinsic::LongCtz)
                }
                ("Ljava/lang/Long;", "numberOfLeadingZeros", "I")
                    if params.len() == 1 && params[0] == "J" =>
                {
                    Some(NativeIntrinsic::LongClz)
                }
                ("Ljava/lang/Long;", "bitCount", "I") if params.len() == 1 && params[0] == "J" => {
                    Some(NativeIntrinsic::LongBitCount)
                }
                ("Ljava/lang/Long;", "hashCode", "I") if params.len() == 1 && params[0] == "J" => {
                    Some(NativeIntrinsic::LongHashCode)
                }
                ("Ljava/lang/Long;", "compare", "I")
                    if params.len() == 2 && params[0] == "J" && params[1] == "J" =>
                {
                    Some(NativeIntrinsic::LongCompare)
                }
                ("Ljava/lang/Long;", "compareUnsigned", "I")
                    if params.len() == 2 && params[0] == "J" && params[1] == "J" =>
                {
                    Some(NativeIntrinsic::LongCompareUnsigned)
                }
                ("Ljava/lang/Long;", "signum", "I") if params.len() == 1 && params[0] == "J" => {
                    Some(NativeIntrinsic::LongSignum)
                }
                ("Ljava/lang/Long;", "rotateLeft", "J")
                    if params.len() == 2 && params[0] == "J" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::LongRotl)
                }
                ("Ljava/lang/Long;", "rotateRight", "J")
                    if params.len() == 2 && params[0] == "J" && params[1] == "I" =>
                {
                    Some(NativeIntrinsic::LongRotr)
                }
                ("Ljava/lang/Math;", "min", "J")
                    if params.len() == 2 && params[0] == "J" && params[1] == "J" =>
                {
                    Some(NativeIntrinsic::LongMin)
                }
                ("Ljava/lang/Math;", "max", "J")
                    if params.len() == 2 && params[0] == "J" && params[1] == "J" =>
                {
                    Some(NativeIntrinsic::LongMax)
                }
                ("Ljava/lang/Math;", "abs", "J") if params.len() == 1 && params[0] == "J" => {
                    Some(NativeIntrinsic::LongAbs)
                }
                (_, "ordinal", "I")
                    if *dex_kind == crate::dex3oat::wir::InvokeKind::Virtual
                        && params.is_empty()
                        && self
                            .program
                            .descriptor_matches_type(&id.class_descriptor, "Ljava/lang/Enum;") =>
                {
                    Some(NativeIntrinsic::EnumOrdinal)
                }
                (_, "compareTo", "I")
                    if *dex_kind == crate::dex3oat::wir::InvokeKind::Virtual
                        && params.len() == 1
                        && (params[0] == "Ljava/lang/Enum;"
                            || params[0] == "Ljava/lang/Object;")
                        && self
                            .program
                            .descriptor_matches_type(&id.class_descriptor, "Ljava/lang/Enum;") =>
                {
                    Some(NativeIntrinsic::EnumCompareTo)
                }
                (_, _, "V")
                    if *dex_kind == crate::dex3oat::wir::InvokeKind::Static
                        && !crate::framework::bootstrap::is_bootstrap_class_descriptor(
                            &id.class_descriptor,
                        ) =>
                {
                    self.program
                        .resolve_exact_method_in_class_hierarchy(&id.class_descriptor, &id)
                        .ok()
                        .flatten()
                        .filter(|resolved| resolved.encoded_method.code_offset != 0)
                        .and_then(|resolved| {
                            let callee_code = self.program.code_item(&resolved).ok()?;
                            let arg = super::detect_null_assert_arg(
                                self.program,
                                &resolved,
                                &callee_code,
                            )?;
                            u8::try_from(arg).ok().map(NativeIntrinsic::NullAssert)
                        })
                }
                _ => None,
            };
            if let Some(intrinsic) = found {
                map.insert(*method_index, intrinsic);
            }
        }
        map
    }

    // cite: art code_generator.cc#GenerateFrameEntry
    fn entry_param_kinds(parameter_types: &[RegType]) -> Vec<u8> {
        parameter_types
            .iter()
            .map(|ty| {
                if ty.is_category1_int() {
                    crate::jit::PARAM_KIND_INT
                } else if *ty == RegType::LongLo {
                    crate::jit::PARAM_KIND_LONG
                } else {
                    crate::jit::PARAM_KIND_OTHER
                }
            })
            .collect()
    }

    // cite: art optimizing_compiler.cc#TryCompile
    fn invoke_can_direct_call(
        &self,
        kind: crate::dex_interpreter::DexInvokeKind,
        method_index: u32,
    ) -> bool {
        let Ok(id) = self.program.method_id(self.dex_file_index, method_index) else {
            return false;
        };
        match kind {
            crate::dex_interpreter::DexInvokeKind::Static
            | crate::dex_interpreter::DexInvokeKind::Direct
            | crate::dex_interpreter::DexInvokeKind::Super => {
                if crate::framework::bootstrap::is_bootstrap_class_descriptor(&id.class_descriptor)
                {
                    return false;
                }
                let Some(resolved) = self
                    .program
                    .resolve_exact_method_in_class_hierarchy(&id.class_descriptor, &id)
                    .ok()
                    .flatten()
                else {
                    return false;
                };
                if resolved.encoded_method.code_offset == 0 {
                    return false;
                }
                let Ok(code) = self.program.code_item(&resolved) else {
                    return false;
                };
                code.registers_size <= crate::jit::DIRECT_CALL_MAX_REGS
            }
            crate::dex_interpreter::DexInvokeKind::Virtual
            | crate::dex_interpreter::DexInvokeKind::Interface => !matches!(
                id.class_descriptor.as_str(),
                "Ljava/lang/String;"
                    | "Ljava/lang/StringBuilder;"
                    | "Ljava/lang/StringBuffer;"
                    | "Ljava/lang/Integer;"
                    | "Ljava/lang/Long;"
                    | "Ljava/lang/Boolean;"
                    | "Ljava/lang/Float;"
                    | "Ljava/lang/Double;"
                    | "Ljava/lang/Byte;"
                    | "Ljava/lang/Short;"
                    | "Ljava/lang/Character;"
                    | "Ljava/lang/Class;"
                    | "Ljava/lang/Math;"
                    | "Ljava/lang/System;"
                    | "Ljava/util/Arrays;"
                    | "Ljava/util/Collections;"
            ),
        }
    }

    // cite: art dex_instruction_list.h#INVOKE_VIRTUAL, INVOKE_SUPER, INVOKE_DIRECT, INVOKE_STATIC, INVOKE_INTERFACE
    fn compiled_invokes(
        &self,
        wir: &[(usize, WirOp)],
        deopt: &std::collections::HashMap<u32, Vec<crate::dex3oat::deopt::ResumePoint>>,
        intrinsics: &std::collections::HashMap<u32, crate::dex3oat::codegen::NativeIntrinsic>,
    ) -> Vec<crate::jit::CompiledInvoke> {
        let mut invokes = Vec::new();
        for (index, (pc_usize, op)) in wir.iter().enumerate() {
            let WirOp::Invoke {
                dex_kind,
                method_index,
                args,
                ..
            } = op
            else {
                continue;
            };
            let next_op = wir.get(index + 1).map(|(_, o)| o);
            if crate::dex3oat::codegen::native_intrinsic_consumes(op, next_op, intrinsics).is_some()
            {
                continue;
            }
            let Ok(pc) = u32::try_from(*pc_usize) else {
                continue;
            };
            let kind = match dex_kind {
                crate::dex3oat::wir::InvokeKind::Virtual => {
                    crate::dex_interpreter::DexInvokeKind::Virtual
                }
                crate::dex3oat::wir::InvokeKind::Super => {
                    crate::dex_interpreter::DexInvokeKind::Super
                }
                crate::dex3oat::wir::InvokeKind::Direct => {
                    crate::dex_interpreter::DexInvokeKind::Direct
                }
                crate::dex3oat::wir::InvokeKind::Static => {
                    crate::dex_interpreter::DexInvokeKind::Static
                }
                crate::dex3oat::wir::InvokeKind::Interface => {
                    crate::dex_interpreter::DexInvokeKind::Interface
                }
            };
            let declaring_class_descriptor = deopt
                .get(&pc)
                .filter(|stack| stack.len() > 1)
                .and_then(|stack| stack.last())
                .and_then(|frame| frame.declaring_class_descriptor.clone());
            let can_direct_call = self.invoke_can_direct_call(kind, *method_index);
            invokes.push(crate::jit::CompiledInvoke {
                pc,
                kind,
                range: false,
                method_index: *method_index,
                argument_registers: args.iter().copied().collect(),
                declaring_class_descriptor,
                can_direct_call,
            });
        }
        invokes
    }

    // cite: art optimizing_compiler.cc#TryCompile
    // cite: art inliner.cc#TryInline
    pub(super) fn object_ops(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<(Vec<crate::jit::ObjectOp>, crate::jit::CompiledMeta)> {
        let parameter_types = self.entry_parameter_types(resolved, code)?;
        let verified = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        )?;
        let wir = lower_method(&code.instructions, &verified, self)?;

        // cite: art inliner.cc#kMaximumNumberOfCumulatedDexRegisters
        let register_budget = code.registers_size.saturating_add(INLINE_REGISTER_BUDGET);
        let mut fused: Vec<(usize, WirOp)> = Vec::with_capacity(wir.len());
        let mut next_base = code.registers_size;
        let mut index = 0;
        while index < wir.len() {
            let (pc, op) = &wir[index];
            if let WirOp::Invoke {
                kind: CallKind::AppDirect,
                method_index,
                args,
                ..
            } = op
            {
                if let Some(callee) = self.inlinable_callee(*method_index) {
                    let fits = next_base
                        .checked_add(callee.register_count)
                        .is_some_and(|total| total <= register_budget);
                    if fits {
                        let (result, consumed) = match wir.get(index + 1) {
                            Some((_, WirOp::MoveResult { dst, ty })) => (Some((*dst, *ty)), 2),
                            _ => (None, 1),
                        };
                        if let Some(body) = inline_callee(&callee, args, result, next_base) {
                            fused.extend(body.into_iter().map(|op| (*pc, op)));
                            next_base += callee.register_count;
                            index += consumed;
                            continue;
                        }
                    }
                }
            }
            fused.push((*pc, op.clone()));
            index += 1;
        }

        let deopt = std::collections::HashMap::new();
        let intrinsics = self.native_intrinsic_map(&fused);
        let ops = crate::dex3oat::codegen::wir_to_object_ops_with_intrinsics(
            &fused,
            &intrinsics,
            Some((&verified, &deopt, code.registers_size)),
        )?;
        let invokes = self.compiled_invokes(&fused, &deopt, &intrinsics);
        Some((
            ops,
            crate::jit::CompiledMeta::new(deopt, invokes, next_base)
                .with_param_kinds(Self::entry_param_kinds(&parameter_types)),
        ))
    }

    // cite: art inliner.cc#TryBuildAndInline
    fn inlinable_graph_callee(
        &self,
        method_index: u32,
        inlined_verified: &RefCell<crate::dex3oat::codegen::InlinedVerifiedMap>,
    ) -> Option<crate::dex3oat::graph_inline::GraphCallee> {
        let id = self
            .program
            .method_id(self.dex_file_index, method_index)
            .ok()?;
        self.inlinable_graph_callee_in(method_index, &id.class_descriptor, inlined_verified)
    }

    // cite: art inliner.cc#TryInlineMonomorphicCall
    fn inlinable_graph_callee_in(
        &self,
        method_index: u32,
        class_descriptor: &str,
        inlined_verified: &RefCell<crate::dex3oat::codegen::InlinedVerifiedMap>,
    ) -> Option<crate::dex3oat::graph_inline::GraphCallee> {
        let id = self
            .program
            .method_id(self.dex_file_index, method_index)
            .ok()?;
        let resolved = self
            .program
            .resolve_exact_method_in_class_hierarchy(class_descriptor, &id)
            .ok()??;
        if resolved.encoded_method.code_offset == 0 {
            return None;
        }
        let key = (resolved.dex_file_index, resolved.encoded_method.code_offset);
        let cached = match CALLEE_CACHE.with(|c| c.borrow().get(&key).cloned()) {
            Some(entry) => entry,
            None => {
                let callee_bridge = Dex3oatBridge::new(self.program, resolved.dex_file_index);
                let computed = callee_bridge.compute_cached_callee(&resolved);
                CALLEE_CACHE.with(|c| c.borrow_mut().insert(key, computed.clone()));
                computed
            }
        }?;
        if resolved.dex_file_index != self.dex_file_index && cached.has_dex_pool_refs {
            return None;
        }

        let mut graph = crate::dex3oat::graph::build(&cached.wir, cached.register_count)?;
        let declaring_class_descriptor = Rc::from(resolved.class_descriptor.as_str());
        inlined_verified.borrow_mut().insert(
            (method_index, Rc::clone(&declaring_class_descriptor)),
            Rc::clone(&cached.verified),
        );
        crate::dex3oat::deopt::annotate_environments(
            &mut graph,
            method_index,
            Rc::clone(&declaring_class_descriptor),
        );
        let first = cached.register_count.checked_sub(cached.ins_size)?;
        Some(crate::dex3oat::graph_inline::GraphCallee {
            graph,
            method_index,
            declaring_class_descriptor,
            param_regs: (first..cached.register_count).collect(),
            param_types: cached.param_types.clone(),
        })
    }

    // cite: art inliner.cc#TryBuildAndInline, TryInlineFromCHA
    fn compute_cached_callee(
        &self,
        resolved: &ResolvedMethod,
    ) -> Option<std::rc::Rc<CachedCallee>> {
        let code = self.program.code_item(resolved).ok()?;
        let parameter_types = self.entry_parameter_types(resolved, &code)?;
        if !code.try_blocks.is_empty() {
            return None;
        }
        let verified = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        )?;
        let wir = lower_method(&code.instructions, &verified, self)?;
        if wir.len() > 28 {
            return None;
        }
        let mut has_return = false;
        let mut has_throw = false;
        for (_, op) in &wir {
            if matches!(op, WirOp::Return { .. } | WirOp::ReturnVoid) {
                has_return = true;
            }
            if matches!(op, WirOp::Throw { .. }) {
                has_throw = true;
            }
            if matches!(
                op,
                WirOp::Switch { .. }
                    | WirOp::MoveException { .. }
                    | WirOp::FilledNewArray { .. }
                    | WirOp::FillArrayData { .. }
            ) {
                return None;
            }
        }
        if !has_return || (has_throw && wir.len() > 14) {
            return None;
        }
        let has_dex_pool_refs = wir_has_dex_pool_refs(&wir);
        Some(std::rc::Rc::new(CachedCallee {
            wir,
            verified: Rc::new(verified),
            param_types: parameter_types,
            register_count: code.registers_size,
            ins_size: code.ins_size,
            has_dex_pool_refs,
        }))
    }

    // cite: art inliner.cc#TryInlineMonomorphicCall
    // cite: art reference_type_propagation.cc#VisitInvoke
    fn run_devirt_inline(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
        graph: &mut crate::dex3oat::graph::Graph,
        instruction_budget: usize,
        register_ceiling: u16,
        inlined_verified: &RefCell<crate::dex3oat::codegen::InlinedVerifiedMap>,
    ) {
        if instruction_budget == 0 {
            return;
        }
        let dex_file = &self.program.dex_files[self.dex_file_index];
        let self_method_index = resolved.encoded_method.method_index;
        let mut entry_seeds = crate::dex3oat::rtp::Facts::new();
        let mut entry_non_null = std::collections::HashSet::new();
        if resolved.encoded_method.access_flags & DEX_ACC_STATIC == 0 {
            if let Some(this_reg) = code.registers_size.checked_sub(code.ins_size) {
                entry_non_null.insert(this_reg);
                let is_final = self
                    .program
                    .load_class(&resolved.class_descriptor)
                    .is_some_and(|loaded| {
                        loaded.class_def.access_flags & crate::framework::prelude::JAVA_ACC_FINAL
                            != 0
                            && loaded.class_def.access_flags
                                & (crate::framework::prelude::JAVA_ACC_INTERFACE
                                    | crate::framework::prelude::JAVA_ACC_ABSTRACT)
                                == 0
                    });
                if is_final {
                    if let Some(type_index) = dex_file.find_type_index(&resolved.class_descriptor) {
                        entry_seeds.insert(this_reg, type_index);
                    }
                }
            }
        }
        let string_type_index = dex_file.find_type_index("Ljava/lang/String;");
        let is_final_type = |type_index: u32| -> bool {
            let Ok(desc) = self
                .program
                .type_descriptor(self.dex_file_index, type_index)
            else {
                return false;
            };
            if desc.starts_with('[') || desc == "Ljava/lang/String;" {
                return true;
            }
            self.program.load_class(&desc).is_some_and(|loaded| {
                loaded.class_def.access_flags & crate::framework::prelude::JAVA_ACC_FINAL != 0
                    && loaded.class_def.access_flags
                        & (crate::framework::prelude::JAVA_ACC_INTERFACE
                            | crate::framework::prelude::JAVA_ACC_ABSTRACT)
                        == 0
            })
        };
        let mut inlined_instructions = 0usize;
        for _ in 0..10 {
            let mut inlined = false;
            for (block, index, type_index) in
                crate::dex3oat::rtp::devirtualizable_receivers_with_seeds(
                    graph,
                    &entry_seeds,
                    &entry_non_null,
                    &is_final_type,
                    string_type_index,
                )
            {
                let Some(instr) = graph
                    .blocks
                    .get(block)
                    .and_then(|b| b.instructions.get(index))
                else {
                    continue;
                };
                let WirOp::Invoke { method_index, .. } = &instr.op else {
                    continue;
                };
                let method_index = *method_index;
                if method_index == self_method_index {
                    continue;
                }
                let mut env_cur = instr.env.as_ref();
                let mut recursive = false;
                while let Some(env) = env_cur {
                    if env.method_index == method_index {
                        recursive = true;
                        break;
                    }
                    env_cur = env.parent.as_deref();
                }
                if recursive {
                    continue;
                }
                let Ok(descriptor) = self
                    .program
                    .type_descriptor(self.dex_file_index, type_index)
                else {
                    continue;
                };
                let Some(callee) =
                    self.inlinable_graph_callee_in(method_index, &descriptor, inlined_verified)
                else {
                    continue;
                };
                let callee_size: usize = callee
                    .graph
                    .blocks
                    .iter()
                    .map(|b| b.instructions.len())
                    .sum();
                if inlined_instructions + callee_size > instruction_budget {
                    continue;
                }
                if graph
                    .register_count
                    .saturating_add(callee.graph.register_count)
                    > register_ceiling
                {
                    continue;
                }
                if crate::dex3oat::graph_inline::inline_call(
                    graph,
                    block,
                    index,
                    &callee.graph,
                    callee.method_index,
                    &callee.declaring_class_descriptor,
                    &callee.param_regs,
                    &callee.param_types,
                )
                .is_some()
                {
                    inlined_instructions += callee_size;
                    inlined = true;
                    break;
                }
            }
            if !inlined {
                return;
            }
        }
    }

    // cite: art optimizing_compiler.cc#RunOptimizations
    // cite: art code_generator.cc#Compile
    pub(super) fn object_ops_graph(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<(Vec<crate::jit::ObjectOp>, crate::jit::CompiledMeta)> {
        if std::env::var_os("WD_JIT_COMPILE_TRACE").is_some() {
            let result = self.object_ops_graph_trace_result(resolved, code);
            match &result {
                Ok(_) => eprintln!(
                    "JITGRAPH OK   {}->{}{}",
                    resolved.method.class_descriptor,
                    resolved.method.name,
                    resolved.method.proto.descriptor()
                ),
                Err(reason) => eprintln!(
                    "JITGRAPH FAIL {}->{}{} {reason}",
                    resolved.method.class_descriptor,
                    resolved.method.name,
                    resolved.method.proto.descriptor()
                ),
            }
            return result.ok();
        }
        self.object_ops_graph_inner(resolved, code)
    }

    fn object_ops_graph_inner(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> Option<(Vec<crate::jit::ObjectOp>, crate::jit::CompiledMeta)> {
        let parameter_types = self.entry_parameter_types(resolved, code)?;
        let verified = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        )?;
        let wir = lower_method(&code.instructions, &verified, self)?;

        let mut graph = crate::dex3oat::graph::build(&wir, code.registers_size)?;
        crate::dex3oat::deopt::annotate_environments(
            &mut graph,
            0,
            Rc::from(resolved.class_descriptor.as_str()),
        );
        let inlined_verified = RefCell::new(crate::dex3oat::codegen::InlinedVerifiedMap::new());
        if std::env::var_os("WD_NO_INLINE").is_none() {
            let ceiling = if code.registers_size <= crate::jit::DIRECT_CALL_MAX_REGS {
                code.registers_size
                    .saturating_add(INLINE_REGISTER_BUDGET)
                    .min(crate::jit::DIRECT_CALL_MAX_REGS)
            } else {
                code.registers_size.saturating_add(INLINE_REGISTER_BUDGET)
            };
            let resolve =
                |method_index: u32| self.inlinable_graph_callee(method_index, &inlined_verified);
            let direct_inlined = crate::dex3oat::graph_inline::run_inliner(
                &mut graph,
                &resolve,
                INLINE_INSTRUCTION_BUDGET,
                ceiling,
            );
            self.run_devirt_inline(
                resolved,
                code,
                &mut graph,
                INLINE_INSTRUCTION_BUDGET.saturating_sub(direct_inlined),
                ceiling,
                &inlined_verified,
            );
        }
        crate::dex3oat::graph_opt::constant_fold(&mut graph);
        crate::dex3oat::graph_opt::global_value_numbering(&mut graph);
        crate::dex3oat::graph_opt::dead_code_elimination(&mut graph);

        let flat = crate::dex3oat::graph::flatten(&graph);
        let deopt: std::collections::HashMap<u32, Vec<crate::dex3oat::deopt::ResumePoint>> =
            crate::dex3oat::graph::deopt_stacks(&graph)
                .into_iter()
                .map(|(codegen, stack)| (codegen as u32, stack))
                .collect();
        let intrinsics = self.native_intrinsic_map(&flat);
        let inlined_verified = inlined_verified.into_inner();
        let ops = crate::dex3oat::codegen::wir_to_object_ops_with_inlined_verified(
            &flat,
            &intrinsics,
            Some((&verified, &deopt, code.registers_size)),
            Some(&inlined_verified),
        )?;
        let invokes = self.compiled_invokes(&flat, &deopt, &intrinsics);
        let meta = crate::jit::CompiledMeta::new(deopt, invokes, graph.register_count)
            .with_param_kinds(Self::entry_param_kinds(&parameter_types));
        Some((ops, meta))
    }

    fn object_ops_graph_trace_result(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
    ) -> std::result::Result<(Vec<crate::jit::ObjectOp>, crate::jit::CompiledMeta), String> {
        let parameter_types = self
            .entry_parameter_types(resolved, code)
            .ok_or_else(|| "reject-params".to_string())?;
        let verified = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        )
        .ok_or_else(|| "verify-bail".to_string())?;
        let wir = lower_method(&code.instructions, &verified, self)
            .ok_or_else(|| "lower-bail".to_string())?;

        let mut graph = crate::dex3oat::graph::build(&wir, code.registers_size)
            .ok_or_else(|| "graph-build-bail".to_string())?;
        crate::dex3oat::deopt::annotate_environments(
            &mut graph,
            0,
            Rc::from(resolved.class_descriptor.as_str()),
        );
        let inlined_verified = RefCell::new(crate::dex3oat::codegen::InlinedVerifiedMap::new());
        if std::env::var_os("WD_NO_INLINE").is_none() {
            let ceiling = if code.registers_size <= crate::jit::DIRECT_CALL_MAX_REGS {
                code.registers_size
                    .saturating_add(INLINE_REGISTER_BUDGET)
                    .min(crate::jit::DIRECT_CALL_MAX_REGS)
            } else {
                code.registers_size.saturating_add(INLINE_REGISTER_BUDGET)
            };
            let resolve =
                |method_index: u32| self.inlinable_graph_callee(method_index, &inlined_verified);
            let direct_inlined = crate::dex3oat::graph_inline::run_inliner(
                &mut graph,
                &resolve,
                INLINE_INSTRUCTION_BUDGET,
                ceiling,
            );
            self.run_devirt_inline(
                resolved,
                code,
                &mut graph,
                INLINE_INSTRUCTION_BUDGET.saturating_sub(direct_inlined),
                ceiling,
                &inlined_verified,
            );
        }
        crate::dex3oat::graph_opt::constant_fold(&mut graph);
        crate::dex3oat::graph_opt::global_value_numbering(&mut graph);
        crate::dex3oat::graph_opt::dead_code_elimination(&mut graph);

        let flat = crate::dex3oat::graph::flatten(&graph);
        let deopt: std::collections::HashMap<u32, Vec<crate::dex3oat::deopt::ResumePoint>> =
            crate::dex3oat::graph::deopt_stacks(&graph)
                .into_iter()
                .map(|(codegen, stack)| (codegen as u32, stack))
                .collect();
        let intrinsics = self.native_intrinsic_map(&flat);
        let inlined_verified = inlined_verified.into_inner();
        let ops = crate::dex3oat::codegen::wir_to_object_ops_with_inlined_verified(
            &flat,
            &intrinsics,
            Some((&verified, &deopt, code.registers_size)),
            Some(&inlined_verified),
        )
        .ok_or_else(|| {
            let reason = crate::dex3oat::codegen::object_codegen_reject_reason_with_intrinsics(
                &flat,
                &intrinsics,
            )
            .unwrap_or_else(|| "unknown".to_string());
            format!("codegen-bail {reason}")
        })?;
        let invokes = self.compiled_invokes(&flat, &deopt, &intrinsics);
        let meta = crate::jit::CompiledMeta::new(deopt, invokes, graph.register_count)
            .with_param_kinds(Self::entry_param_kinds(&parameter_types));
        Ok((ops, meta))
    }

    fn coverage_outcome(&self, resolved: &ResolvedMethod, code: &DexCodeItem) -> &'static str {
        let Some(parameter_types) = self.entry_parameter_types(resolved, code) else {
            return "reject-params";
        };
        let Some(verified) = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        ) else {
            return "verify-bail";
        };
        match lower_method(&code.instructions, &verified, self) {
            Some(_) => "lowered",
            None => "lower-bail",
        }
    }

    // cite: art interpreter.cc#Execute
    fn live_differential(
        &self,
        resolved: &ResolvedMethod,
        code: &DexCodeItem,
        arguments: &[DexValue],
    ) {
        if !arguments
            .iter()
            .all(|a| matches!(a, DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_)))
        {
            return;
        }
        let Some(parameter_types) = self.entry_parameter_types(resolved, code) else {
            return;
        };
        let Some(verified) = verify_method(
            &code.instructions,
            code.registers_size,
            &parameter_types,
            &code.try_blocks,
            self,
        ) else {
            return;
        };
        let Some(wir) = lower_method(&code.instructions, &verified, self) else {
            return;
        };

        let mut frame = vec![ExecValue::Uninitialized; code.registers_size as usize];
        let first_param = code.registers_size as usize - arguments.len();
        for (offset, value) in arguments.iter().enumerate() {
            frame[first_param + offset] = match value {
                DexValue::Int(v) => ExecValue::Int(*v),
                DexValue::Long(v) => ExecValue::Long(*v),
                DexValue::Float(v) => ExecValue::Float(*v),
                _ => ExecValue::Reference(0),
            };
        }

        let mut heap = Dex3oatHeap::new();
        let mut graph_frame = frame.clone();
        let outcome = execute(&wir, &mut frame, &mut heap);
        if let Some(graph) = crate::dex3oat::graph::build(&wir, code.registers_size) {
            let mut graph_heap = Dex3oatHeap::new();
            let graph_outcome =
                crate::dex3oat::graph::execute(&graph, &mut graph_frame, &mut graph_heap);
            if graph_outcome != outcome || graph_frame != frame {
                crate::trace::event(
                    "dex3oat",
                    format!(
                        "GRAPH-MISMATCH flat={outcome:?} graph={graph_outcome:?} {}",
                        resolved.method.display_signature()
                    ),
                );
            }
        }
        let executed = match outcome {
            ExecOutcome::Return(value @ (ExecValue::Int(_) | ExecValue::Long(_))) => value,
            ExecOutcome::Return(value @ (ExecValue::Float(_) | ExecValue::Double(_))) => value,
            ExecOutcome::Error => {
                crate::trace::event(
                    "dex3oat",
                    format!("EXECUTOR-ERROR {}", resolved.method.display_signature()),
                );
                return;
            }
            _ => return,
        };

        let mut handler = DeoptOnCall;
        let interpreted = interpret_code_with_initial_arguments_in_context(
            code,
            Some(arguments),
            &mut handler,
            0,
        );
        let Ok(interpreted) = interpreted else {
            return;
        };
        if !exec_matches_result(executed, &interpreted) {
            crate::trace::event(
                "dex3oat",
                format!(
                    "MISMATCH exec={executed:?} interp={interpreted:?} {}",
                    resolved.method.display_signature()
                ),
            );
        }
    }
}

// cite: art interpreter_common.h#DoCall
struct DeoptOnCall;

impl DexInvocationHandler for DeoptOnCall {
    fn invoke(&mut self, _invocation: DexInvocation) -> Result<DexInvocationResult> {
        Err(FenestraError::new("dex3oat live-diff reached a call"))
    }
}

// cite: art interpreter.cc#Execute
fn exec_matches_result(exec: ExecValue, result: &DexExecutionResult) -> bool {
    match (exec, result) {
        (ExecValue::Int(a), DexExecutionResult::Int(b)) => a == *b,
        (ExecValue::Int(a), DexExecutionResult::Value(DexValue::Int(b))) => a == *b,
        (ExecValue::Long(a), DexExecutionResult::Value(DexValue::Long(b))) => a == *b,
        (ExecValue::Float(a), DexExecutionResult::Value(DexValue::Float(b))) => {
            a.to_bits() == b.to_bits()
        }
        (ExecValue::Double(a), DexExecutionResult::Value(DexValue::Long(b))) => {
            a.to_bits() as i64 == *b
        }
        _ => false,
    }
}

impl ClassSource for Dex3oatBridge<'_> {
    fn linkable_class(&self, descriptor: &str) -> Option<LinkableClass> {
        let loaded = self.program.load_class(descriptor)?;
        let dex = loaded.dex_file_index;
        let mut instance_fields = Vec::new();
        for field in &loaded.class_def.instance_fields {
            let id = self.program.field_id(dex, field.field_index).ok()?;
            instance_fields.push(LinkableField {
                name: id.name.clone(),
                type_descriptor: id.type_descriptor.clone(),
            });
        }
        let mut static_fields = Vec::new();
        for field in &loaded.class_def.static_fields {
            let id = self.program.field_id(dex, field.field_index).ok()?;
            static_fields.push(LinkableField {
                name: id.name.clone(),
                type_descriptor: id.type_descriptor.clone(),
            });
        }
        let mut virtual_methods = Vec::new();
        for method in &loaded.class_def.virtual_methods {
            let id = self.program.method_id(dex, method.method_index).ok()?;
            virtual_methods.push(LinkableMethod {
                name: id.name.clone(),
                proto: id.proto.descriptor(),
            });
        }
        Some(LinkableClass {
            descriptor: descriptor.to_owned(),
            superclass: loaded.class_def.superclass_descriptor.clone(),
            instance_fields,
            static_fields,
            virtual_methods,
        })
    }
}

impl VerifierTypes for Dex3oatBridge<'_> {
    fn field_type(&self, field_index: u32) -> Option<RegType> {
        let id = self
            .program
            .field_id(self.dex_file_index, field_index)
            .ok()?;
        Some(reg_type_of_descriptor(&id.type_descriptor))
    }

    fn method_return_type(&self, method_index: u32) -> Option<ReturnType> {
        let id = self
            .program
            .method_id(self.dex_file_index, method_index)
            .ok()?;
        Some(if id.proto.return_type == "V" {
            ReturnType::Void
        } else {
            ReturnType::Value(reg_type_of_descriptor(&id.proto.return_type))
        })
    }
}

impl WirResolver for Dex3oatBridge<'_> {
    // cite: art reg_type_cache.cc#FromDescriptor
    fn field_type(&self, field_index: u32) -> Option<RegType> {
        let id = self
            .program
            .field_id(self.dex_file_index, field_index)
            .ok()?;
        Some(reg_type_of_descriptor(&id.type_descriptor))
    }

    // cite: art class_linker.cc#LinkFields
    // cite: art art_field.h#GetOffset
    fn field_slot_and_type(&self, field_index: u32) -> Option<(u16, RegType)> {
        let id = self
            .program
            .field_id(self.dex_file_index, field_index)
            .ok()?;
        let ty = reg_type_of_descriptor(&id.type_descriptor);
        let mut linker = self.linker.borrow_mut();
        let layout = linker.link_class(self, &id.class_descriptor)?;
        let slot = layout.slot_of(&id.name, &id.type_descriptor)?;
        Some((slot, ty))
    }

    // cite: art reg_type_cache.cc#FromDescriptor
    // cite: art class_linker.cc#CreateArrayClass
    fn array_component(&self, type_index: u32) -> Option<RegType> {
        let descriptor = self
            .program
            .type_descriptor(self.dex_file_index, type_index)
            .ok()?;
        let element = descriptor.strip_prefix('[')?;
        Some(reg_type_of_descriptor(element))
    }

    // cite: art class_linker.cc#ResolveMethod
    fn call_kind(&self, method_index: u32) -> Option<CallKind> {
        let id = self
            .program
            .method_id(self.dex_file_index, method_index)
            .ok()?;
        match self
            .program
            .resolve_exact_method_in_class_hierarchy(&id.class_descriptor, &id)
        {
            Ok(Some(resolved)) if resolved.encoded_method.code_offset != 0 => {
                Some(CallKind::AppDirect)
            }
            _ => Some(CallKind::FrameworkBoundary),
        }
    }
}

thread_local! {
    static PROBED: RefCell<std::collections::HashSet<(usize, u32)>> =
        RefCell::new(std::collections::HashSet::new());
}

pub(super) fn probe_coverage(
    program: &DexProgram,
    resolved: &ResolvedMethod,
    code: &DexCodeItem,
    arguments: Option<&[DexValue]>,
) {
    let bridge = Dex3oatBridge::new(program, resolved.dex_file_index);
    if let Some(arguments) = arguments {
        bridge.live_differential(resolved, code, arguments);
    }

    let key = (resolved.dex_file_index, resolved.encoded_method.code_offset);
    let fresh = PROBED.with(|probed| probed.borrow_mut().insert(key));
    if !fresh {
        return;
    }
    let outcome = bridge.coverage_outcome(resolved, code);
    crate::trace::event(
        "dex3oat",
        format!("{outcome} {}", resolved.method.display_signature()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: art reg_type_cache.cc#FromDescriptor
    #[test]
    fn descriptor_maps_to_the_right_verifier_category() {
        assert_eq!(reg_type_of_descriptor("I"), RegType::Int32);
        assert_eq!(reg_type_of_descriptor("Z"), RegType::Int32);
        assert_eq!(reg_type_of_descriptor("B"), RegType::Int32);
        assert_eq!(reg_type_of_descriptor("J"), RegType::LongLo);
        assert_eq!(reg_type_of_descriptor("D"), RegType::DoubleLo);
        assert_eq!(reg_type_of_descriptor("F"), RegType::Float);
        assert_eq!(
            reg_type_of_descriptor("Ljava/lang/String;"),
            RegType::Reference
        );
        assert_eq!(reg_type_of_descriptor("[I"), RegType::Reference);
    }
}
